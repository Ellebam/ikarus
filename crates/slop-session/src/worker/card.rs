//! Tells the person about a worker where no bot reads a mail: a mark and a line on its card in the app.

use crate::clients::orca;
use std::path::Path;

/// Starts each line of Ikarus, so that it never takes the place of a line of somebody else.
const OWN: &str = "Ikarus: ";

fn set(place: &str, mark: bool, line: &str) -> Result<(), String> {
    let shown = orca(&["worktree", "show", "--worktree", place])?;
    let old = shown["worktree"]["comment"].as_str().unwrap_or_default();
    let mut args = vec!["worktree", "set", "--worktree", place];
    if mark {
        args.push("--unread");
    }
    if old.starts_with(OWN) || mark && old.is_empty() {
        args.extend(["--comment", line]);
    } else if !mark {
        return Ok(());
    }
    orca(&args).map(drop)
}

/// Marks the card as unread. A line of the person or of an agent stays, then the mark is alone.
pub(crate) fn mark(ws: &Path, text: &str) -> Result<(), String> {
    set(
        &format!("path:{}", ws.display()),
        true,
        &format!("{OWN}{text}"),
    )
}

/// Takes the line away again once the worker goes on.
pub(super) fn clear(ws: &Path) -> Result<(), String> {
    set(&format!("path:{}", ws.display()), false, "")
}
