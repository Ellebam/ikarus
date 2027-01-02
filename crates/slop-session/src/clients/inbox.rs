use super::{
    ask, orca_raw,
    terminal::{open, owner, records, restart, take, write},
};
use crate::{launch::sheet, workspace};
use serde_json::{Value, json};
use slop_core::api::{app, state};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    time::{Duration, Instant},
};

const RETRY_WINDOW: Duration = Duration::from_secs(5);
const RETRY_PAUSE: Duration = Duration::from_millis(250);
/// After a crash the app needs a while until its list is complete.
const REOPENED: Duration = Duration::from_secs(10);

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

const OTHER: &str = "another tab has this start";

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
    let refuse = |mut e: String| {
        if !e.contains(sheet::NONE) {
            e = format!("{e}. {}", sheet::NONE);
        }
        (REFUSED, e)
    };
    let first = kickoff.is_some().then(|| own(&ws, &records)).transpose();
    let first = first.map_err(refuse)?;
    let mut place = None;
    let inbox = inbox(&ws, &records, first.as_ref(), &mut place);
    // The look comes last, because the inbox can take seconds.
    if let (Some(kickoff), Some(first)) = (kickoff, &first) {
        sheet::pane(&ws, &kickoff, first).map_err(|e| (REFUSED, e))?;
        begin(&ws, &records, first, place).map_err(refuse)?;
    }
    inbox.map_err(|e| (1, format!("task inbox unavailable: {e}")))
}

/// The last step of a tab. The next start finds this note and closes the tab first, so it does not matter how long the
/// agent takes to come. The shell that waits for this program becomes the agent, so both have one number.
fn begin(ws: &Path, records: &Path, first: &Value, place: Option<String>) -> Result<(), String> {
    let _held = sheet::hold(ws)?;
    let file = workspace::location(ws)?.join("pending.json");
    // An older release replaces the record without the lock, so this look comes as late as it can.
    let mut start = sheet::newest(ws, Some(first))?;
    // An older release made this start and looks for no note.
    if start["number"].is_null() {
        return Ok(());
    }
    if sheet::runs(&start)? == Some(true) {
        return Err("the worker of this start runs already".into());
    }
    // Somebody gave the start up since the look.
    if start["sheet"] != first["sheet"] {
        return Err(sheet::lost(ws));
    }
    let handle = std::env::var("ORCA_TERMINAL_HANDLE").unwrap_or_default();
    // The app can lose this tab while it waits, and then a new one in its pane has the start.
    let has = if open(&start) {
        let task = start["task"].as_str().ok_or("missing task")?;
        owner(&records.join(format!("{task}.orca")))?
    } else {
        start["terminal"].as_str().map(str::to_owned)
    };
    // An older release wrote no app and lets each tab run its start.
    if start["app"].is_string() && has.as_ref() != Some(&handle) {
        return Err(OTHER.into());
    }
    let shell = rustix::process::getppid().ok_or("this tab has no shell")?;
    let pid = shell.as_raw_nonzero().get() as u32;
    let born = workspace::born(pid)?.ok_or("the shell of this tab ended")?;
    start["begun"] = json!({"pid": pid, "born": born, "terminal": handle});
    if let Some(place) = place {
        start["pane"] = json!(place);
    }
    state::save(&file, &start).map_err(|_| "cannot save the record of this start".into())
}

/// The first step of a tab, with the record of its start. It saves its own handle, because the launcher can end before
/// it knows it. A tab whose sheet is another one takes nothing.
fn own(ws: &Path, records: &Path) -> Result<Value, String> {
    let start = sheet::newest(ws, None)?;
    if start["app"].is_null() {
        return Ok(start);
    }
    if sheet::ended(&start) {
        return Err(sheet::lost(ws));
    }
    if start["app"] != app::current().name {
        return Err("this start belongs to another app".into());
    }
    let handle = std::env::var("ORCA_TERMINAL_HANDLE").unwrap_or_default();
    if !valid(&handle, "term_") {
        return Err("this tab has no handle. Use --redispatch or a tab of the app".into());
    }
    // An older release lets each tab run a start that has its terminal.
    if !open(&start) && (start["number"].is_null() || start["terminal"] == handle) {
        return Ok(start);
    }
    let state: Value = state::load(&workspace::location(ws)?.join("state.json"))
        .map_err(|_| "the saved state cannot be read")?;
    if open(&start) && sheet::of(&state, &start).is_none() {
        return Ok(start);
    }
    let task = state["task"].as_str().ok_or("missing task")?;
    let file = records.join(format!("{task}.orca"));
    let has = match start["terminal"].as_str() {
        Some(tab) => tab.to_owned(),
        None => {
            let _held = sheet::hold(ws)?;
            sheet::newest(ws, Some(&start))?;
            take(&file, &handle)?
        }
    };
    if has != handle {
        again(ws, &start, &file, &has, &handle)
            .map_err(|e| format!("{e}. Use that tab, or run {}", restart(ws, &state)))?;
    }
    Ok(start)
}

