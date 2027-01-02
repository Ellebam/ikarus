//! What a worker with Jira, Confluence or App Store Connect actions gets, and what it is told when one is missing.

use serde_json::{Value, json};
use slop_core::api::{config::Config, paths::Paths, process, validate};
use std::{path::Path, process::Command, time::Duration};

/// The variables that Codex passes to a tool server on its own. The other tools pass more, so a
/// writer that starts with these starts everywhere.
const PASSED: [&str; 11] = [
    "HOME",
    "LOGNAME",
    "PATH",
    "SHELL",
    "USER",
    "__CF_USER_TEXT_ENCODING",
    "LANG",
    "LC_ALL",
    "TERM",
    "TMPDIR",
    "TZ",
];
const SESSION: &str = "SLOPMEISTER_SESSION_WORKSPACE";
/// The answer of a release that has no check yet.
const UNKNOWN_CHECK: &str = "NATIVE_APPROVAL_REQUIRED";
const START: Duration = Duration::from_secs(30);
/// What a worker does without the action.
pub(crate) const WITHOUT: &str = "Mail your manager, or without one tell the operator, and go on with the rest. Do not use the browser instead.";

fn on(home: &Path) -> bool {
    let config = Paths::new(home).and_then(|paths| Config::load(&paths, []));
    config.is_ok_and(|c| {
        ["features.service_actions", "features.onepassword"]
            .iter()
            .all(|key| c.get(key).and_then(toml::Value::as_bool) == Some(true))
    })
}

/// The state whose actions can work on this computer. The saved state keeps the declared list.
pub(super) fn usable(s: &Value, home: &Path) -> Value {
    let mut s = s.clone();
    if !on(home) {
        s["service_actions"] = json!([]);
    }
    s
}

pub(super) fn config(tool: &str, action: &str) -> String {
    match tool {
        "agy" => format!(".agents/service-actions/agy/{action}/config.json"),
        _ => format!(".{tool}/service-actions/{action}/config.json"),
    }
}

