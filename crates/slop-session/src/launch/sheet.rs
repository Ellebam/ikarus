//! The start sheet, the key `sheet` of `state.json`. The state names task, rules, rights and release
//! of a start already, so the key holds only what it lacks: the number of the task, the chosen model
//! and the hash of the kickoff. `pending.json` names the sheet that its try was made from. An older
//! release keeps the key but does not renew it, and then its try does not name it.
use crate::{clients, repository, workspace};
use serde_json::{Value, json};
use slop_core::{
    api::{lock::Lock, release::Digest, state, validate},
    config::Config,
};
use slop_spine::profile::Choice;
use std::{fs, path::Path, time::Duration};

const REFUSED: &str = "refused.json";
const RIGHTS: &[&str] = &[
    "/grants",
    "/commit",
    "/shipping",
    "/service_actions",
    "/unattended",
    "/proof_owner",
    "/ship_target",
    "/repository_add",
];
/// What both looks compare, with the words that name it in a refusal.
const CHECKED: [(&str, &[&str]); 7] = [
    ("a right", RIGHTS),
    ("the manager", &["/manager_run"]),
    ("a rule", &["/files", "/roots", "/exclude_sha256"]),
    ("the Ikarus release", &["/release"]),
    (
        "the agent or its model",
        &["/tool", "/spine_digest", "/sheet/worker"],
    ),
    ("the kickoff", &["/sheet/kickoff_sha256"]),
    ("the number of the worker", &["/sheet/number"]),
];

/// The number that a saved state names. It can come from another computer, so only its form counts.
pub(super) fn number(state: &Value) -> Option<String> {
    let number = state["sheet"]["number"].as_str();
    number
        .filter(|n| validate::is_uuid_lower(n))
        .map(str::to_owned)
}

/// Writes the sheet of the next start. A worker keeps its number. A new one is random, so two
/// computers never have to ask each other.
pub(super) fn renew(state: &mut Value, worker: &Choice, kickoff: &str) {
    let number = number(state).unwrap_or_else(clients::uuid);
    state["sheet"] = json!({
        "number": number,
        "worker": worker,
        "kickoff_sha256": workspace::hash(kickoff.as_bytes()),
    });
}

/// What a companion repository keeps of the sheet.
pub(crate) fn companion(state: &Value) -> Value {
    number(state).map_or(Value::Null, |number| json!({"number": number}))
}

/// The name of this sheet in the record of a try.
pub(crate) fn digest(state: &Value) -> String {
    workspace::hash(state["sheet"].to_string().as_bytes())
}

/// One hash for each row of `CHECKED`, for the record of a try. The look in the pane compares them.
pub(crate) fn checked(state: &Value) -> Vec<String> {
    let row = |keys: &[&str]| json!(keys.iter().map(|k| state.pointer(k)).collect::<Vec<_>>());
    let hash = |(_, keys): &(&str, &[&str])| workspace::hash(row(keys).to_string().as_bytes());
    CHECKED.iter().map(hash).collect()
}

/// The sheet that this try was made from.
pub(crate) fn of<'a>(state: &'a Value, pending: &Value) -> Option<&'a Value> {
    (pending["sheet"] == digest(state)).then(|| &state["sheet"])
}

pub(crate) const NONE: &str = "Ikarus starts no worker then";

pub(crate) fn changed(what: &str, cause: &str) -> String {
    format!("{what} changed after the check. {NONE}{cause}")
}

/// Whether somebody gave this start up. A record that lacks its sheet is a damaged one, and its launcher gets the reason.
pub(crate) fn ended(start: &Value) -> bool {
    start.get("sheet") == Some(&Value::Null)
}

/// A tab without a usable record of its start. Nobody waits for it, so it names the way out itself.
pub(crate) fn lost(ws: &Path) -> String {
    let way = saved(ws).map(|state| crate::clients::restart(ws, &state));
    let way = way.map_or(String::new(), |way| format!(". Run {way}"));
    changed("the record of this start", &way)
}