/// After a crash the app opens a tab again with a new handle in the same pane. Only the list of the app says so, because
/// a tab gives its variables to each program in it. Without an answer this tab waits a while and then starts nothing.
fn again(ws: &Path, start: &Value, file: &Path, has: &str, handle: &str) -> Result<(), String> {
    if start["pane"].is_null() {
        return Err(OTHER.into());
    }
    let deadline = Instant::now() + REOPENED;
    let rows = loop {
        let list = ask(app::current(), &["terminal", "list", "--limit", "1000"]);
        let list = list.and_then(|list| {
            let all = list["truncated"] == false;
            all.then_some(list)
                .ok_or("the app does not show all its tabs".into())
        });
        let late = Instant::now() >= deadline;
        match list {
            Ok(list) => {
                let rows = list["terminals"].as_array().ok_or("missing terminals")?;
                if late || rows.iter().any(|row| row["handle"] == handle) {
                    break rows.clone();
                }
            }
            Err(e) if late => {
                return Err(format!(
                    "nobody knows whether another tab has this start: {e}"
                ));
            }
            Err(_) => (),
        }
        std::thread::sleep(RETRY_PAUSE);
        sheet::newest(ws, Some(start))?;
    };
    let row = |handle: &str| rows.iter().find(|row| row["handle"] == handle);
    if start["pane"] != json!(row(handle).and_then(sheet::place)) {
        return Err(OTHER.into());
    }
    let _held = sheet::hold(ws)?;
    let pending = workspace::location(ws)?.join("pending.json");
    let mut now = sheet::newest(ws, Some(start))?;
    // The list alone does not say that the worker ended, and its tab can have begun it since the first look.
    match sheet::runs(&now)? {
        Some(false) => (),
        None if row(has).is_none() => (),
        _ => return Err(OTHER.into()),
    }
    let saved = owner(file)?;
    if ![Some(has), Some(handle)].contains(&saved.as_deref()) {
        return Err(OTHER.into());
    }
    write(file, handle, 0o600)?;
    if !open(&now) {
        now["terminal"] = json!(handle);
        state::save(&pending, &now).map_err(|_| "cannot save the record of this start")?;
    }
    Ok(())
}

/// With the record of the first look it asks before each step whether the next start came, because the app can be slow to
/// answer. It also notes the pane that the app shows for this tab.
fn inbox(
    ws: &Path,
    records: &Path,
    first: Option<&Value>,
    place: &mut Option<String>,
) -> Result<(), String> {
    let newest = || first.map_or(Ok(()), |f| sheet::newest(ws, Some(f)).map(|_| ()));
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
            let reply = orca_raw(args, timeout).map_err(|error| {
                let code = error.code();
                retry = args[1] != "run-create"
                    && matches!(code, "stable_pane_required" | "terminal_handle_stale");
                format!("Orca {call}: {}", error.reason())
            })?;
            let mut rows = reply["terminals"].as_array().into_iter().flatten();
            if let Some(row) = rows.find(|row| row["handle"] == handle) {
                *place = sheet::place(row);
            }
            Ok(reply)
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
    let _held = first.map(|_| sheet::hold(ws)).transpose()?;
    newest()?;
    write(&path, &format!("{id}\n"), 0o600)
}

/// So many pages of 100 inboxes are read at most.
const PAGES: u8 = 50;

/// A confirmed worker whose inbox file is gone gets it back from the list of its app. The app lets nobody ask in the name
/// of another tab, so the list is the only way.
pub(super) fn found(ws: &Path, file: &Path, start: &Value) -> Result<(), String> {
    // A restart keeps a damaged file as it is.
    let damaged = |e| format!("{e}. Remove {} first", file.display());
    if saved(file).map_err(damaged)?.is_some() {
        return Ok(());
    }
    let app = super::terminal::opener(start)?;
    let mut own = Vec::new();
    let mut next: Option<String> = None;
    let mut pages = 0;
    loop {
        let mut args = vec!["orchestration", "run-list", "--limit", "100", "--full"];
        if let Some(cursor) = &next {
            args.extend(["--cursor", cursor]);
        }
        let list = ask(app, &args)?;
        let rows = list["runs"].as_array().ok_or("invalid list of inboxes")?;
        own.extend(rows.iter().filter_map(|run| {
            let own = run["coordinator_handle"] == start["terminal"]
                && run["objective"] == start["task"]
                && run["legacy"] == 0;
            own.then(|| run["id"].as_str().unwrap_or_default().to_owned())
        }));
        next = list["nextCursor"].as_str().map(str::to_owned);
        if next.is_none() {
            break;
        }
        pages += 1;
        if pages == PAGES {
            return Err("the list of inboxes does not end".into());
        }
    }
    let [id] = &own[..] else {
        return Err(format!("{} has {} inboxes of its tab", app.name, own.len()));
    };
    if !valid(id, "run_") {
        return Err("invalid inbox".into());
    }
    let _held = sheet::hold(ws)?;
    if !sheet::last(ws, start) {
        return Err("another start came".into());
    }
    // The tab can have written it since the first look.
    if saved(file)?.is_some() {
        return Ok(());
    }
    write(file, &format!("{id}\n"), 0o600)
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
    let run = current.get("run").ok_or("missing binding")?;
    // In a tab that the app opened again the saved inbox still has the old handle, so this tab takes it over.
    let moved = previous.is_some_and(|id| run["id"] == id) && run["coordinator_handle"] != handle;
    if !run.is_null() && !moved {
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
