use super::{
    orca_raw,
    terminal::{open, records, take, write},
};
use crate::{launch::sheet, workspace};
use serde_json::Value;
use slop_core::api::{app, state};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    time::{Duration, Instant},
};

const RETRY_WINDOW: Duration = Duration::from_secs(5);
const RETRY_PAUSE: Duration = Duration::from_millis(250);

fn valid(value: &str, prefix: &str) -> bool {
    value.strip_prefix(prefix).is_some_and(|id| {
        (1..=128).contains(&id.len())
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    })
}

pub(super) fn saved(path: &Path) -> Result<Option<String>, String> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m)
            if m.is_file()
                && m.nlink() == 1
                && m.mode() & 0o077 == 0
                && m.uid() == rustix::process::getuid().as_raw()
                && m.len() <= 200 => {}
        _ => return Err("unsafe saved inbox".into()),
    }
    let text = fs::read_to_string(path).map_err(|_| "invalid saved inbox")?;
    let id = text.trim();
    if !valid(id, "run_") {
        return Err("invalid saved inbox".into());
    }
    Ok(Some(id.into()))
}

/// The exit code of a start that the pane refuses. Older releases never end with it. They end with 1
/// or 2 without an inbox, and then the worker starts with a notice.
pub(super) const REFUSED: u8 = 76;

// This runs in the new pane. Only that process inherits the new terminal handle.
pub fn bootstrap() -> Result<(), (u8, String)> {
    let here = || -> Result<_, String> {
        let ws = std::env::current_dir().map_err(|_| "missing workspace")?;
        let home = std::env::var_os("HOME").ok_or("missing home")?;
        Ok((ws, records(Path::new(&home))))
    };
    let (ws, records) = here().map_err(|e| (REFUSED, e))?;
    // The start command of an older release does not ask for the look and pipes no kickoff.
    let kickoff = std::env::var_os("PLOT_SESSION_SHEET")
        .map(|_| std::io::read_to_string(std::io::stdin()).unwrap_or_default());
    if kickoff.is_some() {
        own(&ws, &records).map_err(|e| (REFUSED, format!("{e}. Ikarus starts no worker then")))?;
    }
    let inbox = inbox(&ws, &records, kickoff.is_some());
    // The look comes last, because the inbox can take seconds.
    if let Some(kickoff) = kickoff {
        sheet::pane(&ws, &kickoff).map_err(|e| (REFUSED, e))?;
    }
    inbox.map_err(|e| (1, format!("task inbox unavailable: {e}")))
}

/// The first step of a tab. It saves its own handle, because the launcher can end before it knows it. A tab whose start
/// has a terminal already, or whose sheet is another one, takes nothing.
fn own(ws: &Path, records: &Path) -> Result<(), String> {
    let start = sheet::newest(ws)?;
    if start["app"].is_null() {
        return Ok(());
    }
    if start["app"] != app::current().name {
        return Err("this start belongs to another app".into());
    }
    let handle = std::env::var("ORCA_TERMINAL_HANDLE").unwrap_or_default();
    if !valid(&handle, "term_") {
        return Err("this tab has no handle. Use --redispatch or a tab of the app".into());
    }
    if !open(&start) {
        return Ok(());
    }
    let state: Value = state::load(&workspace::location(ws)?.join("state.json"))
        .map_err(|_| "the saved state cannot be read")?;
    if sheet::of(&state, &start).is_none() {
        return Ok(());
    }
    let task = state["task"].as_str().ok_or("missing task")?;
    if take(&records.join(format!("{task}.orca")), &handle)? != handle {
        return Err("another tab has this start".into());
    }
    Ok(())
}

/// With `look` it asks before each step whether the next start came, because the app can be slow to answer.
fn inbox(ws: &Path, records: &Path, look: bool) -> Result<(), String> {
    let newest = || look.then(|| sheet::newest(ws)).transpose().map(|_| ());
    let state = workspace::verify(ws)?;
    let task = state["task"].as_str().ok_or("missing task")?;
    let path = records.join(format!("{task}.run"));
    let previous = saved(&path)?;
    let handle = std::env::var("ORCA_TERMINAL_HANDLE").map_err(|_| "missing terminal")?;
    if !valid(&handle, "term_") {
        return Err("invalid terminal".into());
    }
    let mut deadline: Option<Instant> = None;
    let mut retries = 0;
    let binding = loop {
        let mut retry = false;
        let result = bind(&state, &handle, previous.as_deref(), task, |args| {
            newest()?;
            let timeout = match deadline {
                Some(end) => end.saturating_duration_since(Instant::now()),
                None => Duration::from_secs(30),
            };
            let call = format!("{} {}", args[0], args[1]);
            if timeout.is_zero() {
                return Err(format!("Orca {call}: timeout"));
            }
            orca_raw(args, timeout).map_err(|error| {
                let code = error.code();
                retry = args[1] != "run-create"
                    && matches!(code, "stable_pane_required" | "terminal_handle_stale");
                format!("Orca {call}: {}", error.reason())
            })
        });
        if !retry || retries == 2 {
            break result?;
        }
        let end = deadline.get_or_insert_with(|| Instant::now() + RETRY_WINDOW);
        if Instant::now() + RETRY_PAUSE >= *end {
            break result?;
        }
        retries += 1;
        std::thread::sleep(RETRY_PAUSE);
        // Never switch tasks or turn a lost saved Run into a fresh creation.
        if workspace::verify(ws)? != state || saved(&path)? != previous {
            return Err("workspace or saved inbox changed".into());
        }
    };
    let run = &binding["run"];
    let id = run["id"].as_str().ok_or("missing inbox")?;
    if !valid(id, "run_")
        || run["coordinator_handle"] != handle
        || run["objective"] != task
        || run["legacy"] != 0
        || previous.as_deref().is_some_and(|p| p != id)
    {
        return Err("foreign inbox binding".into());
    }
    newest()?;
    write(&path, &format!("{id}\n"), 0o600)
}

fn bind(
    state: &Value,
    handle: &str,
    previous: Option<&str>,
    task: &str,
    mut orca: impl FnMut(&[&str]) -> Result<Value, String>,
) -> Result<Value, String> {
    let list = orca(&["terminal", "list", "--limit", "1000"])?;
    let mut matching = list["terminals"]
        .as_array()
        .ok_or("invalid terminal list")?
        .iter()
        .filter(|row| row["handle"] == handle);
    if list["truncated"] != false
        || matching
            .next()
            .is_none_or(|row| row["worktreePath"] != state["worktree"])
        || matching.next().is_some()
    {
        return Err("unconfirmed terminal".into());
    }
    let current = orca(&["orchestration", "run-current", "--from", handle, "--full"])?;
    if !current.get("run").ok_or("missing binding")?.is_null() {
        Ok(current)
    } else if let Some(id) = previous {
        orca(&[
            "orchestration",
            "run-use",
            "--id",
            id,
            "--from",
            handle,
            "--full",
        ])
    } else {
        orca(&[
            "orchestration",
            "run-create",
            "--from",
            handle,
            "--objective",
            task,
            "--full",
        ])
    }
}