fn kickoff(state: &Value, text: &str) -> Result<(), String> {
    let found = workspace::hash(text.trim_end_matches('\n').as_bytes());
    if state["sheet"]["kickoff_sha256"] != found {
        return Err(changed("the kickoff", ""));
    }
    Ok(())
}

/// The rights of a new worker were made for the switch as it was at the check.
fn switch(notes: Option<bool>) -> Result<(), String> {
    let now = || {
        let paths = workspace::home()?;
        let config = Config::load(&paths, []).map_err(|e| e.to_string())?;
        Ok::<_, String>(config.mainframe())
    };
    if notes.is_some_and(|was| now() != Ok(was)) {
        return Err(changed("the switch for the notes", ""));
    }
    Ok(())
}

/// The delivered files of the workspace and of its companions.
fn rules(ws: &Path) -> Result<(), String> {
    let check = || {
        let state = workspace::verify(ws)?;
        if state["directory"] == false {
            repository::members(ws, &state)?;
        }
        Ok(())
    };
    check().map_err(|e: String| changed("a rule", &format!(". {e}")))
}

fn saved(ws: &Path) -> Result<Value, String> {
    state::load(&workspace::location(ws)?.join("state.json"))
        .map_err(|_| changed("the saved state", ""))
}

fn same(saved: &Value, state: &Value, keys: &[&str]) -> bool {
    keys.iter()
        .all(|key| saved.pointer(key) == state.pointer(key))
}

/// Whether a restart can go on. It needs the delivered files, rights, tool and release as they were.
pub(crate) fn restarts(ws: &Path, state: &Value, notes: Option<bool>) -> bool {
    let fixed =
        |saved: &Value| same(saved, state, RIGHTS) && same(saved, state, &["/tool", "/release"]);
    rules(ws).is_ok() && switch(notes).is_ok() && saved(ws).is_ok_and(|saved| fixed(&saved))
}

/// The last look before a terminal opens. Only the fixed copies count, because the worker runs those.
pub(crate) fn look(
    ws: &Path,
    state: &Value,
    notes: Option<bool>,
    file: &Path,
) -> Result<(), String> {
    let saved = saved(ws)?;
    for (what, keys) in CHECKED {
        if !same(&saved, state, keys) {
            return Err(changed(what, ""));
        }
    }
    rules(ws)?;
    switch(notes)?;
    let release = state["release"].as_str().ok_or("missing release")?;
    workspace::pinned(&Digest::try_from(release.to_owned())?)
        .map_err(|e| changed("the Ikarus release", &format!(". {e}")))?;
    kickoff(state, &fs::read_to_string(file).unwrap_or_default())
}

/// Holds the record of the last start, so that nobody replaces it between a look and a write. The system frees it when
/// its holder ends. Nobody asks the app meanwhile, because the app can take long.
pub(crate) fn hold(ws: &Path) -> Result<Lock, String> {
    let file = workspace::location(ws)?.join("pending.lock");
    Lock::within(Duration::from_secs(5), || Lock::acquire(&file))
        .map_err(|_| "the record of this start is busy. Repeat this in a moment".into())
}

/// The pane of this tab in a list of the app. It stays when the app opens the tab again with a new handle.
pub(crate) fn place(row: &Value) -> Option<String> {
    let (tab, leaf) = (row["tabId"].as_str()?, row["leafId"].as_str()?);
    Some(format!("{tab}:{leaf}"))
}

/// Whether the tab of this start begins its worker or runs it. A number of a process can belong to another one by now, so
/// its start counts too. Nothing when no tab came that far.
pub(crate) fn runs(start: &Value) -> Result<Option<bool>, String> {
    let begun = &start["begun"];
    let Some(pid) = begun["pid"].as_u64().and_then(|p| u32::try_from(p).ok()) else {
        return Ok(None);
    };
    let born = workspace::born(pid)?;
    Ok(Some(born.is_some() && begun["born"] == json!(born)))
}

