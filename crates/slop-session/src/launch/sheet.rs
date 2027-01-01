//! The start sheet, the key `sheet` of `state.json`. The state names task, rules, rights and release
//! of a start already, so the key holds only what it lacks: the number of the task, the chosen model
//! and the hash of the kickoff. `pending.json` names the sheet that its try was made from. An older
//! release keeps the key but does not renew it, and then its try does not name it.
use crate::{clients, repository, workspace};
use serde_json::{Value, json};
use slop_core::{
    api::{release::Digest, state, validate},
    config::Config,
};
use slop_spine::profile::Choice;
use std::{fs, path::Path};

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

fn changed(what: &str, cause: &str) -> String {
    format!("{what} changed after the check. Ikarus starts no worker then{cause}")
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

/// The record of the last start, for a tab of it. A tab gets the time of its start with its command, so it is an old one
/// when a later start wrote the record. A record that cannot be read lets no tab through.
pub(crate) fn newest(ws: &Path) -> Result<Value, String> {
    let start: Value = state::load(&workspace::location(ws)?.join("pending.json"))
        .map_err(|_| changed("the record of this start", ""))?;
    let own = std::env::var("PLOT_SESSION_START").unwrap_or_default();
    if own.parse().is_ok_and(|own: u64| start["time"] != own) {
        return Err("this tab belongs to an older start".into());
    }
    Ok(start)
}

/// The same look in the new pane, right before the agent program starts. `text` is the kickoff as
/// that program gets it.
pub(crate) fn pane(ws: &Path, text: &str) -> Result<(), String> {
    let record = || changed("the record of this start", "");
    let load = |name: &str| {
        let dir = workspace::location(ws)?;
        state::load::<Value>(&dir.join(name)).map_err(|_| record())
    };
    let pending = newest(ws)?;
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
        let note = json!({"time": pending["time"], "cause": cause});
        let _ = workspace::location(ws).map(|dir| state::save(&dir.join(REFUSED), &note));
    })?;
    // The next start can come during the look.
    newest(ws).map(|_| ())
}

/// Why the pane refused this try, if it did.
pub(crate) fn refused(ws: &Path, pending: &Value) -> Option<String> {
    let note: Value = state::load(&workspace::location(ws).ok()?.join(REFUSED)).ok()?;
    let cause = note["cause"].as_str()?;
    (note["time"] == pending["time"]).then(|| cause.to_owned())
}
