//! A worker of a planet with Jira gets the tool, or it hears at its start what is missing.
use super::*;

const ON: &str = "[features]\nonepassword = true\nservice_actions = true\nhome_assistant = true\n";
const FRESH: [&str; 4] = ["--tool", "codex", "--model", "fixture-model"];
const WRITER: &str = ".codex/service-actions/jira-write/config.json";

fn world(name: &str, features: &str) -> World {
    let t = World::new(name);
    put(
        t.home
            .join(".config/slop/overlay/plots/slopmeister/plot.toml"),
        PLOT.replace(
            "[target]\n",
            "[target]\nservice_actions = [\"jira-read\", \"jira-write\"]\n",
        ),
    );
    put(t.home.join(".config/slop/config.toml"), features);
    t
}

fn profile(t: &World, mode: u32) {
    let file = t
        .home
        .join(".config/slopmeister/access/slopmeister/jira-read.json");
    private_dir(file.parent().unwrap());
    let profile = json!({"action":"jira-read","plot":"slopmeister","account_id":"a".repeat(26),
        "vault_id":"b".repeat(26),"vault_name":"Example","origin":"https://example.invalid",
        "expected_user":"reader","pat_ref":"op://Example/Jira/pat","token_file":"/unused"});
    put(&file, profile.to_string());
    fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
}

/// Installs the real program, because the writer compares its own with the release of the worker.
fn real_release(t: &World) {
    fs::remove_file(t.home.join(".local/share/slop/current")).unwrap();
    let program = t.root.join("program");
    // Debug symbols can exceed the 128 MiB limit of a release.
    if fs::copy(SLOP, &program).unwrap() > 128 * 1024 * 1024 {
        let mut strip = Command::new("strip");
        assert!(strip.arg("-S").arg(&program).status().unwrap().success());
    }
    release(&t.home, &fs::read(program).unwrap(), true);
}

/// What the worker reads first.
fn first_message(t: &World) -> String {
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    text(t.state.join(format!("{name}.md")))
}

/// The only warning of the reply, which the worker got in its first message too.
fn told(t: &World, reply: &Value) -> String {
    assert_eq!(reply["result"]["confirmed"], true, "{reply}");
    let warnings = reply["result"]["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{reply}");
    let line = warnings[0].as_str().unwrap().to_owned();
    let message = first_message(t);
    assert!(message.contains(&line), "{message}");
    assert!(message.contains("Mail your manager"), "{message}");
    assert!(
        message.contains("without one tell the operator"),
        "{message}"
    );
    assert!(message.contains("Do not use the browser"), "{message}");
    line
}

#[test]
fn a_worker_without_a_profile_or_the_features_starts_and_is_told() {
    let off = "[features]\nonepassword = true\nservice_actions = false\n";
    for (name, features, with_profile, cause) in [
        ("slopmeister-no-profile", ON, false, "/jira-read.json"),
        ("slopmeister-no-feature", off, true, "service_actions"),
    ] {
        let t = world(name, features);
        if with_profile {
            profile(&t, 0o600);
        }
        let look = t.launch(&[&FRESH[..], &["--preflight"]].concat());
        let look = look["result"]["warnings"][0].as_str().unwrap().to_owned();
        let line = told(&t, &t.launch(&FRESH));
        assert_eq!(line, look);
        for part in ["jira-read", "jira-write", cause, "The operator can"] {
            assert!(line.contains(part), "{line}");
        }
        // No settings and no writer, so the worker has no way to a read or a write.
        assert!(!t.ws.join(".codex/service-actions").exists());
        assert!(!t.ws.join(".claude/service-actions").exists());
        assert!(!text(t.ws.join(".codex/config.toml")).contains("jira_write"));
        let saved = read(t.config(&t.ws).join("state.json"));
        assert_eq!(saved["service_actions"], json!(["jira-read", "jira-write"]));
        t.ok(
            &t.home,
            &["workspace", "check", "--verify-only", path(&t.ws)],
        );
    }
}

#[test]
fn an_unsafe_profile_still_stops_the_launch_and_is_named() {
    let t = world("slopmeister-open-profile", ON);
    profile(&t, 0o644);
    for more in [&["--preflight"][..], &[]] {
        let reply = t.launch(&[&FRESH[..], more].concat());
        let error = reply["error"].as_str().unwrap();
        for part in ["unsafe service profile", "slopmeister/jira-read.json"] {
            assert!(error.contains(part), "{reply}");
        }
        assert!(!t.ws.exists());
    }
}