/// The record of the last start, for a tab of it. A tab gets number and time of its start with its command and keeps the
/// record of its first look, so it is an old one when a later start wrote the record. An older release gave the time
/// alone. A record that cannot be read lets no tab through.
pub(crate) fn newest(ws: &Path, first: Option<&Value>) -> Result<Value, String> {
    let start: Value =
        state::load(&workspace::location(ws)?.join("pending.json")).map_err(|_| lost(ws))?;
    let word = |name| std::env::var(name).unwrap_or_default();
    let (own, mut time) = (word("PLOT_SESSION_START"), word("PLOT_SESSION_TIME"));
    if own.parse::<u64>().is_ok() {
        time.clone_from(&own);
    }
    if time.parse().is_ok_and(|time: u64| start["time"] != time)
        || validate::is_uuid_lower(&own) && start["number"] != own
        || first.is_some_and(|first| !this(first, &start))
    {
        return Err("this tab belongs to an older start".into());
    }
    Ok(start)
}

/// Whether both records are of the same start. Somebody can set the clock back, so the time alone does not tell.
fn this(one: &Value, other: &Value) -> bool {
    ["number", "time"].iter().all(|key| one[key] == other[key])
}

/// Whether this is still the last start, for the launcher. It can sit in a tab that has the number of another start.
pub(crate) fn last(ws: &Path, start: &Value) -> bool {
    let file = workspace::location(ws).map(|dir| dir.join("pending.json"));
    file.is_ok_and(|file| state::load(&file).is_ok_and(|now| this(&now, start)))
}

/// Writes the terminal into the record of this start. Its tab can have written there too by now.
pub(crate) fn bind(ws: &Path, start: &Value, tab: &str) -> Result<Value, String> {
    let _held = hold(ws)?;
    let file = workspace::location(ws)?.join("pending.json");
    // A damaged record gets the text of its launcher back.
    let mut now = state::load(&file).unwrap_or_else(|_| start.clone());
    if !this(&now, start) {
        return Err("another start came".into());
    }
    now["terminal"] = json!(tab);
    state::save(&file, &now).map_err(|_| "cannot bind terminal")?;
    Ok(now)
}

/// The same look in the new pane, right before the agent program starts. `text` is the kickoff as
/// that program gets it.
pub(crate) fn pane(ws: &Path, text: &str, first: &Value) -> Result<(), String> {
    let record = || changed("the record of this start", "");
    let load = |name: &str| {
        let dir = workspace::location(ws)?;
        state::load::<Value>(&dir.join(name)).map_err(|_| record())
    };
    let pending = newest(ws, Some(first))?;
    let look = || {
        let state = load("state.json")?;
        let found = json!(checked(&state));
        for (row, (what, _)) in CHECKED.iter().enumerate() {
            if pending["checked"][row] != found[row] {
                return Err(changed(what, ""));
            }
        }
        of(&state, &pending).ok_or_else(record)?;
        rules(ws)?;
        switch(pending["notes"].as_bool())?;
        kickoff(&state, text)
    };
    look().inspect_err(|cause| {
        // Only this note tells the launcher that no worker runs. Without it the start is unconfirmed.
        let note = json!({"number": pending["number"], "time": pending["time"], "cause": cause});
        let save = || {
            let _held = hold(ws)?;
            let file = workspace::location(ws)?.join(REFUSED);
            // The next start can have its own note already.
            newest(ws, Some(first))?;
            state::save(&file, &note).map_err(|e| e.to_string())
        };
        let _ = save();
    })
}

/// Why the pane refused this try, if it did.
pub(crate) fn refused(ws: &Path, pending: &Value) -> Option<String> {
    let note: Value = state::load(&workspace::location(ws).ok()?.join(REFUSED)).ok()?;
    let cause = note["cause"].as_str()?;
    this(&note, pending).then(|| cause.to_owned())
}
