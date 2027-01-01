//! Which planet asks, and which fields beside its own are open.
use serde_json::{Value, json};
use slop_core::{state, validate::is_slug};
use std::{collections::BTreeSet, fs, os::unix::fs::MetadataExt, path::Path};

/// The planet in the record of the workspace around `cwd`. Words, options and variables have no say, so nothing
/// here asks Git, whose answer follows its variables.
pub(super) fn asking(cwd: &Path) -> Option<String> {
    let found = |ws: &&Path| {
        [".git", ".slopmeister-config"]
            .iter()
            .any(|name| ws.join(name).symlink_metadata().is_ok())
    };
    let ws = cwd.ancestors().find(found)?;
    let git = ws.join(".git");
    let dir = match git.symlink_metadata() {
        Err(_) => ws.join(".slopmeister-config"),
        Ok(m) if m.is_dir() => git.join("slopmeister-config"),
        Ok(m) if m.is_file() && m.len() < 4096 => {
            let text = fs::read_to_string(&git).ok()?;
            let dir = ws.join(text.trim_end().strip_prefix("gitdir: ")?);
            dir.canonicalize().ok()?.join("slopmeister-config")
        }
        Ok(_) => return None,
    };
    let m = dir.symlink_metadata().ok()?;
    if !m.is_dir() || m.uid() != rustix::process::getuid().as_raw() || m.mode() & 0o077 != 0 {
        return None;
    }
    let record: Value = state::load(&dir.join("state.json")).ok()?;
    let plot = record["plot"].as_str().filter(|p| is_slug(p, 64))?;
    (record["version"] == 3 && record["worktree"] == json!(ws)).then(|| plot.to_owned())
}

/// The headings of the list of own projects.
const OWN: &[&str] = &[
    "## Own projects",
    "## Own projects and the operator's own work",
];

/// The cells of a row. An escaped bar belongs to its cell.
fn cells(row: &str) -> Vec<String> {
    let row = row.replace(r"\|", " ");
    row.split('|').map(|c| c.trim().to_owned()).collect()
}

/// The IDs in the first table directly below the heading of the own projects that no other table names. Only the
/// plain form of the list opens a field, and every other spelling keeps it closed.
pub(super) fn open(root: &Path) -> BTreeSet<String> {
    let text = crate::drive::read(&root.join("fields/_INDEX.md"), 16 * 1024 * 1024);
    let text = text.unwrap_or_default();
    // An example, a remark or HTML could have the look of a list.
    let marked = ["```", "~~~", "<!--", "%%"]
        .iter()
        .any(|m| text.contains(m));
    if marked || text.lines().any(|l| l.trim().starts_with('<')) {
        return BTreeSet::new();
    }
    let (mut rows, mut other) = (Vec::new(), BTreeSet::new());
    // Only blank lines may stand between the heading and its table, and only rows in it.
    let (mut before, mut inside, mut seen) = (false, false, false);
    for line in text.lines() {
        let row = line.starts_with('|');
        inside = row && (before || inside);
        before = before && line.trim().is_empty();
        if !seen && OWN.contains(&line.trim_end()) {
            (before, seen) = (true, true);
        }
        if inside {
            rows.push(line);
        } else if line.contains('|') {
            // Each word, because an ID can be formatted or part of a link.
            let line = line.replace('\\', "");
            let words = line.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            other.extend(words.map(str::to_lowercase));
        }
    }
    let mut rows = rows.into_iter().map(cells);
    let head = rows.next().unwrap_or_default();
    let below = rows.next().unwrap_or_default();
    let dashes = |c: &String| c.contains('-') && c.chars().all(|c| "-:".contains(c));
    if head.get(2).is_none_or(|c| c != "ID")
        || head.len() != below.len()
        || !below[1..below.len() - 1].iter().all(dashes)
    {
        return BTreeSet::new();
    }
    // Each line ends with a bar, so its last cell is empty.
    let closed =
        |row: &Vec<String>| row.len() == head.len() && row.last().is_some_and(|c| c.is_empty());
    if !closed(&head) || !closed(&below) {
        return BTreeSet::new();
    }
    rows.filter(closed)
        .map(|mut row| row.swap_remove(2))
        .filter(|id| is_slug(id, 64) && !other.contains(id))
        .collect()
}