#[test]
fn a_launch_starts_the_writer_once_and_names_why_it_fails() {
    let t = world(
        "slopmeister-writer",
        &ON.replace("home_assistant = true", "home_assistant = false"),
    );
    profile(&t, 0o600);
    real_release(&t);
    let look = t.launch(&[&FRESH[..], &["--preflight"]].concat());
    assert_eq!(look["result"]["preflight"], true, "{look}");
    assert!(look["result"].get("warnings").is_none(), "{look}");
    let line = told(&t, &t.launch(&FRESH));
    assert!(
        line.contains("jira-write") && line.contains("home_assistant is disabled"),
        "{line}"
    );

    // A restart after the repair starts it and says nothing.
    put(t.home.join(".config/slop/config.toml"), ON);
    let again = [&FRESH[..], &["--redispatch"]].concat();
    let reply = t.launch(&again);
    assert_eq!(reply["result"]["confirmed"], true, "{reply}");
    assert!(reply["result"].get("warnings").is_none(), "{reply}");
    assert!(!first_message(&t).contains("does not start"));
    // Codex gets the whole server on its command line, because the writer refuses any other start.
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let command = text(t.state.join(format!("{name}.command")));
    let pin = command.split("mcp_servers.jira_write={").nth(1).unwrap();
    for part in [
        "args=[\"action\", \"jira-write\", \"--native\"]",
        "SLOPMEISTER_SESSION_WORKSPACE",
        "tool_timeout_sec=",
    ] {
        assert!(pin.split('}').next().unwrap().contains(part), "{pin}");
    }
    for file in ["AGENTS.md", "CLAUDE.md"] {
        let text = text(t.ws.join(file));
        for part in [
            "`ikarus action jira-read`",
            "`--transitions KEY`",
            "`jira_write`",
            "never send it a second time",
        ] {
            assert!(text.contains(part), "{file} {part}");
        }
        assert!(!text.contains("confluence"), "{file}");
    }

    // The settings of the worker changed, so the writer refuses them and the launch says so.
    let config = read(t.ws.join(WRITER));
    let mut other = config.clone();
    other["native"]["cli"] = json!("/missing/codex");
    deliver(&t, WRITER, &other.to_string(), 0o400);
    let line = told(&t, &t.launch(&again));
    assert!(
        line.contains("agent tool of this worker is missing"),
        "{line}"
    );
    // A restart keeps the profile of the worker, so the advice names the way that works.
    assert!(line.contains("new worker when its profile"), "{line}");
    deliver(&t, WRITER, &config.to_string(), 0o400);

    // Codex passes the workspace on only when the settings name it.
    const SETTINGS: &str = ".codex/config.toml";
    let settings = text(t.ws.join(SETTINGS));
    let without = settings.replace("\"SLOPMEISTER_SESSION_WORKSPACE\",", "");
    assert_ne!(settings, without);
    let without = format!("{without}\n[mcp_servers.other]\ncommand=\"/bin/true\"\n");
    deliver(&t, SETTINGS, &without, 0o644);
    let line = told(&t, &t.launch(&again));
    assert!(line.contains("no record"), "{line}");
    // Only a write tool needs the command line, any other server stays in the settings.
    let command = text(t.state.join(format!("{name}.command")));
    assert!(command.contains("mcp_servers.jira_write={"), "{command}");
    assert!(!command.contains("mcp_servers.other"), "{command}");
}

/// Puts other bytes in a delivered file, as another release would have delivered them.
fn deliver(t: &World, name: &str, text: &str, mode: u32) {
    let file = t.ws.join(name);
    fs::remove_file(&file).unwrap();
    put(&file, text);
    fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    let state = t.config(&t.ws).join("state.json");
    let mut saved = read(&state);
    assert_eq!(saved["files"][name][1], json!(mode));
    saved["files"][name][0] = json!(slop_core::api::hex::sha256(text.as_bytes()));
    slop_core::api::state::save(&state, &saved).unwrap();
}

#[test]
fn claude_hears_of_a_failing_writer_and_of_a_profile_that_came_later() {
    let mut t = world(
        "slopmeister-claude-writer",
        &ON.replace("home_assistant = true", "home_assistant = false"),
    );
    t.env.insert("TEST_TOOL", "claude".into());
    private_dir(&t.root.join("claude/projects"));
    real_release(&t);
    let fresh = ["--tool", "claude", "--model", "fixture-model"];
    let again = [&fresh[..], &["--redispatch"]].concat();
    let line = told(&t, &t.launch(&fresh));
    assert!(line.contains("no profile"), "{line}");

    // A restart with an unsafe profile brings the worker back too.
    profile(&t, 0o644);
    let look = t.launch(&[&again[..], &["--preflight"]].concat());
    let line = told(&t, &t.launch(&again));
    assert_eq!(look["result"]["warnings"][0], line.as_str(), "{look}");
    for part in ["unsafe service profile", "slopmeister/jira-read.json"] {
        assert!(line.contains(part), "{line}");
    }

    // The worker keeps the settings it was created with, so only a new worker gets the tool.
    profile(&t, 0o600);
    let line = told(&t, &t.launch(&again));
    assert!(line.contains("start a new worker"), "{line}");
    assert!(!t.ws.join(".claude/service-actions").exists());

    t.ws = t.ws.with_file_name("slopmeister-claude-next");
    t.env.insert("TEST_WS", path(&t.ws).to_owned());
    t.env.insert("TEST_SESSION", "3".into());
    let _ = fs::remove_file(t.state.join("live"));
    let line = told(&t, &t.launch(&fresh));
    assert!(line.contains("home_assistant is disabled"), "{line}");
    put(t.home.join(".config/slop/config.toml"), ON);
    let reply = t.launch(&again);
    assert_eq!(reply["result"]["confirmed"], true, "{reply}");
    assert!(reply["result"].get("warnings").is_none(), "{reply}");
}
