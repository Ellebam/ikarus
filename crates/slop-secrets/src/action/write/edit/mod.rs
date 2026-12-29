//! A change is an exact text at one place that becomes another text. This module finds the place and
//! builds the full text. It knows nothing about how a person sees the change.
mod storage;
#[cfg(test)]
mod tests;
mod wiki;

use super::{INVALID, Result};
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

const NOT_THERE: &str = "TEXT_NOT_FOUND: the old text is not at this place, nothing was sent";
const TWICE: &str = "TEXT_NOT_UNIQUE: the text is there more than once, name a heading, a table row, a list line or the text right before it, nothing was sent";
const NO_CONTEXT: &str = "CONTEXT_NOT_FOUND: a text named under in is not there, nothing was sent";
const NO_AREA: &str = "CONTEXT_UNUSABLE: a text named under in must stand in a heading, a table row or a list line, nothing was sent";
const CUTS: &str = "CHANGE_CUTS_MARKUP: the change would cut through a link, a mark, a macro, a table or other markup, nothing was sent";
const WIDTH: &str = "TABLE_ROW_UNEVEN: a table row would get another width than before, or a new row another width than the row next to it, nothing was sent";
const OVERLAP: &str = "CHANGES_OVERLAP: two changes touch the same text, nothing was sent";
const NEW_BROKEN: &str =
    "NEW_TEXT_INCOMPLETE: the new text holds unfinished markup, nothing was sent";
const UNREADABLE: &str =
    "TEXT_UNREADABLE: the markup of the current text is not complete, nothing was sent";
pub(super) const STOPS: &[&str] = &[
    NOT_THERE, TWICE, NO_CONTEXT, NO_AREA, CUTS, WIDTH, OVERLAP, NEW_BROKEN, UNREADABLE,
];
const MAX_CHANGES: usize = 20;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Change {
    #[serde(default, rename = "in")]
    pub context: Vec<String>,
    #[serde(default)]
    pub after: String,
    pub old: String,
    pub new: String,
}

