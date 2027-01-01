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
    "## own projects",
    "## own projects and the operator's own work",
];

/// The IDs in the first table directly below the heading of the own projects that no other table names. Any doubt
/// about the text closes a field.
pub(super) fn open(root: &Path) -> BTreeSet<String> {
    let text = crate::drive::read(&root.join("fields/_INDEX.md"), 16 * 1024 * 1024);
    let text = text.unwrap_or_default();
    // An example or a remark could have the look of a list.
    if ["```", "~~~", "<!--"]
        .iter()
        .any(|mark| text.contains(mark))
    {
        return BTreeSet::new();
    }
    let (mut rows, mut other) = (Vec::new(), BTreeSet::new());
    // Only blank lines may stand between the heading and its table, and only rows in it.
    let (mut before, mut inside, mut seen) = (false, false, false);
    for line in text.lines() {
        let row = line.starts_with('|');
        inside = row && (before || inside);
        before = before && line.trim().is_empty();
        if !seen && OWN.contains(&line.trim_end().to_lowercase().as_str()) {
            (before, seen) = (true, true);
        }
        if inside {
            rows.push(line);
        } else if line.contains('|') {
            // Each word, because an ID can be formatted or part of a link.
            let words = line.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            other.extend(words.map(str::to_lowercase));
        }
    }
    // The head of a table and the line below it.
    if !rows
        .get(1)
        .is_some_and(|l| l.contains("--") && l.chars().all(|c| "|-: ".contains(c)))
    {
        return BTreeSet::new();
    }
    let ids = rows.iter().skip(2).filter_map(|line| {
        // An escaped bar belongs to its cell.
        let line = line.replace(r"\|", " ");
        Some(line.split('|').nth(2)?.trim().to_owned())
    });
    ids.filter(|id| is_slug(id, 64) && !other.contains(id))
        .collect()
}
