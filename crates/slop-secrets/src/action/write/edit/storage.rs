use super::{Kind, Layout, Part};
use regex::Regex;
use std::sync::LazyLock;

static TAG: LazyLock<Regex> = LazyLock::new(|| {
    let entity = "&(?:[A-Za-z][A-Za-z0-9]*|#[0-9]+|#x[0-9A-Fa-f]+);";
    let value = format!(r#""(?:[^<"&]|{entity})*"|'(?:[^<'&]|{entity})*'"#);
    Regex::new(&format!(
        r"^<(/?)([A-Za-z_][\w.:-]*)((?:[ \t\r\n]+[A-Za-z_][\w.:-]*[ \t\r\n]*=[ \t\r\n]*(?:{value}))*)[ \t\r\n]*(/?)>"
    ))
    .unwrap()
});
static ENTITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^&(?:[A-Za-z][A-Za-z0-9]*|#[0-9]+|#x[0-9A-Fa-f]+);").unwrap());
static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"([A-Za-z_][\w.:-]*)[ \t\r\n]*=[ \t\r\n]*(?:"([^"]*)"|'([^']*)')"#).unwrap()
});
const CDATA: &str = "<![CDATA[";
const CDATA_END: &str = "]]>";
/// What these elements hold, and where alone the elements they hold can stand.
const STRUCTURE: &[(&str, &[&str])] = &[
    (
        "table",
        &[
            "caption", "colgroup", "col", "thead", "tbody", "tfoot", "tr",
        ],
    ),
    ("colgroup", &["col"]),
    ("thead", &["tr"]),
    ("tbody", &["tr"]),
    ("tfoot", &["tr"]),
    ("tr", &["td", "th"]),
    ("ul", &["li"]),
    ("ol", &["li"]),
    ("ac:task-list", &["ac:task"]),
    ("ac:layout", &["ac:layout-section"]),
    ("ac:layout-section", &["ac:layout-cell"]),
];

fn children(parent: Option<&str>) -> Option<&'static [&'static str]> {
    let found = STRUCTURE.iter().find(|(name, _)| Some(*name) == parent);
    found.map(|(_, children)| *children)
}
fn misplaced(parent: Option<&str>, child: &str) -> bool {
    children(parent).map_or_else(
        || STRUCTURE.iter().any(|(_, c)| c.contains(&child)),
        |allowed| !allowed.contains(&child),
    )
}

#[derive(Default)]
struct Table {
    start: usize,
    width: usize,
    /// Cells that reach into the next rows, as rows left and columns.
    reach: Vec<(usize, usize)>,
}
impl Table {
    fn row(&mut self) {
        self.width = self.reach.iter().map(|(_, cols)| cols).sum();
        for (rows, _) in &mut self.reach {
            // A cell without a row is counted as a stray, so there may be nothing left.
            *rows = rows.saturating_sub(1);
        }
    }
    /// Counts a cell and says whether its size is a clear number.
    fn cell(&mut self, attributes: &[(&str, &str)]) -> bool {
        let mut clear = true;
        let mut span = |side: &str| {
            let mut named = attributes.iter().filter(|a| a.0.eq_ignore_ascii_case(side));
            let size = named.next().map_or(Some(1), |(_, value)| {
                let digits = value.bytes().all(|b| b.is_ascii_digit());
                value
                    .parse()
                    .ok()
                    .filter(|n| digits && (1..=1000).contains(n))
            });
            clear &= size.is_some() && named.next().is_none();
            size.unwrap_or(1)
        };
        let (cols, rows) = (span("colspan"), span("rowspan"));
        self.width += cols;
        self.reach.push((rows - 1, cols));
        clear
    }
    fn row_end(&mut self) {
        self.reach.retain(|(rows, _)| *rows > 0);
    }
    /// Cells that reach below the last row of a group.
    fn group_end(&mut self) -> usize {
        std::mem::take(&mut self.reach).len()
    }
}
fn kind(name: &str) -> Kind {
    match name.as_bytes() {
        [b'h', n @ b'1'..=b'6'] => Kind::Heading(n - b'0'),
        b"tr" => Kind::Row,
        b"li" | b"ac:task" => Kind::Line,
        _ => Kind::Other,
    }
}

