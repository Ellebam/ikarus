//! Tells the person about a worker where no bot reads a mail: a mark and a line on its card in the app.

use super::alone::LINES;
use crate::{clients::orca, workspace};
use slop_core::api::state;
use std::path::{Path, PathBuf};

/// Starts each line of Ikarus, so that the person sees who wrote it.
const OWN: &str = "Ikarus: ";

/// The last lines that Ikarus wrote on this card. Only they are its own, whatever a line begins with.
fn memory(ws: &Path) -> Result<PathBuf, String> {
    Ok(workspace::location(ws)?.join("card.json"))
}

fn written(ws: &Path) -> Vec<String> {
    let file = memory(ws).ok();
    let mut lines: Vec<String> = file
        .and_then(|file| state::load(&file).ok())
        .unwrap_or_default();
    lines.retain(|line| line.starts_with(OWN));
    lines.extend(LINES.map(|line| format!("{OWN}{line}")));
    lines
}

/// The line of Ikarus at the start of the card and what somebody wrote behind it.
fn split<'a>(card: &'a str, own: &[String]) -> Option<(&'a str, &'a str)> {
    let end = own.iter().filter(|line| card.starts_with(line.as_str()));
    end.map(String::len).max().map(|end| card.split_at(end))
}

fn shown(place: &str) -> Result<String, String> {
    let shown = orca(&["worktree", "show", "--worktree", place])?;
    let card = shown["worktree"]["comment"].as_str().unwrap_or_default();
    Ok(card.trim_end().into())
}

/// Marks the card as unread. A line of the person or of an agent stays, then the mark is alone.
pub(crate) fn mark(ws: &Path, text: &str) -> Result<(), String> {
    let place = &format!("path:{}", ws.display());
    let card = shown(place)?;
    let own = written(ws);
    let parts = split(&card, &own);
    let mut args = vec!["worktree", "set", "--worktree", place, "--unread"];
    let line = format!("{OWN}{text}");
    let all = format!("--comment={line}{}", parts.map_or("", |(_, rest)| rest));
    if parts.is_some() || card.is_empty() {
        // Saved first, and with the line that stands there now, so a break in between leaves no line that nobody knows.
        let mut lines = vec![line.as_str()];
        lines.extend(parts.map(|(line, _)| line));
        let file = memory(ws)?;
        match state::save(&file, &lines) {
            Ok(()) => args.push(&all),
            // The mark alone still tells the person to look.
            Err(e) => eprintln!(
                "{} cannot be saved, so the card of {} gets its mark without a line: {e}",
                file.display(),
                ws.display()
            ),
        }
    }
    orca(&args).map(drop)
}

/// Takes the line away again once the worker goes on. Without `only` it takes each line of Ikarus.
pub(super) fn clear(ws: &Path, only: &[&str]) -> Result<(), String> {
    let place = &format!("path:{}", ws.display());
    let card = shown(place)?;
    let own = written(ws);
    match split(&card, &own) {
        Some((line, rest)) if only.is_empty() || only.contains(&&line[OWN.len()..]) => {
            // In one word, because the rest can begin with two dashes.
            let rest = &format!("--comment={}", rest.trim_start());
            orca(&["worktree", "set", "--worktree", place, rest]).map(drop)
        }
        _ => Ok(()),
    }
}
