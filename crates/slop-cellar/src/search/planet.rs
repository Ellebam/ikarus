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

/// The IDs that the field index lists as the operator's own and in no other table. Without a readable index, none.
pub(super) fn open(root: &Path) -> BTreeSet<String> {
    let Ok(text) = crate::drive::read(&root.join("fields/_INDEX.md"), 16 * 1024 * 1024) else {
        return BTreeSet::new();
    };
    let (mut own, mut other) = (BTreeSet::new(), BTreeSet::new());
    let mut table = false;
    for line in text.lines() {
        if line.starts_with('#') {
            let title = line.to_lowercase();
            table = title.starts_with("## own projects");
        } else if line.starts_with('|') {
            // An escaped bar belongs to its cell.
            let line = line.replace(r"\|", " ");
            let mut cells = line.split('|').skip(1).map(str::trim);
            if table {
                own.extend(cells.nth(1).map(str::to_owned));
            } else {
                // In any column, because a doubt closes the field.
                other.extend(cells.map(str::to_lowercase));
            }
        }
    }
    own.retain(|id| is_slug(id, 64) && !other.contains(id));
    own
}
