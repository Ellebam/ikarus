//! A look at waiting work. Reading the report never delivers it.
mod report;
pub(crate) mod room;
#[cfg(test)]
mod tests;

use super::{activity, watch};
use crate::{
    claims::github::{CLAIM, Repo, labels},
    meter::identity::Identity,
    workspace,
};
use report::Group;
use serde_json::{Value, json};
use slop_core::api::{hex::sha256, lock::Lock, paths, process, state};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::Duration,
};

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    off: bool,
    plans: BTreeMap<String, BTreeSet<std::num::NonZeroU64>>,
}

fn settings(file: &Path) -> Result<Config, String> {
    match state::load(file) {
        Ok(c) => Ok(c),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !file.is_symlink() => {
            Ok(Config::default())
        }
        Err(_) => Err(concat!(
            "Check flow.json in the configuration folder. Use mode 0600 and a JSON object ",
            "with optional off (boolean) and plans (project names mapped to lists of positive issue numbers)."
        ).into()),
    }
}

pub(super) fn enabled(file: &Path) -> bool {
    settings(file).is_ok_and(|config| !config.off)
}

fn due(now: u64, last: u64) -> bool {
    last > now || now - last >= 3600
}

fn covered(event: u64, report: u64, now: u64) -> bool {
    event < report && report <= now
}