fn declared(s: &Value) -> Vec<&str> {
    // Only a worker can use the actions. A dispatcher and a proof session never could.
    let actions = s["service_actions"]
        .as_array()
        .filter(|_| s["run"] == "worker");
    actions
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// One sentence for each cause that keeps a declared action from this worker.
pub(crate) fn missing(s: &Value, home: &Path) -> Result<Vec<String>, String> {
    let actions = declared(s);
    if actions.is_empty() {
        return Ok(vec![]);
    }
    if !on(home) {
        return Ok(vec![format!(
            "This worker has no {}, because the features service_actions and onepassword are not both on in the Ikarus settings of this computer. The operator can switch them on, then a new worker gets it.",
            actions.join(", ")
        )]);
    }
    let plot = s["plot"].as_str().ok_or("missing planet")?;
    let tool = s["tool"].as_str().ok_or("missing tool")?;
    let mut lines = vec![];
    for source in ["jira-read", "confluence-read", "asc-read"] {
        let absent = actions
            .iter()
            .filter(|a| a.replace("-write", "-read") == source)
            // A preflight has no files yet.
            .filter(|a| s["files"].is_null() || s["files"][config(tool, a)].is_null())
            .copied()
            .collect::<Vec<_>>()
            .join(" and ");
        if absent.is_empty() {
            continue;
        }
        let file = format!("~/.config/slopmeister/access/{plot}/{source}.json");
        match validate::service_profile(home, plot, source) {
            Ok(None) => lines.push(format!("This worker has no {absent}, because this computer has no profile {file}. The operator can add it as docs/service-actions.md describes, then a new worker gets it.")),
            Ok(Some(_)) if s["files"].is_null() => {}
            Ok(Some(_)) => lines.push(format!("This worker has no {absent}, because its profile was not there when the worker was created. The operator or your manager can start a new worker, which gets it.")),
            // A new worker was refused before. A restart has stopped the worker already, so it
            // comes back and hears the cause.
            Err(e) => lines.push(format!("This worker has no {absent}, because of its profile ({e} {file}). The operator can repair it, then a new worker gets it.")),
        }
    }
    Ok(lines)
}

/// The part of the agreement that says which job goes to which command.
pub(super) fn agreement(s: &Value) -> Option<String> {
    let actions = declared(s);
    let jobs: Vec<_> = [
        ("jira-read", "Read and search tickets, boards and sprints with `ikarus action jira-read`. Its form `--transitions KEY` lists the next states of a ticket with the fields they require."),
        ("confluence-read", "Read and search pages with `ikarus action confluence-read`."),
        ("jira-write", "Create, change, comment, link and move tickets with the tool of `jira_write`."),
        ("confluence-write", "Create, change and comment pages with the tool of `confluence_write`."),
    ]
    .iter()
    .filter(|(action, _)| actions.contains(action))
    .map(|(_, job)| *job)
    .collect();
    if jobs.is_empty() {
        return None;
    }
    let writes = if jobs.iter().any(|job| job.contains("_write`")) {
        " A write waits up to 30 minutes for the operator's tap. A notice that it goes on in the background means neither finished nor failed. Its result comes by itself, so never send it a second time."
    } else {
        ""
    };
    Some(format!(
        "Jira and Confluence work through Ikarus in this session. {} The option `--help` after a command lists every form.{writes} Use the browser only for a job that no form offers, such as files, history or inline comments. When a command or tool of this list is missing or does not start, do not use the browser instead. Mail your manager, or without one tell the operator, and go on with the rest.",
        jobs.join(" ")
    ))
}

pub(crate) fn is_write_tool(name: &str) -> bool {
    matches!(name, "jira_write" | "confluence_write")
}

/// The write tools as the agent tool of this worker finds them, by name.
fn writers(ws: &Path, tool: &str) -> Result<Value, String> {
    let read = |file: &str| match std::fs::read_to_string(ws.join(file)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        text => text.map_err(|_| format!("cannot read {file}")),
    };
    if tool == "codex" {
        let table: toml::Table = read(".codex/config.toml")?
            .parse()
            .map_err(|_| "invalid Codex settings")?;
        return Ok(json!(table.get("mcp_servers")));
    }
    let text = read(match tool {
        "agy" => super::actions::AGY_SERVERS,
        _ => super::actions::CLAUDE_SERVERS,
    })?;
    if text.is_empty() {
        return Ok(Value::Null);
    }
    let config: Value = serde_json::from_str(&text).map_err(|_| "invalid service configuration")?;
    Ok(config["mcpServers"].clone())
}

/// Starts each write tool once, as the agent tool will, and lets it list its forms. This check can
/// run no write, reads no secret and asks nobody. One sentence for each one that does not start.
pub(crate) fn failing(ws: &Path, s: &Value) -> Result<Vec<String>, String> {
    let tool = s["tool"].as_str().ok_or("missing tool")?;
    let mut lines = vec![];
    let servers = writers(ws, tool)?;
    for action in declared(s).iter().filter(|a| a.ends_with("-write")) {
        let server = &servers[action.replace('-', "_")];
        let Some(program) = server["command"].as_str() else {
            continue;
        };
        let args = server["args"].as_array().into_iter().flatten();
        let mut cmd = Command::new(program);
        cmd.args(args.filter_map(Value::as_str)).arg("--check");
        cmd.current_dir(ws).env_clear();
        for name in PASSED {
            if let Some(value) = std::env::var_os(name) {
                cmd.env(name, value);
            }
        }
        // Codex passes a variable of the session only when the settings name it.
        let named = server["env_vars"].as_array();
        if tool != "codex" || named.is_some_and(|names| names.iter().any(|n| n == SESSION)) {
            cmd.env(SESSION, ws);
        }
        let reason = match process::run(&mut cmd, START, 64 * 1024) {
            Err(_) => "it cannot run".into(),
            Ok(out) if out.code == 124 => {
                lines.push(format!("The tool {action} of this worker did not answer in time and may still work. When it does not, a restart of the worker brings it back."));
                continue;
            }
            Ok(out) => {
                let reply: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
                if out.code == 0 && reply["tools"][0]["name"] == "run" {
                    continue;
                }
                let said = String::from_utf8_lossy(&out.stderr);
                let said = said.trim().lines().last().unwrap_or_default();
                if said == UNKNOWN_CHECK {
                    continue;
                }
                match crate::repository::sanitize(said) {
                    text if text.is_empty() => format!("it ended with code {}", out.code),
                    text => text.chars().take(200).collect(),
                }
            }
        };
        lines.push(format!("The tool {action} of this worker does not start ({reason}). The operator can repair the cause, then a restart of the worker brings it back, or a new worker when its profile was wrong."));
    }
    Ok(lines)
}

#[test]
fn writers_reads_the_settings_of_each_tool_and_names_an_unreadable_file() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    for (tool, file) in [
        ("agy", super::actions::AGY_SERVERS),
        ("claude", super::actions::CLAUDE_SERVERS),
    ] {
        assert_eq!(writers(ws, tool), Ok(Value::Null));
        let file = ws.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = json!({"mcpServers":{"jira_write":{"command":tool}}}).to_string();
        std::fs::write(file, text).unwrap();
        assert_eq!(writers(ws, tool).unwrap()["jira_write"]["command"], tool);
    }
    assert_eq!(writers(ws, "codex"), Ok(Value::Null));
    // A folder in the place of the file is there, but nobody can read it as text.
    std::fs::create_dir_all(ws.join(".codex/config.toml")).unwrap();
    let error = writers(ws, "codex").unwrap_err();
    assert_eq!(error, "cannot read .codex/config.toml");
}

#[test]
fn failing_wants_the_list_and_a_good_end() {
    let temp = tempfile::tempdir().unwrap();
    let ws = temp.path();
    let file = ws.join(super::actions::CLAUDE_SERVERS);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let state = json!({"run":"worker","tool":"claude","service_actions":["jira-write"]});
    let list = r#"echo '{"tools":[{"name":"run"}]}'"#;
    for (script, said) in [
        (list.to_owned(), None),
        (format!("{list}; exit 3"), Some("it ended with code 3")),
        ("exit 0".into(), Some("it ended with code 0")),
        // The code of a call whose time is over.
        (
            "exit 124".into(),
            Some("did not answer in time and may still work"),
        ),
        ("echo first >&2; echo why >&2; exit 1".into(), Some("(why)")),
    ] {
        let server = json!({"command":"/bin/sh","args":["-c",script]});
        let text = json!({"mcpServers":{"jira_write":server}}).to_string();
        std::fs::write(&file, text).unwrap();
        let lines = failing(ws, &state).unwrap();
        assert_eq!(lines.len(), usize::from(said.is_some()), "{lines:?}");
        assert!(said.is_none_or(|said| lines[0].contains(said)), "{lines:?}");
    }
}
