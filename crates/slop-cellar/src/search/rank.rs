//! Which notes answer the words best, and the line of each that shows it.
use super::index::Note;
use slop_core::validate::is_iso_date;
use std::collections::BTreeSet;
use time::{Date, Month, OffsetDateTime};

/// Notes in one answer.
const SHOWN: usize = 8;
/// Characters of a line in an answer.
const WIDTH: usize = 180;
/// A whole word, the start of a word and any other part of one.
const WHOLE: f64 = 1.0;
const START: f64 = 0.7;
const PART: f64 = 0.35;
/// How much more a word counts in the path or title and in a heading than in the text.
const NAME: f64 = 5.0;
const HEADING: f64 = 2.0;
/// Another time the same word says less, and a long note has more words by chance.
const REPEAT: f64 = 1.5;
const LENGTH: f64 = 0.6;
/// A note of today counts this much more than a very old one, and half of it after so many days.
const FRESH: f64 = 0.2;
const HALF: f64 = 120.0;

/// One spelling for upper case, umlauts and decomposed letters.
fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 32);
    for c in text.chars() {
        match c {
            'ä' | 'Ä' => out.push_str("ae"),
            'ö' | 'Ö' => out.push_str("oe"),
            'ü' | 'Ü' => out.push_str("ue"),
            'ß' | 'ẞ' => out.push_str("ss"),
            '\u{308}' if out.ends_with(['a', 'o', 'u']) => out.push('e'),
            _ if c.is_ascii() => out.push(c.to_ascii_lowercase()),
            _ => out.extend(c.to_lowercase()),
        }
    }
    out
}

/// The words of a question, each once. A bar divides words too, because agents know it from `rg`.
pub(super) fn terms(args: &[&str]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    args.iter()
        .flat_map(|a| a.split(|c: char| c.is_whitespace() || c == '|'))
        .map(|w| {
            fold(w)
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_owned()
        })
        .filter(|w| w.chars().count() > 1 && seen.insert(w.clone()))
        .collect()
}

/// How well and how often the word stands in the text.
fn weight(text: &str, term: &str) -> f64 {
    text.match_indices(term)
        .map(|(at, _)| {
            let start = !text[..at].ends_with(char::is_alphanumeric);
            let end = !text[at + term.len()..].starts_with(char::is_alphanumeric);
            match (start, end) {
                (true, true) => WHOLE,
                (true, false) => START,
                _ => PART,
            }
        })
        .sum()
}

/// The date that the note gives itself, else the day on which its file was written. None lies in the future.
fn date(note: &Note, today: Date) -> Date {
    let head = note
        .text
        .strip_prefix("---")
        .and_then(|t| t.split_once("\n---"));
    let own = |key: &str| {
        let row = head?.0.lines().find_map(|l| l.strip_prefix(key))?;
        let day = row.trim().trim_matches(['\'', '"']).get(..10)?;
        if !is_iso_date(day) {
            return None;
        }
        let month = Month::try_from(day[5..7].parse::<u8>().ok()?).ok()?;
        Date::from_calendar_date(day[..4].parse().ok()?, month, day[8..].parse().ok()?).ok()
    };
    own("updated:")
        .or_else(|| own("created:"))
        .or_else(|| {
            Some(
                OffsetDateTime::from_unix_timestamp(note.written)
                    .ok()?
                    .date(),
            )
        })
        .map_or(today, |d| d.min(today))
}

/// Without characters that steer a terminal, reorder text or hide it.
fn plain(c: char) -> char {
    match c {
        '\u{61c}'
        | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2069}'
        | '\u{feff}' => ' ',
        _ if c.is_control() => ' ',
        _ => c,
    }
}