fn startable(issue: &Value, selected: &[Value]) -> bool {
    if issue["state"] != "open"
        || !issue["assignees"].as_array().is_some_and(Vec::is_empty)
        || !labels(issue).is_ok_and(|tags| !tags.contains(&CLAIM))
    {
        return false;
    }
    let body = issue["body"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    body.lines()
        .filter_map(|line| {
            line.trim_start_matches([' ', '\t', '-', '+', '*', '_'])
                .strip_prefix("waits for")
        })
        .all(|line| {
            let mut found = false;
            for value in line.split('#').skip(1) {
                let Ok(number) = value
                    .trim_end_matches(|c: char| !c.is_ascii_digit())
                    .parse::<u64>()
                else {
                    return false;
                };
                found = true;
                if !selected
                    .iter()
                    .any(|v| v["number"] == number && v["state"] == "closed")
                {
                    return false;
                }
            }
            found
        })
}

#[derive(Default, serde::Deserialize)]
struct Plan {
    free: Vec<u64>,
    unknown: Vec<u64>,
}

fn unclaimed(repo: &Repo, config: &Config, plans: &mut Value, now: u64) -> Result<Plan, String> {
    let Some(list) = config.plans.get(&repo.name) else {
        return Ok(Plan::default());
    };
    if list.len() > 50 {
        return Err("select at most 50 plan issues".into());
    }
    let cached = &plans[&repo.name];
    if cached["selected"] == json!(list)
        && cached["at"]
            .as_u64()
            .is_some_and(|t| t <= now && now - t < 180)
        && let Ok(answer) = serde_json::from_value(cached.clone())
    {
        return Ok(answer);
    }
    let mut tasks = vec![];
    let mut unknown = vec![];
    for id in list {
        match repo.issue(id.get()) {
            Ok(issue) => tasks.push(issue),
            Err(_) => unknown.push(id.get()),
        }
    }
    let mut free = vec![];
    for issue in tasks.iter().filter(|v| startable(v, &tasks)) {
        let id = issue["number"].as_u64().unwrap();
        let blockers = repo.call(
            "GET",
            &format!("issues/{id}/dependencies/blocked_by?per_page=100"),
            &[],
        );
        match blockers {
            Ok(Value::Array(rows)) if rows.len() < 100 => {
                if rows.iter().all(|v| v["state"] == "closed") {
                    free.push(id);
                }
            }
            _ => unknown.push(id),
        }
    }
    plans[&repo.name] = json!({"selected":list,"at":now,"free":free,"unknown":unknown});
    Ok(Plan { free, unknown })
}

fn pulls(repo: &Repo) -> Result<Vec<Value>, String> {
    let mut cmd = slop_spine::ship::child(&repo.root, "gh")?;
    cmd.args(["pr","list","--repo",&repo.name,"--state","all","--base","main","--limit","100","--json",
        "number,headRefName,state,isDraft,mergeable,mergeStateStatus,statusCheckRollup,createdAt,mergedAt"]);
    let out =
        process::run(&mut cmd, Duration::from_secs(12), 4 << 20).map_err(|e| e.to_string())?;
    if out.code != 0 {
        return Err("cannot read pull requests".into());
    }
    serde_json::from_slice(&out.stdout).map_err(|_| "invalid pull requests".into())
}

fn ledger(dir: &Path, now: u64) -> Result<Vec<Value>, String> {
    match paths::read_mode(&dir.join("cost.jsonl"), 64 << 20, 0o077) {
        Ok(bytes) => Ok(bytes
            .split(|c| *c == b'\n')
            .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
            .filter(|v| {
                v["end"]
                    .as_u64()
                    .is_some_and(|t| t <= now && now - t <= 7 * 86400)
            })
            .collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

struct Work {
    id: Identity,
    branch: Value,
    wait: String,
}

fn worker(ws: &Path) -> Option<(String, String, Work)> {
    let id = Identity::read(ws).ok()?;
    let saved = activity::session(ws)?;
    if saved["run"] != "worker"
        || saved["task"] != id.task
        || saved["tool"] != id.tool
        || saved["commit"] != "allow"
        || workspace::plot_shipping(&saved) != "allow"
    {
        return None;
    }
    let target = activity::ci_target(ws, &saved)?;
    if target["provider"] != "github" {
        return None;
    }
    let manager = match &saved["manager_run"] {
        Value::Null => String::new(),
        Value::String(name) if name.is_empty() => String::new(),
        Value::String(name) if crate::mail::route(name).is_ok_and(|(_, _, bot)| bot) => {
            name.clone()
        }
        _ => return None,
    };
    let notes = activity::head(ws).unwrap_or_default();
    let wait = activity::values(&notes, "Waiting on:")
        .first()
        .copied()
        .unwrap_or_default()
        .to_owned();
    Some((
        target["project"].as_str()?.to_lowercase(),
        manager,
        Work {
            id,
            branch: target["branch"].clone(),
            wait,
        },
    ))
}

fn collect(
    dir: &Path,
    plan: &Config,
    now: u64,
    plans: &mut Value,
    unknown: &mut BTreeSet<String>,
) -> Result<Vec<(String, Identity, Value)>, String> {
    let mut groups = BTreeMap::<_, Vec<Work>>::new();
    for ws in state::workspaces(dir).map_err(|e| e.to_string())? {
        if let Some((project, manager, w)) = worker(&ws) {
            groups.entry((project, manager)).or_default().push(w);
        }
    }
    if groups.is_empty() {
        return Ok(vec![]);
    }
    let workers = super::inventory("local")?;
    let rows = ledger(dir, now)?;
    let mut results = vec![];
    let mut capacity = None;
    let config = workspace::home()?.config();
    for ((project, manager), mut group) in groups {
        group.retain(|w| {
            workers["worktrees"].as_array().unwrap().iter().any(|v| {
                v["path"] == json!(w.id.workspace)
                    && v["agents"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|a| a["hasLivePty"] == true && a["agentType"] == w.id.tool)
            })
        });
        let Some(first) = group.first() else { continue };
        let Some(repo) = Repo::open(&first.id.workspace)
            .ok()
            .filter(|r| r.name == project)
        else {
            unknown.insert(project);
            continue;
        };
        let hash = sha256(repo.remote.as_bytes());
        let history: Vec<_> = rows
            .iter()
            .filter(|r| {
                r["origin"] == hash
                    || (r["kind"] == "review"
                        && r["repository"].as_str().is_some_and(|s| {
                            repo.name.ends_with(&format!("/{}", s.to_lowercase()))
                        })
                        && group.iter().any(|w| r["task"] == w.id.task))
            })
            .cloned()
            .collect();
        let prs = pulls(&repo).unwrap_or_else(|_| {
            unknown.insert(format!("{project} pull requests"));
            vec![]
        });
        let mut facts = Group::default();
        for w in &group {
            facts.observe(&w.id.task, &w.wait, &project, &history, &prs);
            if facts.waiting.last() == Some(&w.id.task)
                && let Some(tree) =
                    activity::git_text(&w.id.workspace, &["rev-parse", "HEAD^{tree}"])
            {
                facts.shared |= !facts.trees.insert(tree);
            }
            if w.wait.is_empty() {
                facts.ready.extend(
                    prs.iter()
                        .filter(|v| v["headRefName"] == w.branch && report::ready(v))
                        .filter_map(|v| v["number"].as_u64()),
                );
            }
        }
        match unclaimed(&repo, plan, plans, now) {
            Ok(answer) => {
                facts.plan = answer.free;
                unknown.extend(answer.unknown.iter().map(|n| format!("{project} #{n}")));
            }
            Err(reason) => {
                unknown.insert(format!("{project} {reason}"));
            }
        }
        let (room, place) = if facts.waiting.is_empty() && facts.plan.is_empty() {
            (false, false)
        } else {
            *capacity.get_or_insert_with(|| room::available(dir, &config))
        };
        for mut finding in facts.findings(&history, &prs, now, room, place) {
            finding["project"] = json!(project);
            results.push((manager.clone(), first.id.clone(), finding));
        }
    }
    Ok(results)
}

fn tell(id: &Identity, manager: &str, finding: &Value, number: &str) -> bool {
    let Some(from) = crate::meter::identity::home()
        .ok()
        .and_then(|h| crate::clients::sender(&id.workspace, &h, &id.task).ok())
        .filter(|s| crate::mail::id(s, "term_") && id.terminal.as_ref().is_none_or(|t| t == s))
    else {
        return false;
    };
    if !worker(&id.workspace).is_some_and(|(_, current, w)| current == manager && w.id == *id) {
        return false;
    }
    let Ok((host, to, true)) = crate::mail::route(manager) else {
        return false;
    };
    let mut args = vec!["orchestration", "send"];
    if let Some(h) = host {
        args.extend(["--on", h]);
    }
    let subject = format!(
        "Flow {} in {}",
        finding["kind"].as_str().unwrap(),
        finding["project"].as_str().unwrap()
    );
    args.extend([
        "--from",
        &from,
        "--to",
        to,
        "--type",
        "handoff",
        "--subject",
        &subject,
        "--body-file",
        "-",
        "--json",
        "--full",
    ]);
    let text = format!(
        "{}\nNext step: {}\nThis observation grants no authority.",
        finding["work"].as_str().unwrap(),
        finding["next"].as_str().unwrap()
    );
    let receipt = crate::mail::send_once(&args, Some(number), &text, Duration::from_secs(10));
    receipt["sent"] == true
        || receipt["error"]
            .as_str()
            .is_some_and(|s| s.contains("request_mismatch"))
}

pub(crate) fn run(event: bool, hourly: bool) -> Result<Value, String> {
    let requested = super::now();
    let home = workspace::home()?;
    let dir = home.state();
    let config = settings(&home.config().join("flow.json"))?;
    let path = dir.join("flow.json");
    let empty = json!({"findings":[],"attention":[],"unknown":[]});
    if config.off || !dir.is_dir() {
        return Ok(empty);
    }
    let _guard = if event {
        Some(Lock::wait(&dir.join("flow.lock"), |_| {}).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let old = watch::load(&path)?.unwrap_or_default();
    let began = super::now();
    let now = began / 1000;
    if event && covered(requested, old["began"].as_u64().unwrap_or(0), began)
        || hourly && !due(now, old["at"].as_u64().unwrap_or(0))
    {
        return Ok(empty);
    }
    let mut plans = json!({});
    if event {
        for project in config.plans.keys() {
            plans[project] = old["plans"][project].clone();
        }
    }
    let mut seen = json!({});
    // Keep the high count through brief pressure spikes. A return clears the absence timer.
    if let Some(previous) = old["seen"].as_object() {
        for (key, mark) in previous {
            let away = mark["away"].as_u64().unwrap_or(now);
            if mark.is_object() && !due(now, away) {
                seen[key] = mark.clone();
                seen[key]["away"] = json!(away);
            }
        }
    }
    let mut attention = vec![];
    let mut findings = vec![];
    let mut unknown = BTreeSet::new();
    for (manager, id, finding) in collect(&dir, &config, now, &mut plans, &mut unknown)? {
        if manager.is_empty() {
            attention.push(finding.clone());
        } else if event {
            let kind = &finding["kind"];
            let detail = if kind == "flake" || kind == "resolved" {
                &finding["work"]
            } else {
                kind
            };
            let key = sha256(
                json!([manager, finding["project"], kind, detail])
                    .to_string()
                    .as_bytes(),
            );
            let prior = &seen[&key];
            let count = finding["count"].as_u64().unwrap();
            let high = prior["high"].as_u64().unwrap_or(0);
            let start = prior["start"].as_u64().unwrap_or(now);
            let h = sha256(format!("{key}-{start}-{count}").as_bytes());
            let request = format!(
                "{}-{}-4{}-8{}-{}",
                &h[..8],
                &h[8..12],
                &h[12..15],
                &h[15..18],
                &h[18..30]
            );
            let sent = count > high && tell(&id, &manager, &finding, &request);
            seen[key] = json!({"high":if sent{count}else{high},"start":start});
        }
        findings.push(finding);
    }
    if event {
        watch::save(
            &path,
            &json!({"at":now,"began":began,"plans":plans,"seen":seen,"attention":attention}),
        )?;
    }
    Ok(json!({"findings":findings,"attention":attention,"unknown":unknown}))
}