pub(super) fn parse(list: &str) -> Result<Vec<Change>> {
    let changes: Vec<Change> = serde_json::from_str(list).map_err(|_| INVALID)?;
    let bad = |s: &String| s.contains(|c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t'));
    if changes.is_empty()
        || changes.len() > MAX_CHANGES
        || changes.iter().any(|c| {
            c.old == c.new
                || (c.old.is_empty() && c.after.is_empty())
                || c.context.iter().any(String::is_empty)
                || c.context.iter().chain([&c.after, &c.old, &c.new]).any(bad)
        })
    {
        return Err(INVALID);
    }
    Ok(changes)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Heading(u8),
    Row,
    Line,
    /// Markup in here is plain text, as in a code block.
    Literal,
    Other,
}
/// A piece of markup with its place in the text. A change may lie in `inner`, never across a border.
struct Part {
    kind: Kind,
    start: usize,
    inner: Option<(usize, usize)>,
    end: usize,
    /// Of a table row, where its table starts and how many columns it fills.
    row: Option<(usize, usize)>,
}
enum Side {
    Before,
    Inside,
    After,
    Around,
}
impl Part {
    fn holds(&self, r: &Range<usize>) -> bool {
        self.inner.is_some_and(|(a, b)| a <= r.start && r.end <= b)
    }
    fn side(&self, r: &Range<usize>) -> Option<Side> {
        Some(if self.holds(r) {
            Side::Inside
        } else if r.start < r.end && r.start <= self.start && self.end <= r.end {
            Side::Around
        } else if r.end <= self.start {
            Side::Before
        } else if self.end <= r.start {
            Side::After
        } else {
            return None;
        })
    }
    /// A heading or list line of a ticket has no closing mark, so its end can move.
    fn open(&self) -> bool {
        self.inner.is_some_and(|(_, b)| b == self.end)
    }
}
struct Layout {
    parts: Vec<Part>,
    /// Where a row, cell, list line or text is out of place, a cell reaches below its table, or a
    /// macro has no end.
    strays: Vec<usize>,
}
impl Layout {
    /// The section, table row or list line that `found` stands in, inside `area`.
    fn narrow(&self, found: &Range<usize>, area: &Range<usize>) -> Option<Range<usize>> {
        let part = self
            .parts
            .iter()
            .filter(|p| !matches!(p.kind, Kind::Literal | Kind::Other))
            .filter(|p| p.start <= found.start && found.end <= p.end)
            .filter(|p| area.start <= p.start && p.end <= area.end)
            .min_by_key(|p| p.end - p.start)?;
        let Kind::Heading(level) = part.kind else {
            return Some(part.start..part.end);
        };
        let own = part.start..part.end;
        let around = self.parts.iter().filter(|p| p.holds(&own));
        let mut end = around
            .filter_map(|p| p.inner)
            .fold(area.end, |end, (_, close)| end.min(close));
        for next in &self.parts {
            let range = next.start..next.end;
            if matches!(next.kind, Kind::Heading(l) if l <= level)
                && (part.end..end).contains(&next.start)
                && !self.parts.iter().any(|p| p.holds(&range) && !p.holds(&own))
            {
                end = next.start;
            }
        }
        Some(part.start..end)
    }
}

pub(super) enum Format {
    /// The storage markup of a page.
    Storage,
    /// The text markup of a ticket.
    Wiki,
}

fn once(text: &str, area: &Range<usize>, wanted: &str, missing: &'static str) -> Result<usize> {
    let text = &text[area.clone()];
    let first = text.find(wanted).ok_or(missing)?;
    let step = wanted.chars().next().map_or(1, char::len_utf8);
    if text[first + step..].contains(wanted) {
        return Err(TWICE);
    }
    Ok(area.start + first)
}

fn place(text: &str, layout: &Layout, change: &Change) -> Result<Range<usize>> {
    let mut area = 0..text.len();
    for name in &change.context {
        let at = once(text, &area, name, NO_CONTEXT)?;
        area = layout
            .narrow(&(at..at + name.len()), &area)
            .ok_or(NO_AREA)?;
    }
    let wanted = format!("{}{}", change.after, change.old);
    let start = once(text, &area, &wanted, NOT_THERE)? + change.after.len();
    Ok(start..start + change.old.len())
}

/// Every byte outside the changes stays as it is, or nothing is built.
pub(super) fn build(format: &Format, text: &str, changes: &[Change]) -> Result<String> {
    let scan = match format {
        Format::Storage => storage::scan,
        Format::Wiki => wiki::scan,
    };
    let before = scan(text).ok_or(UNREADABLE)?;
    let mut edits = changes
        .iter()
        .map(|c| Ok((place(text, &before, c)?, c.new.as_str())))
        .collect::<Result<Vec<_>>>()?;
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    if edits
        .windows(2)
        .any(|w| w[1].0.start < w[0].0.end || w[0].0 == w[1].0)
    {
        return Err(OVERLAP);
    }
    for (range, new) in &edits {
        let literal = |p: &Part| p.kind == Kind::Literal && p.holds(range);
        if !before.parts.iter().any(literal) && scan(new).is_none() {
            return Err(NEW_BROKEN);
        }
    }

    let mut built = String::with_capacity(text.len());
    let mut done = 0;
    let mut places = vec![];
    for (range, new) in &edits {
        built.push_str(&text[done..range.start]);
        places.push(built.len()..built.len() + new.len());
        built.push_str(new);
        done = range.end;
    }
    built.push_str(&text[done..]);

    // The new text can still change what the text around it means, so read the result again.
    let after = scan(&built).ok_or(CUTS)?;
    let mut there = after
        .parts
        .iter()
        .map(|p| (p.kind, p.start, p.end))
        .collect::<HashSet<_>>();
    // Where the rows that stay stand now with their width, and the width of each replaced row.
    let mut kept = HashMap::new();
    let mut replaced = vec![];
    'part: for part in &before.parts {
        let (mut start, mut end) = (part.start, part.end);
        for (i, (range, new)) in edits.iter().enumerate() {
            match part.side(range).ok_or(CUTS)? {
                Side::Around => {
                    replaced.extend(part.row.map(|(table, width)| (i, table, width)));
                    continue 'part;
                }
                Side::After => {}
                Side::Inside => {
                    let mut grown = new.len();
                    if part.open()
                        && let Some(line) = new.find(['\n', '\r'])
                    {
                        // A new line would take the rest of a heading or list line out of it.
                        if range.end < part.end {
                            return Err(CUTS);
                        }
                        grown = line;
                    }
                    end = end + grown - range.len();
                }
                Side::Before => {
                    start = start + new.len() - range.len();
                    end = end + new.len() - range.len();
                }
            }
        }
        if !there.remove(&(part.kind, start, end)) {
            return Err(CUTS);
        }
        if let Some((_, width)) = part.row {
            kept.insert(start, width);
        }
    }
    // A fault that was there before may stay where it is. A new one is never traded for it.
    let mut known = vec![];
    'stray: for at in &before.strays {
        let mut moved = *at;
        for (range, new) in &edits {
            if range.contains(at) {
                continue 'stray;
            }
            if range.end <= *at {
                moved = moved + new.len() - range.len();
            }
        }
        known.push(moved);
    }
    let old_fault = |at: &usize| {
        let found = known.iter().position(|k| k == at);
        found.map(|i| known.swap_remove(i)).is_some()
    };
    let faults = !after.strays.iter().all(old_fault);
    // What is new stands in a new text as a whole, so it takes in nothing that the phone hides.
    let whole = |(_, start, end): &(Kind, usize, usize)| {
        places.iter().any(|p| p.start <= *start && *end <= p.end)
    };
    if faults || !there.iter().all(whole) {
        return Err(CUTS);
    }
    // Real tables have merged cells and rows of different length, so a row is only compared with
    // itself, and a new one with the row that it replaces or that stands next to it.
    let rows = after.parts.iter().filter_map(|p| Some((p.start, p.row?)));
    let mut rows = rows.collect::<Vec<_>>();
    rows.sort_unstable();
    for &(start, (table, width)) in &rows {
        if let Some(old) = kept.get(&start) {
            if *old != width {
                return Err(WIDTH);
            }
            continue;
        }
        let i = places.iter().position(|p| p.contains(&start)).ok_or(CUTS)?;
        let stays = |r: &&(usize, (usize, usize))| r.1.0 == table && kept.contains_key(&r.0);
        let above = rows.iter().rev().filter(|r| r.0 < start).find(stays);
        let below = rows.iter().filter(|r| r.0 > start).find(stays);
        let next_to = [above, below].into_iter().flatten().collect::<Vec<_>>();
        if next_to.is_empty() && places[i].contains(&table) {
            continue; // The whole table is new.
        }
        let mut old = replaced
            .iter()
            .filter(|(edit, table, _)| *edit == i && !edits[i].0.contains(table))
            .map(|r| r.2)
            .peekable();
        let fits = if old.peek().is_some() {
            old.any(|w| w == width)
        } else {
            next_to.is_empty() || next_to.iter().any(|r| r.1.1 == width)
        };
        if !fits {
            return Err(WIDTH);
        }
    }
    Ok(built)
}