/// The part of the line around its first match.
fn clip(line: &str, terms: &[String]) -> String {
    let line: Vec<char> = line.trim().chars().map(plain).collect();
    if line.len() <= WIDTH {
        return line.into_iter().collect();
    }
    let hit = |i: &usize| {
        // No letter of a word folds to more than two.
        let end = line.len().min(i + 2 * WIDTH);
        let rest = fold(&line[*i..end].iter().collect::<String>());
        terms.iter().any(|t| rest.starts_with(t.as_str()))
    };
    let at = (0..line.len()).find(hit).unwrap_or(0);
    let from = at.saturating_sub(WIDTH / 3).min(line.len() - WIDTH);
    line[from..from + WIDTH].iter().collect()
}

struct Hit<'a> {
    note: &'a Note,
    lines: Vec<String>,
    /// For each word its count in the whole note, with more for the name and headings.
    counts: Vec<f64>,
}

pub(super) fn answer(notes: &[Note], terms: &[String]) -> String {
    let heading =
        |line: &str| line.trim_start_matches('#').starts_with(' ') && line.starts_with('#');
    let mut hits = Vec::new();
    for note in notes {
        let text = fold(&note.text);
        let name = fold(note.path.trim_end_matches(".md"));
        let mut counts: Vec<_> = terms
            .iter()
            .map(|t| weight(&text, t) + NAME * weight(&name, t))
            .collect();
        if counts.iter().all(|c| *c == 0.0) {
            continue;
        }
        // Folding keeps line breaks.
        let lines: Vec<_> = text.lines().map(str::to_owned).collect();
        let mut title = true;
        for line in lines.iter().filter(|l| heading(l)) {
            let extra = if std::mem::take(&mut title) {
                NAME
            } else {
                HEADING
            } - 1.0;
            for (count, t) in counts.iter_mut().zip(terms) {
                *count += extra * weight(line, t);
            }
        }
        hits.push(Hit {
            note,
            lines,
            counts,
        });
    }
    let all = notes.len() as f64;
    let rare: Vec<_> = (0..terms.len())
        .map(|i| {
            let with = hits.iter().filter(|h| h.counts[i] > 0.0).count() as f64;
            (1.0 + (all - with + 0.5) / (with + 0.5)).ln()
        })
        .collect();
    let length = notes.iter().map(|n| n.text.len()).sum::<usize>() as f64 / all.max(1.0);
    let today = OffsetDateTime::now_utc().date();
    let mut best: Vec<_> = hits
        .iter()
        .map(|h| {
            let long =
                REPEAT * (1.0 - LENGTH + LENGTH * h.note.text.len() as f64 / length.max(1.0));
            let sum: f64 = h
                .counts
                .iter()
                .zip(&rare)
                .map(|(c, r)| r * c / (c + long))
                .sum();
            let found = h.counts.iter().filter(|c| **c > 0.0).count() as f64;
            let day = date(h.note, today);
            let fresh = 1.0 + FRESH * 0.5_f64.powf((today - day).whole_days() as f64 / HALF);
            (sum * (found / terms.len() as f64).sqrt() * fresh, day, h)
        })
        .collect();
    best.sort_by(|a, b| {
        let newer = || {
            b.1.cmp(&a.1)
                .then_with(|| a.2.note.path.cmp(&b.2.note.path))
        };
        b.0.total_cmp(&a.0).then_with(newer)
    });
    let mut out = String::new();
    for (_, day, h) in best.into_iter().take(SHOWN) {
        let value = |line: &str| -> f64 {
            let words = terms.iter().zip(&rare);
            words.map(|(t, r)| r * weight(line, t).min(WHOLE)).sum()
        };
        // A note found by its name alone shows its title.
        let title = h.lines.iter().position(|l| heading(l)).unwrap_or(0);
        let mut shown = (title, 0.0);
        for (i, line) in h.lines.iter().enumerate() {
            let value = value(line);
            if value > shown.1 {
                shown = (i, value);
            }
        }
        let line = clip(h.note.text.lines().nth(shown.0).unwrap_or_default(), terms);
        let path = h.note.path.chars().map(plain).collect::<String>();
        out.push_str(&format!("{path}:{}  {day}  {line}\n", shown.0 + 1));
    }
    out
}
