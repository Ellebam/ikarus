//! Looks at the workers of this computer that have no manager, where the person wants no bot. The two-minute job runs it.

use super::{
    ORPHAN, SIGNED_OUT, card, inventory, now, observe,
    progress::{Member, Progress},
    watch::{load, member_row, save},
};
use crate::workspace;
use serde_json::{Value, json};
use slop_core::api::state;
use std::{collections::BTreeSet, path::Path};

const STALLED: &str = "this worker shows no progress. Open it and look what it waits for.";
const LOST: &str = "no agent runs here any more, and the work was not finished. Open it to go on.";
const LATE: &str =
    "this worker still waits after the time it named. Open it and look at its notes.";
const SIGN_IN: &str =
    "the Claude sign-in on this computer has ended. Sign in again, then tell this worker to go on.";
/// The lines of this job. The check of restarts has its own.
pub(super) const LINES: [&str; 4] = [STALLED, LOST, LATE, SIGN_IN];

fn without_manager(ws: &str) -> bool {
    let file = workspace::location(Path::new(ws)).map(|dir| dir.join("state.json"));
    let Some(data) = file.ok().and_then(|file| state::load::<Value>(&file).ok()) else {
        return false;
    };
    data["run"] == "worker"
        && data["worktree"] == ws
        && data["manager_run"].as_str().unwrap_or_default().is_empty()
}

/// What the person has to know now, once for each stall, each wait and each ended sign-in.
fn trouble(
    w: &Member,
    row: &Value,
    p: &mut Progress,
    signed_out: &mut Value,
) -> Option<&'static str> {
    let t = now();
    // The app shows the end of a turn itself. What the person writes next starts a new window.
    if row["state"] == "working" && !p.at_work() {
        p.clear_stall(t);
    }
    // Only an answer after the last notice shows that somebody signed in again.
    let again = signed_out.is_null() || row["answered"].as_u64() > signed_out.as_u64();
    if row["wait"] == SIGNED_OUT && again {
        *signed_out = row["signedOut"].clone();
        return Some(SIGN_IN);
    }
    if p.wait(w, row, t).is_some_and(|item| item["last"] != true) {
        p.sent("wait-over", t);
        return Some(LATE);
    }
    let told = p.has_stall_notice();
    // Many workers leave the line of an old wait in their notes. It hides no later stall.
    let mut row = row.clone();
    if row["waiting"] == true && p.left_wait() {
        row["waiting"] = false.into();
    }
    let stalled = p.stall(w, &row, t).is_some();
    if p.moved_on() {
        p.clear_stall(t);
        return None;
    }
    if !stalled || told || !p.at_work() {
        return None;
    }
    p.sent("nudge", t);
    Some(if row["state"] == ORPHAN {
        LOST
    } else {
        STALLED
    })
}

/// What the last run saw. Damage costs the clocks of the workers, but it never ends the alarms.
fn remembered(file: &Path) -> Result<Value, String> {
    let anew = |what: &str| {
        let file = file.display();
        eprintln!("{file} was damaged, so the clocks of {what} start anew.");
    };
    let mut rows = match load(file) {
        Ok(None) => vec![],
        Ok(Some(Value::Object(mut data))) if data.get("workers").is_some_and(Value::is_array) => {
            serde_json::from_value(data["workers"].take()).unwrap_or_default()
        }
        _ => {
            // A folder in its place can hold something of the person, so it moves aside.
            std::fs::remove_file(file)
                .or_else(|_| std::fs::rename(file, file.with_extension("damaged")))
                .map_err(|e| format!("{} is damaged and stays: {e}", file.display()))?;
            anew("all workers");
            vec![]
        }
    };
    let all = rows.len();
    rows.retain(|row| Progress::load_row(row).is_ok());
    if rows.len() < all {
        anew("some workers");
    }
    Ok(json!({"workers":rows}))
}

pub(crate) fn look(dir: &Path) -> Result<(), String> {
    if crate::mail::bots() {
        return Ok(());
    }
    let file = dir.join("alone.json");
    let previous = remembered(&file)?;
    let saved = |ws: &str| {
        let rows = previous["workers"].as_array();
        rows.and_then(|rows| rows.iter().find(|r| r["workspace"] == ws))
    };
    let trees = inventory("local")?;
    let places: BTreeSet<&str> = trees["worktrees"]
        .as_array()
        .into_iter()
        .flatten()
        // A workspace that never had an agent while this job looked is not a worker that stopped.
        .filter(|tree| {
            tree["agents"].as_array().is_some_and(|a| !a.is_empty())
                || tree["path"].as_str().and_then(saved).is_some()
        })
        .filter_map(|tree| tree["path"].as_str())
        .filter(|ws| without_manager(ws))
        .collect();
    let rows = if places.is_empty() {
        vec![]
    } else {
        observe("local", Some(&places))?.0
    };
    // An app that just started can show less for a moment. The others keep what was known.
    let listed = |ws: &str| {
        let trees = trees["worktrees"].as_array();
        trees.is_some_and(|trees| trees.iter().any(|tree| tree["path"] == ws))
    };
    let known = previous["workers"].as_array().into_iter().flatten();
    let mut workers: Vec<_> = known
        .filter(|row| {
            let ws = row["workspace"].as_str();
            ws.is_some_and(|ws| !listed(ws) && without_manager(ws))
        })
        .cloned()
        .collect();
    for ws in places {
        let old = saved(ws);
        let session = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let live = rows
            .iter()
            .find(|r| r["workspace"] == ws && r["live"] == true);
        let mut w = Member {
            host: "local".into(),
            workspace: ws.into(),
            session: session(live.map_or(
                &old.unwrap_or(&Value::Null)["session"],
                |r| &r["orcaSessionId"],
            )),
            nudged: 0,
            since: now(),
        };
        let same = old.filter(|r| w.matches(r));
        let mut p = same.map_or_else(|| Ok(Progress::default()), Progress::load_row)?;
        p.keep_wait(old);
        match same {
            Some(_) => w.since = p.since,
            None => p.since = w.since,
        }
        let mut signed_out = old.map_or(Value::Null, |r| r["signedOut"].clone());
        // The line about a restart belongs to the chat before it, so a new chat ends each line.
        let mut every = old.is_some_and(|r| r["marked"] == "every" || same.is_none());
        // Nothing is known about a new worker, or the memory got lost. Then an old line may still stand there.
        let mut marked = every || old.is_none_or(|r| r["marked"] == true);
        if let Some(row) = member_row(&w, &rows).filter(|r| r["activityRead"] == true) {
            let before = (p.record(&w), signed_out.clone());
            if let Some(text) = trouble(&w, row, &mut p, &mut signed_out) {
                match card::mark(Path::new(ws), text) {
                    Ok(()) => (marked, every) = (true, false),
                    // The next run tries again.
                    Err(e) => {
                        eprintln!("The card of a worker got no mark: {e}");
                        p = Progress::load_row(&before.0)?;
                        signed_out = before.1;
                    }
                }
            } else if marked
                && !p.has_stall_notice()
                && !p.waits_late()
                && row["wait"] != SIGNED_OUT
            {
                let lines: &[_] = if every { &[] } else { &LINES };
                marked = card::clear(Path::new(ws), lines).is_err();
            }
        }
        let mut record = p.record(&w);
        record["signedOut"] = signed_out;
        record["marked"] = if marked && every {
            "every".into()
        } else {
            marked.into()
        };
        workers.push(record);
    }
    let current = json!({"workers":workers});
    if current != previous {
        save(&file, &current)?;
    }
    Ok(())
}
