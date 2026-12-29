use super::{Kind, Layout, Part};
use regex::Regex;
use std::sync::LazyLock;

/// An escaped sign, fixed-width text, a macro, a link or mention, or a picture.
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\\\\|\\[^\sA-Za-z0-9]|\{\{[^\n]*?\}\}|\{([A-Za-z][A-Za-z-]*)(:[^{}\n]*)?\}|\[[^\[\]\n]+\]|![^\s!|]+\.[A-Za-z0-9]{2,5}(?:\|[^!\n]*)?!",
    )
    .unwrap()
});
static MACRO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{[A-Za-z]").unwrap());
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[ \t]*h([1-6])\.[ \t]").unwrap());
static LIST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[ \t]*(?:[*#-]+|bq\.)[ \t]+").unwrap());
/// A line with its end, which is one or two signs.
static RAW_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^\r\n]*(?:\r\n|\r|\n)|[^\r\n]+").unwrap());
static BARS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\|+").unwrap());

pub(super) fn scan(text: &str) -> Option<Layout> {
    let mut parts = vec![];
    let mut open: Vec<(&str, usize, usize)> = vec![];
    let mut others: Vec<(&str, usize, usize)> = vec![];
    let mut strays = vec![];
    // The text with every token blanked, so its signs and line breaks count for no line or table.
    let mut plain = text.as_bytes().to_vec();
    let mut at = 0;
    while let Some(tag) = TOKEN.captures_at(text, at) {
        let found = tag.get(0)?;
        let (start, mut end) = (found.start(), found.end());
        let name = tag.get(1).map_or("", |m| m.as_str());
        let mut part = |kind, start, inner, end| {
            parts.push(Part {
                kind,
                start,
                inner,
                end,
                row: None,
            })
        };
        match name {
            "code" | "noformat" => {
                let mark = format!("{{{name}}}");
                let close = end + text[end..].find(&mark)?;
                part(Kind::Literal, start, Some((end, close)), close + mark.len());
                end = close + mark.len();
            }
            "quote" | "panel" | "color" => {
                let last = open.iter().rposition(|o| o.0 == name);
                if let Some(i) = last.filter(|_| tag.get(2).is_none()) {
                    let (_, from, inner) = open.remove(i);
                    part(Kind::Other, from, Some((inner, start)), end);
                } else {
                    open.push((name, start, end));
                }
            }
            _ if found.as_str().starts_with("{{") => {
                part(Kind::Literal, start, Some((start + 2, end - 2)), end);
            }
            // Whether another macro has an end shows only in the text. {anchor} never has one.
            "" | "anchor" => part(Kind::Other, start, None, end),
            _ => {
                let last = others.iter().rposition(|o| o.0 == name);
                if let Some(i) = last.filter(|_| tag.get(2).is_none()) {
                    let (_, from, inner) = others.remove(i);
                    part(Kind::Other, from, Some((inner, start)), end);
                } else {
                    others.push((name, start, end));
                }
            }
        }
        // A macro still starts inside a link or fixed-width text, and nothing here shows its end.
        let inside = found.as_str().strip_prefix("{{");
        let inside = inside.or(found.as_str().strip_prefix('['));
        if inside.is_some_and(|text| MACRO.is_match(text)) {
            strays.push(start);
        }
        plain[start..end].fill(b'x');
        at = end;
    }
    if !open.is_empty() {
        return None;
    }
    strays.extend(others.iter().map(|o| o.1));
    parts.extend(others.into_iter().map(|(_, start, end)| Part {
        kind: Kind::Other,
        start,
        inner: None,
        end,
        row: None,
    }));
    let plain = String::from_utf8(plain).ok()?;
    let (mut start, mut table) = (0, None);
    for raw in RAW_LINE.find_iter(&plain).map(|m| m.as_str()) {
        let line = raw.trim_end_matches(['\n', '\r']);
        let end = start + line.len();
        let mut bars = BARS.find_iter(line);
        let row = bars.next().filter(|b| line[..b.start()].trim().is_empty());
        if let Some(first) = row {
            let (mut count, mut last) = (0, first);
            for bar in bars {
                (count, last) = (count + 1, bar);
            }
            let tail = !line[last.end()..].trim().is_empty();
            let close = if tail || count == 0 {
                end
            } else {
                start + last.start()
            };
            let table = *table.get_or_insert(start);
            parts.push(Part {
                kind: Kind::Row,
                start,
                inner: Some((start + first.end(), close)),
                end,
                row: Some((table, count + usize::from(tail))),
            });
        } else {
            table = None;
            let heading = HEADING.captures(line);
            let marker = heading.as_ref().and_then(|c| c.get(0)).or(LIST.find(line));
            if let Some(marker) = marker {
                parts.push(Part {
                    kind: heading
                        .map_or(Some(Kind::Line), |c| c[1].parse().ok().map(Kind::Heading))?,
                    start,
                    inner: Some((start + marker.end(), end)),
                    end,
                    row: None,
                });
            }
        }
        start += raw.len();
    }
    Some(Layout { parts, strays })
}
