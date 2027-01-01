//! The start sheet, the key `sheet` of `state.json`. The state names task, rules, rights and release
//! of a start already, so the key holds only what it lacks: the number of the task, the chosen model
//! and the hash of the kickoff. `pending.json` names the sheet that its try was made from. An older
//! release keeps the key but does not renew it, and then its try does not name it.
use crate::{clients, repository, workspace};
use serde_json::{Value, json};
use slop_core::api::{release::Digest, state, validate};
use slop_spine::profile::Choice;
use std::{fs, path::Path};

/// What `look` compares, with the words that name it in a refusal.
const CHECKED: [(&str, &[&str]); 7] = [
    (
        "a right",
        &[
            "/grants",
            "/commit",
            "/shipping",
            "/service_actions",
            "/unattended",
            "/proof_owner",
            "/ship_target",
        ],
    ),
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

/// The sheet that this try was made from.
pub(crate) fn of<'a>(state: &'a Value, pending: &Value) -> Option<&'a Value> {
    (pending["sheet"] == digest(state)).then(|| &state["sheet"])
}

fn changed(what: &str, cause: &str) -> String {
    format!("{what} changed after the check. Ikarus starts no worker then{cause}")
}

fn kickoff(state: &Value, file: &Path) -> Result<(), String> {
    let text = fs::read_to_string(file).unwrap_or_default();
    let found = workspace::hash(text.trim_end_matches('\n').as_bytes());
    if state["sheet"]["kickoff_sha256"] != found {
        return Err(changed("the kickoff", ""));
    }
    Ok(())
}

/// The delivered files of the workspace and of its companions.
pub(crate) fn rules(ws: &Path) -> Result<(), String> {
    let check = || {
        let state = workspace::verify(ws)?;
        if state["directory"] == false {
            repository::members(ws, &state)?;
        }
        Ok(())
    };
    check().map_err(|e: String| changed("a rule", &format!(". {e}")))
}

/// The last look before a terminal opens. Only the fixed copies count, because the worker runs those.
pub(crate) fn look(ws: &Path, state: &Value, file: &Path) -> Result<(), String> {
    let saved: Value = state::load(&workspace::location(ws)?.join("state.json"))
        .map_err(|_| changed("the saved state", ""))?;
    for (what, keys) in CHECKED {
        if keys
            .iter()
            .any(|key| saved.pointer(key) != state.pointer(key))
        {
            return Err(changed(what, ""));
        }
    }
    rules(ws)?;
    let release = state["release"].as_str().ok_or("missing release")?;
    workspace::pinned(&Digest::try_from(release.to_owned())?)
        .map_err(|e| changed("the Ikarus release", &format!(". {e}")))?;
    kickoff(state, file)
}

/// The same look in the new pane, right before the agent program starts. `None` means that an older
/// release started this try, so there is nothing to compare.
pub(crate) fn pane(ws: &Path, file: &Path) -> Option<Result<(), String>> {
    let dir = workspace::location(ws).ok()?;
    let load = |name: &str| state::load::<Value>(&dir.join(name)).ok();
    let state = load("state.json")?;
    let pending = load("pending.json")?;
    pending.get("sheet")?;
    if of(&state, &pending).is_none() {
        return Some(Err(changed("the start sheet", "")));
    }
    Some(rules(ws).and_then(|()| kickoff(&state, file)))
}