pub(super) fn scan(text: &str) -> Option<Layout> {
    let mut layout = Layout {
        parts: vec![],
        strays: vec![],
    };
    let mut open: Vec<(&str, usize, usize)> = vec![];
    let mut tables: Vec<Table> = vec![];
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let parent = open.last().map(|o| o.0);
        let plain = rest.find(['<', '&', ']']).unwrap_or(rest.len());
        if plain > 0 {
            if children(parent).is_some() && !rest[..plain].trim().is_empty() {
                layout.strays.push(at);
            }
            at += plain;
            continue;
        }
        let row = tables.last().map(|t| (t.start, t.width));
        let mut part = |kind, start, inner, end| {
            layout.parts.push(Part {
                kind,
                start,
                inner,
                end,
                row: row.filter(|_| kind == Kind::Row),
            })
        };
        if rest.starts_with(CDATA) {
            let close = at + rest.find(CDATA_END)?;
            let end = close + CDATA_END.len();
            part(Kind::Literal, at, Some((at + CDATA.len(), close)), end);
            at = end;
        } else if let Some(comment) = rest.strip_prefix("<!--") {
            let length = comment.find("--")?;
            if !comment[length..].starts_with("-->") {
                return None;
            }
            let end = at + "<!---->".len() + length;
            part(Kind::Other, at, None, end);
            at = end;
        } else if rest.starts_with(CDATA_END) {
            return None;
        } else if rest.starts_with(']') {
            at += 1;
        } else if rest.starts_with('&') {
            let end = at + ENTITY.find(rest)?.end();
            part(Kind::Other, at, None, end);
            if children(parent).is_some() {
                layout.strays.push(at);
            }
            at = end;
        } else {
            let tag = TAG.captures(rest)?;
            let (closing, empty) = (!tag[1].is_empty(), !tag[4].is_empty());
            let name = tag.get(2)?.as_str();
            let end = at + tag[0].len();
            let attributes = ATTRIBUTE
                .captures_iter(tag.get(3)?.as_str())
                .filter_map(|a| Some((a.get(1)?.as_str(), a.get(2).or(a.get(3))?.as_str())))
                .collect::<Vec<_>>();
            let twice = |(i, a): (usize, &(&str, &str))| attributes[..i].iter().any(|b| a.0 == b.0);
            if attributes.iter().enumerate().any(twice) {
                return None;
            }
            if closing {
                let (opened, start, inner) = open.pop()?;
                if opened != name || empty || !tag[3].is_empty() {
                    return None;
                }
                part(kind(name), start, Some((inner, at)), end);
            } else {
                if misplaced(parent, name) {
                    layout.strays.push(at);
                }
                if empty {
                    part(kind(name), at, None, end);
                } else {
                    open.push((name, at, end));
                }
                match name {
                    "table" => tables.push(Table {
                        start: at,
                        ..Table::default()
                    }),
                    "tr" => tables.iter_mut().last().into_iter().for_each(Table::row),
                    "td" | "th" => {
                        if let Some(table) = tables.last_mut() {
                            if !table.cell(&attributes) {
                                layout.strays.push(at);
                            }
                        }
                    }
                    _ => {}
                }
            }
            if closing || empty {
                match name {
                    "tr" => tables
                        .iter_mut()
                        .last()
                        .into_iter()
                        .for_each(Table::row_end),
                    "thead" | "tbody" | "tfoot" => {
                        let cells = tables.last_mut().map_or(0, Table::group_end);
                        layout.strays.extend(std::iter::repeat_n(at, cells));
                    }
                    "table" => {
                        if let Some(mut table) = tables.pop() {
                            layout
                                .strays
                                .extend(std::iter::repeat_n(at, table.group_end()));
                        }
                    }
                    _ => {}
                }
            }
            at = end;
        }
    }
    open.is_empty().then_some(layout)
}
