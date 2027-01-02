#[path = "install/binary.rs"]
mod binary;

use std::{fs, process::Command};

#[test]
fn literal_run_requires_opt_in_and_keeps_child_status() {
    let home = std::env::temp_dir().join(format!("slop-literal-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let mut op = Command::new(env!("CARGO_BIN_EXE_slop"));
    op.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &home)
        .env("SLOPMEISTER_SECRET_BROKER", "1")
        .env("OP_SERVICE_ACCOUNT_TOKEN", "unused")
        .args([
            "op",
            "run",
            "--",
            "/bin/sh",
            "-c",
            r#"test -z "${OP_SERVICE_ACCOUNT_TOKEN+x}" && printf ok; exit 23"#,
        ]);
    let off = op.output().unwrap();
    let config = home.join(".config/slop");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("config.toml"), "[features]\nonepassword=true\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
        config.join("config.toml"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    let on = op.output().unwrap();
    fs::remove_dir_all(home).unwrap();
    assert_eq!(on.status.code(), Some(23));
    assert_eq!(on.stdout, b"ok");
    assert!(on.stderr.is_empty());
    assert_eq!(off.status.code(), Some(78));
    assert!(off.stdout.is_empty());
    assert!(String::from_utf8_lossy(&off.stderr).contains("onepassword"));
}

#[test]
fn tier_two_requires_a_reason_and_a_command() {
    let output = Command::new(env!("CARGO_BIN_EXE_slop"))
        .env_clear()
        .args(["op", "tier-two", "--", "/usr/bin/true"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unmarked"));
}

#[test]
fn installed_alias_checks_provider_and_approval() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = Command::new("node")
        .current_dir(root)
        .arg("fixtures/secrets/op.mjs")
        .arg(env!("CARGO_BIN_EXE_slop"))
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn shell_cannot_write_or_select_a_service_without_a_launch() {
    for (action, reason) in [
        ("jira-read", "service_actions"),
        ("jira-write", "NATIVE_APPROVAL_REQUIRED"),
        ("op", "ARGUMENTS_NOT_SUPPORTED"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_slop"))
            .env_clear()
            .args(["action", action, "--issue", "DEMO-1"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains(reason));
    }
}

#[test]
fn jira_read_help_prints_supported_options() {
    for args in [
        &["action", "jira-read", "--help"][..],
        &["action", "jira-read", "-h"][..],
        &["action", "jira-read", "--plot", "demo", "--help"][..],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_slop"))
            .env_clear()
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {out:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        for opt in [
            "--backlog",
            "--issue",
            "--related",
            "--issues",
            "--transitions",
            "--find",
            "--text",
            "--summary",
            "--project",
            "--component",
            "--label",
            "--status-category",
            "--assignee",
            "--sprint",
            "--epic",
            "--parent",
            "--board",
            "--filter",
            "--keys",
            "--linked-to",
            "--order",
            "--projects",
            "--boards",
            "--sprints",
            "--permissions",
            "--start",
            "--limit",
        ] {
            assert!(text.contains(opt), "{args:?} missing {opt}:\n{text}");
        }
    }
}

#[test]
fn installed_bot_brokers_without_a_worker_mark() {
    use slop_testkit::api::Sandbox;
    use std::{
        os::unix::fs::{PermissionsExt, symlink},
        path::Path,
    };
    let sandbox = Sandbox::new(Path::new("/usr/bin/false")).unwrap();
    let home = sandbox.home();
    let bot = home.join(".orca/bots/sample");
    let config = home.join(".config/slop");
    let tier = home.join(".config/slopmeister/op");
    for dir in [
        &bot,
        &config.join("overlay"),
        &tier,
        &home.join("dist/claude/skills"),
        &home.join("alias"),
    ] {
        fs::create_dir_all(dir).unwrap();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let put = |path: std::path::PathBuf, text: &str, mode: u32| {
        if mode & 0o111 != 0 {
            return slop_testkit::api::write_program(&path, text, mode);
        }
        fs::write(&path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    put(config.join("host"), "test", 0o600);
    put(
        config.join("config.toml"),
        "[features]\nonepassword=true\n",
        0o600,
    );
    put(config.join("overlay/job.md"), "Sample", 0o600);
    let manifest = config.join("overlay/bots.toml");
    put(home.join("dist/claude/CLAUDE.md"), "Global", 0o600);
    let roster = r#"version=1
global="job.md"
shared="job.md"
[[bots]]
name="Sample"
host="test"
role="manager"
plots=[]
skills=[]
tool="agy"
model="default"
job="job.md"
"#;
    let slop = binary::slop(&sandbox);
    symlink(&slop, home.join("alias/op")).unwrap();
    put(
        tier.join("tiers.json"),
        r#"{"tier-one":[{"name":"Sample"}],"tier-two":[{"name":"Other"}]}"#,
        0o600,
    );
    put(tier.join("tier-one.token"), "synthetic-only", 0o600);
    put(bot.join("one.env"), "LOOKUP=op://Sample/Demo/value", 0o600);
    put(bot.join("two.env"), "LOOKUP=op://Other/Demo/value", 0o600);
    put(
        home.join("op"),
        r#"#!/bin/sh
set -eu
touch "$PWD/contact"
test "${OP_SERVICE_ACCOUNT_TOKEN:-}" = synthetic-only || exit 92
test "$OP_BIOMETRIC_UNLOCK_ENABLED" = false
test -z "${OP_RUN_NO_MASKING+x}"
test "$LOOKUP" = op://Sample/Demo/value
test "$1" = run && test "$2" = -- || exit 93
shift 2
export LOOKUP=synthetic-result
result=$("$@")
test "$result" = synthetic-result
echo '[masked]'
"#,
        0o700,
    );
    put(
        home.join("lookup"),
        r#"#!/bin/sh
set -eu
test -z "${OP_SERVICE_ACCOUNT_TOKEN+x}"
printf '%s' "$LOOKUP"
"#,
        0o700,
    );
    let run = |args: &[&str]| {
        sandbox
            .command(home.join("alias/op"))
            .current_dir(&bot)
            .env("ORCA_AGENT_SESSION_ID", "chat")
            .env(
                "PATH",
                std::env::join_paths([home, Path::new("/usr/bin"), Path::new("/bin")]).unwrap(),
            )
            .env("OP_RUN_NO_MASKING", "1")
            .args(args)
            .output()
            .unwrap()
    };
    let lookup = ["run", "--env-file=one.env", "--", "lookup"];
    let registration = |agent: &str, model: &str| {
        put(
            bot.join("bot.json"),
            &format!(r#"{{"id":"sample-id","name":"Sample","agent":"{agent}","model":"{model}"}}"#),
            0o600,
        );
    };
    registration("antigravity", "default");
    put(manifest.clone(), roster, 0o600);
    let out = sandbox.command(&slop).arg("install").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let profile = bot.join(".slop/bot.json");
    let installed = fs::read(&profile).unwrap();
    let ledger = home.join(".local/state/slop/install.json");
    let receipt = fs::read(&ledger).unwrap();
    for agent in ["antigravity", "claude", "codex", "opencode", "agy"] {
        registration(agent, "default");
        let result = run(&lookup);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(result.stdout, b"[masked]\n");
        fs::remove_file(bot.join("contact")).unwrap();
    }
    registration("agy", "another-model");
    assert_eq!(run(&lookup).stdout, b"[masked]\n");
    fs::remove_file(bot.join("contact")).unwrap();
    assert_eq!(fs::read(&ledger).unwrap(), receipt);
    assert_eq!(fs::read(&profile).unwrap(), installed);
    put(bot.join("SOUL.md"), "Updated locally", 0o600);
    put(config.join("overlay/job.md"), "Updated job", 0o600);
    let out = sandbox.command(&slop).arg("install").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fs::read(&profile).unwrap(), installed);
    assert_eq!(fs::read_to_string(&manifest).unwrap(), roster);
    assert_eq!(
        fs::read_to_string(bot.join("SOUL.md")).unwrap(),
        "Updated locally"
    );
    assert_eq!(run(&lookup).stdout, b"[masked]\n");
    fs::remove_file(bot.join("contact")).unwrap();
    let unmarked = sandbox
        .command(home.join("alias/op"))
        .current_dir(&bot)
        .args(lookup)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&unmarked.stderr).contains("bot"));
    for (dir, chat) in [(&bot, "wrong/chat"), (&bot.join(".slop"), "chat")] {
        let out = sandbox
            .command(home.join("alias/op"))
            .current_dir(dir)
            .env("ORCA_AGENT_SESSION_ID", chat)
            .args(lookup)
            .output()
            .unwrap();
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("unverified")
        );
    }
    for (args, reason) in [
        (
            &["tier-two", "--reason", "test", "--", "lookup"][..],
            "denied",
        ),
        (&["read", "op://Sample/Demo/value"][..], "denied"),
        (&["run", "--no-masking", "--", "lookup"], "masking"),
        (
            &["run", "--", "op", "read", "op://Sample/Demo/value"],
            "denied",
        ),
        (
            &["run", "--env-file=two.env", "--", "lookup"],
            "Home Assistant",
        ),
    ] {
        let out = run(args);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(reason),
            "{out:?}"
        );
        assert!(!bot.join("contact").exists());
    }
    let denied = || {
        let out = run(&lookup);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("unverified")
        );
        assert!(!bot.join("contact").exists());
    };
    for (id, name) in [("wrong", "Sample"), ("sample-id", "Other")] {
        put(
            bot.join("bot.json"),
            &format!(r#"{{"id":"{id}","name":"{name}","agent":"claude"}}"#),
            0o600,
        );
        denied();
    }
    registration("unknown", "default");
    denied();
    registration("claude", "default");
    put(config.join("host"), "other", 0o600);
    denied();
    put(config.join("host"), "test", 0o600);
    fs::write(&profile, [installed.as_slice(), b" "].concat()).unwrap();
    denied();
    fs::write(&profile, installed).unwrap();
    fs::write(&manifest, roster.replace("default", "new")).unwrap();
    denied();
    fs::write(manifest, roster.replace("test", "other")).unwrap();
    let out = sandbox.command(&slop).arg("install").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&run(&lookup).stderr).contains("unverified"));
    assert!(!bot.join("contact").exists());
}

#[test]
fn native_write_server_waits_for_confirmation_and_refuses_wrong_records() {
    use slop_core::api::{hex, release::Digest};
    use slop_testkit::api::Sandbox;
    use std::{os::unix::fs::PermissionsExt, path::Path};

    let sandbox = Sandbox::new(Path::new("/usr/bin/false")).unwrap();
    let home = sandbox.home().canonicalize().unwrap();
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    let ws = home.join(".slopmeister/sessions/demo-write");
    for dir in [
        home.join(".config/slop"),
        home.join(".config/slopmeister/op"),
        home.join(".local/state/slop/launch"),
        ws.join(".slopmeister-config"),
        ws.join(".claude/service-actions/jira-write"),
        ws.join(".claude/service-actions/jira-read"),
    ] {
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let slop = binary::slop(&sandbox).canonicalize().unwrap();
    let python = if cfg!(target_os = "macos") {
        // /usr/bin/python3 is an xcrun stub on macOS, so resolve the Mach-O binary proc_pidpath reports.
        let out = Command::new("/usr/bin/python3")
            .args([
                "-c",
                "import ctypes, os; b = ctypes.create_string_buffer(4096); \
                 assert ctypes.CDLL('/usr/lib/libSystem.B.dylib').proc_pidpath(os.getpid(), b, 4096) > 0; \
                 print(b.value.decode())",
            ])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "resolve macOS python3 path: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        Path::new(String::from_utf8(out.stdout).unwrap().trim())
            .canonicalize()
            .unwrap()
    } else {
        Path::new("/usr/bin/python3").canonicalize().unwrap()
    };
    let put = |path: std::path::PathBuf, text: &str, mode: u32| {
        if mode & 0o111 != 0 {
            return slop_testkit::api::write_program(&path, text, mode);
        }
        fs::write(&path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    put(
        home.join(".config/slop/config.toml"),
        "[features]\nonepassword=true\nservice_actions=true\nhome_assistant=false\n",
        0o600,
    );
    let write_cfg = serde_json::json!({
        "action": "jira-write",
        "plot": "demo",
        "account_id": "a".repeat(26),
        "vault_id": "b".repeat(26),
        "vault_name": "Demo",
        "origin": "https://example.invalid",
        "expected_user": "writer",
        "pat_ref": "op://Demo/Jira/pat",
        "token_file": "/unused",
        "native": {
            "tool": "claude",
            "workspace": ws,
            "why": "Write Jira updates after approval",
            "cli": python,
        }
    })
    .to_string();
    let read_cfg = serde_json::json!({
        "action": "jira-read",
        "plot": "demo",
        "account_id": "a".repeat(26),
        "vault_id": "b".repeat(26),
        "vault_name": "Demo",
        "origin": "https://example.invalid",
        "expected_user": "reader",
        "pat_ref": "op://Demo/Jira/pat",
        "token_file": "/unused",
    })
    .to_string();
    let write_rel = ".claude/service-actions/jira-write/config.json";
    let read_rel = ".claude/service-actions/jira-read/config.json";
    put(ws.join(write_rel), &write_cfg, 0o400);
    put(ws.join(read_rel), &read_cfg, 0o400);
    let mcp_file = ws.join(".claude/service-actions/mcp.json");
    put(
        mcp_file.clone(),
        &serde_json::json!({
            "mcpServers": {
                "jira_write": {
                    "command": slop,
                    "args": ["action", "jira-write", "--native"]
                }
            }
        })
        .to_string(),
        0o444,
    );
    let settings_file = ws.join(".claude/access-settings.json");
    put(
        settings_file.clone(),
        r#"{"permissions":{"deny":[]}}"#,
        0o600,
    );
    let release = Digest::of(&slop).unwrap();
    let state = serde_json::json!({
        "version": 3,
        "worktree": ws,
        "task": "demo-write",
        "plot": "demo",
        "tool": "claude",
        "run": "worker",
        "release": release.as_str(),
        "service_actions": ["jira-read", "jira-write"],
        "files": {
            write_rel: [hex::sha256(write_cfg.as_bytes()), 0o400],
            read_rel: [hex::sha256(read_cfg.as_bytes()), 0o400],
        }
    });
    put(
        ws.join(".slopmeister-config/state.json"),
        &state.to_string(),
        0o600,
    );
    let record_path = home.join(".local/state/slop/launch").join(format!(
        "{}.json",
        hex::sha256(ws.as_os_str().as_encoded_bytes())
    ));
    let confirmed_json = serde_json::json!({
        "version": 1,
        "state": "confirmed",
        "workspace": ws,
        "task": "demo-write",
        "tool": "claude",
        "session_id": "00000000-0000-4000-8000-000000000001"
    })
    .to_string();

    // Driver runs as a pinned Claude-shaped parent with an AF_UNIX socketpair on child stdin.
    let driver = r#"
import json, os, socket, subprocess, sys, threading, time
mode = os.environ["TEST_MODE"]
slop = os.environ["TEST_SLOP"]
rec_path = os.environ["TEST_RECORD"]
confirmed = os.environ["TEST_CONFIRMED"]
parent_s, child_s = socket.socketpair(socket.AF_UNIX, socket.SOCK_STREAM)
p = subprocess.Popen(
    [slop, "action", "jira-write", "--native"],
    stdin=child_s.fileno(),
    stdout=subprocess.PIPE,
    stderr=subprocess.PIPE,
    close_fds=True,
    text=True,
)
child_s.close()
def send(msg):
    parent_s.sendall((json.dumps(msg) + "\n").encode())
    return json.loads(p.stdout.readline())

if mode in ("foreign", "bad_flags"):
    parent_s.close()
    out, err = p.communicate(timeout=60)
    print(json.dumps({"rc": p.returncode, "stderr": err.strip()}))
    sys.exit(0)

disc = send({"jsonrpc": "2.0", "id": "server-discover-probe-1", "method": "server/discover", "params": {}})
init = send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
listed = send({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
if mode == "delayed_confirm":
    def confirm_later():
        time.sleep(0.25)
        tmp_f = rec_path + ".tmp"
        with open(tmp_f, "w") as f:
            f.write(confirmed)
        os.chmod(tmp_f, 0o600)
        os.replace(tmp_f, rec_path)
    t = threading.Thread(target=confirm_later)
    t.start()
def write(msg):
    parent_s.sendall((json.dumps(msg) + "\n").encode())
if mode in ("second", "cancel"):
    # Ends this driver when an answer never comes.
    __import__("signal").alarm(30)
    args = ["--comment", "DEMO-1", "--body", "hi", "--if-updated", "2026-01-01T00:00:00.000+0000"]
    ask = lambda i: write({"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {
        "name": "run", "arguments": {"reason": "Verify one write", "args": args}}})
    ask(3)
    time.sleep(0.3)
    start = time.monotonic()
    if mode == "second":
        ask(4)
    else:
        write({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 3}})
    replies = [json.loads(p.stdout.readline())]
    if mode == "second":
        replies.append(json.loads(p.stdout.readline()))
    took = time.monotonic() - start
    parent_s.close()
    p.communicate(timeout=60)
    print(json.dumps({"replies": replies, "took": took, "rc": p.returncode}))
    sys.exit(0)
call = send({
    "jsonrpc": "2.0",
    "id": 3,
    "method": "tools/call",
    "params": {
        "name": "run",
        "arguments": {
            "reason": "Verify native wait",
            "args": ["--comment", "DEMO-1", "--body", "hi", "--if-updated", "2026-01-01T00:00:00.000+0000"]
        }
    }
})
if mode == "delayed_confirm":
    t.join()
parent_s.close()
_, err = p.communicate(timeout=60)
print(json.dumps({"disc": disc, "init": init, "listed": listed, "call": call, "rc": p.returncode, "stderr": err.strip()}))
"#;
    let run_driver = |mode: &str, extra_flags: &[&str]| -> serde_json::Value {
        let mut cmd = Command::new(&python);
        cmd.env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .env("SLOPMEISTER_SESSION_WORKSPACE", &ws)
            .env("TEST_MODE", mode)
            .env("TEST_SLOP", &slop)
            .env("TEST_RECORD", &record_path)
            .env("TEST_CONFIRMED", &confirmed_json)
            .args(["-c", driver])
            .args(extra_flags);
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "driver {mode} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let settings_s = settings_file.to_str().unwrap();
    let mcp_s = mcp_file.to_str().unwrap();
    let pinned_flags = [
        "--session-id",
        "00000000-0000-4000-8000-000000000001",
        "--settings",
        settings_s,
        "--mcp-config",
        mcp_s,
        "--dangerously-skip-permissions",
    ];

    // 1. Delayed confirmation: starts with no record, answers discover/initialize/tools/list,
    //    confirms 250ms later, and tools/call passes identity to reach home_assistant check.
    let res = run_driver("delayed_confirm", &pinned_flags);
    assert_eq!(res["rc"], 0, "{res}");
    assert_eq!(res["disc"]["error"]["code"], -32601, "{res}");
    assert!(res["disc"].get("result").is_none(), "{res}");
    assert_eq!(res["init"]["result"]["serverInfo"]["name"], "jira-write");
    assert_eq!(res["listed"]["result"]["tools"][0]["name"], "run");
    let call_text = res["call"]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        call_text.contains("home_assistant is disabled"),
        "expected identity pass before HA check, got {call_text}"
    );
    fs::remove_file(&record_path).unwrap();

    // 2. Wrong input: record for another workspace refuses immediately at startup.
    let other_ws = home.join(".slopmeister/sessions/other-write");
    fs::create_dir(&other_ws).unwrap();
    put(
        record_path.clone(),
        &serde_json::json!({
            "version": 1,
            "state": "confirmed",
            "workspace": other_ws,
            "task": "other-write",
            "tool": "claude",
            "session_id": "00000000-0000-4000-8000-000000000001"
        })
        .to_string(),
        0o600,
    );
    let foreign = run_driver("foreign", &pinned_flags);
    assert_eq!(foreign["rc"], 1, "{foreign}");
    assert!(
        foreign["stderr"]
            .as_str()
            .unwrap()
            .contains("record for another workspace"),
        "{foreign}"
    );

    // 3. Wrong inputs: foreign client tool, wrong Claude session ID, and unknown state refuse at startup.
    for bad_record in [
        serde_json::json!({
            "version": 1,
            "state": "confirmed",
            "workspace": ws,
            "task": "demo-write",
            "tool": "codex",
            "session_id": "00000000-0000-4000-8000-000000000001"
        }),
        serde_json::json!({
            "version": 1,
            "state": "confirmed",
            "workspace": ws,
            "task": "demo-write",
            "tool": "claude",
            "session_id": "00000000-0000-4000-8000-000000000099"
        }),
        serde_json::json!({
            "version": 1,
            "state": "revoked",
            "workspace": ws,
            "task": "demo-write",
            "tool": "claude",
            "session_id": "00000000-0000-4000-8000-000000000001"
        }),
    ] {
        put(record_path.clone(), &bad_record.to_string(), 0o600);
        let rejected = run_driver("foreign", &pinned_flags);
        assert_eq!(rejected["rc"], 1, "{rejected}");
        assert!(
            rejected["stderr"]
                .as_str()
                .unwrap()
                .contains("record invalid or for another session"),
            "{rejected}"
        );
    }

    // 4. Wrong input: mismatched parent flags (missing Claude pins or missing --session-id) refused at startup.
    fs::remove_file(&record_path).unwrap();
    for bad_flags in [
        &[][..],
        &[
            "--settings",
            settings_s,
            "--mcp-config",
            mcp_s,
            "--dangerously-skip-permissions",
        ][..],
    ] {
        let bad = run_driver("bad_flags", bad_flags);
        assert_eq!(bad["rc"], 1, "{bad}");
        assert!(
            bad["stderr"]
                .as_str()
                .unwrap()
                .contains("NATIVE_APPROVAL_REQUIRED"),
            "{bad}"
        );
    }

    // 4. Wrong input: pending record that never becomes confirmed fails tools/call cleanly.
    put(
        record_path.clone(),
        &serde_json::json!({
            "version": 1,
            "state": "pending",
            "workspace": ws,
            "task": "demo-write",
            "tool": "claude",
            "session_id": "00000000-0000-4000-8000-000000000001"
        })
        .to_string(),
        0o600,
    );
    let pending = run_driver("never_confirmed", &pinned_flags);
    assert_eq!(pending["rc"], 0, "{pending}");
    let pending_text = pending["call"]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        pending_text.contains("record not confirmed"),
        "expected unconfirmed refusal, got {pending_text}"
    );

    // A second request while the first one waits is refused, and the first one goes on to its own
    // end. The cancel of the client still stops the first one at once.
    let second = run_driver("second", &pinned_flags);
    let said = |n: usize| {
        let reply = &second["replies"][n];
        let text = reply["result"]["content"][0]["text"].as_str().unwrap();
        (reply["id"].clone(), text.to_owned())
    };
    assert_eq!(said(0).0, 4, "{second}");
    assert!(said(0).1.contains("was not sent"), "{second}");
    assert_eq!(said(1).0, 3, "{second}");
    assert!(said(1).1.contains("record not confirmed"), "{second}");
    let cancelled = run_driver("cancel", &pinned_flags);
    assert_eq!(cancelled["replies"][0]["id"], 3, "{cancelled}");
    let text = cancelled["replies"][0]["result"]["content"][0]["text"].as_str();
    assert!(text.unwrap().contains("cancelled"), "{cancelled}");
    assert!(cancelled["took"].as_f64().unwrap() < 3.0, "{cancelled}");

    // The check of the launcher lists the forms without an agent tool as parent. The same start
    // without the check still refuses such a parent.
    let start = |args: &[&str], named: bool| {
        let mut cmd = Command::new(&slop);
        cmd.env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin");
        if named {
            cmd.env("SLOPMEISTER_SESSION_WORKSPACE", &ws);
        }
        // A write request waits on the input. Only a started writer would read it.
        let (stdin, mut request) = std::io::pipe().unwrap();
        let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"run","arguments":{"args":["--comment","DEMO-1","--body","x","--if-updated","2026-01-01T00:00:00.000+0000"],"reason":"x"}}}"#;
        std::io::Write::write_all(&mut request, format!("{call}\n").as_bytes()).unwrap();
        drop(request);
        let out = cmd
            .args(["action", "jira-write"])
            .args(args)
            .stdin(stdin)
            .output()
            .unwrap();
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        (out.status.code(), text(out.stdout), text(out.stderr))
    };
    let check = ["--native", "--check"];
    let features = home.join(".config/slop/config.toml");
    let off = fs::read_to_string(&features).unwrap();
    let (code, _, err) = start(&check, true);
    assert_eq!((code, err.trim()), (Some(78), "home_assistant is disabled"));
    put(
        features.clone(),
        &off.replace("home_assistant=false", "home_assistant=true"),
        0o600,
    );
    let (code, out, err) = start(&check, true);
    assert_eq!(code, Some(0), "{err}");
    // Nothing but the list comes out, and nothing of the profile.
    assert!(err.is_empty(), "{err}");
    let listed: serde_json::Value = serde_json::from_str(&out).unwrap();
    let keys = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&listed), ["tools"]);
    assert_eq!(listed["tools"].as_array().unwrap().len(), 1);
    assert_eq!(
        keys(&listed["tools"][0]),
        ["description", "inputSchema", "name"]
    );
    for private in ["op://", "https://", "token_file", "expected_user"] {
        assert!(!out.contains(private), "{private}");
    }
    let about = listed["tools"][0]["description"].as_str().unwrap();
    for part in [
        "--transition KEYS",
        "moved to the background",
        "second request is refused",
    ] {
        assert!(about.contains(part), "{about}");
    }
    let (code, _, err) = start(&check, false);
    assert!(code == Some(1) && err.contains("no record"), "{err}");
    let (code, out, err) = start(&["--native"], true);
    assert!(code == Some(1) && out.is_empty(), "{err}");
    let (code, _, err) = start(&["--native", "--check", "--comment"], true);
    assert!(
        code == Some(1) && err.contains("NATIVE_APPROVAL_REQUIRED"),
        "{err}"
    );
    put(features, &off, 0o600);

    // 5. Wrong input: no record ever created fails tools/call with "no record".
    fs::remove_file(&record_path).unwrap();
    let absent = run_driver("never_confirmed", &pinned_flags);
    assert_eq!(absent["rc"], 0, "{absent}");
    let absent_text = absent["call"]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        absent_text.contains("no record"),
        "expected no-record refusal, got {absent_text}"
    );

    // 6. First read action in a directory session waits for delayed confirmation and passes identity.
    let rec_bg = record_path.clone();
    let conf_bg = confirmed_json.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let tmp_f = rec_bg.with_extension("tmp");
        fs::write(&tmp_f, &conf_bg).unwrap();
        fs::set_permissions(&tmp_f, fs::Permissions::from_mode(0o600)).unwrap();
        fs::rename(&tmp_f, &rec_bg).unwrap();
    });
    let read_out = Command::new(&slop)
        .env_clear()
        .env("HOME", &home)
        .env("PATH", "/usr/bin:/bin")
        .env("SLOPMEISTER_SESSION_WORKSPACE", &ws)
        .args(["action", "jira-read", "--issue", "DEMO-1"])
        .output()
        .unwrap();
    writer.join().unwrap();
    let read_err = String::from_utf8_lossy(&read_out.stderr);
    assert!(
        read_err.contains("ACTION_FAILED") || read_err.contains("unsafe or missing private file"),
        "read action should pass identity and config checks to reach provider execution, got: {read_err}"
    );

    // The program takes each form that the guide names. Only then does it look for 1Password.
    let guide = include_str!("../../../docs/service-actions.md");
    let (_, guide) = guide.split_once("## Read and discover Jira work").unwrap();
    let guide = guide.split("```").nth(1).unwrap();
    let forms = [
        "--backlog",
        "--backlog --start 25 --limit 100",
        "--issue TEST-7",
        "--issue TEST-7 --related",
        "--issue TEST-7 --related links,children,parent",
        "--issues TEST-7,TEST-8",
        "--transitions TEST-7",
        "--find --text T --summary T --project KEY --component NAME --label NAME --order updated",
        "--find --status-category in-progress --assignee me --sprint open --order rank --start 1",
        "--find --epic KEY-1 --parent KEY-1 --board 1 --filter 1 --keys KEY-1,KEY-2 --limit 5",
        "--find --linked-to KEY-1 --order priority",
        "--projects",
        "--boards --project KEY --name T",
        "--sprints 1 --state active",
    ];
    let read = |form: &str| {
        let out = Command::new(&slop)
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .env("SLOPMEISTER_SESSION_WORKSPACE", &ws)
            .args(["action", "jira-read"])
            .args(form.split(' '))
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    for option in guide.split(|c: char| !c.is_ascii_lowercase() && c != '-') {
        let named = |form: &str| form.split(' ').any(|word| word == option);
        assert!(
            !option.starts_with("--") || forms.iter().any(|f| named(f)),
            "{option}"
        );
    }
    for form in forms {
        let err = read(form);
        assert!(
            !err.is_empty() && !err.contains("ARGUMENTS_NOT_SUPPORTED"),
            "{form}: {err}"
        );
    }
    let err = read("--issue TEST-7 --related cousins");
    assert!(err.contains("ARGUMENTS_NOT_SUPPORTED"), "{err}");

    // 7. The check of an exact change prints the phone text from a shell, a write stays refused there.
    let changes = r#"[{"old":"on Monday","new":"on Tuesday"}]"#;
    let updated = "2026-01-01T00:00:00.000+0000";
    let args = [
        "--change",
        "DEMO-1",
        "--field",
        "description",
        "--title",
        "Demo",
        "--changes",
        changes,
        "--if-updated",
        updated,
    ];
    let (read_file, ask_file) = (home.join("read.json"), home.join("ask.json"));
    let ask = serde_json::json!({"reason": "Move the start", "args": args});
    put(ask_file.clone(), &ask.to_string(), 0o600);
    let check = |text: &str, args: &[&str]| {
        let fields =
            serde_json::json!({"summary": "Demo", "updated": updated, "description": text});
        let read = serde_json::json!({"data": {"key": "DEMO-1", "fields": fields}});
        put(read_file.clone(), &read.to_string(), 0o600);
        let out = Command::new(&slop)
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .env("SLOPMEISTER_SESSION_WORKSPACE", &ws)
            .args(["action", "jira-write"])
            .args(args)
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (out.status.code(), text(out.stdout), text(out.stderr))
    };
    let files = [
        "--check",
        read_file.to_str().unwrap(),
        ask_file.to_str().unwrap(),
    ];
    let (code, out, err) = check("We start on Monday.", &files);
    assert_eq!(code, Some(0), "{err}");
    let out: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(out["result"], "CHECK_PASS");
    let phone = out["phone"].as_str().unwrap();
    assert!(
        phone.contains("\nTitle: Demo\nOld: on Monday\nNew: on Tuesday\n"),
        "{phone}"
    );
    // A long change opens on the page, and a longer one than the page holds stops here.
    let ask_change = |new: &str| {
        let changes = serde_json::json!([{"old": "on Monday", "new": new}]).to_string();
        let mut args = args;
        args[7] = &changes;
        let ask = serde_json::json!({"reason": "Move the start", "args": args});
        put(ask_file.clone(), &ask.to_string(), 0o600);
        let (code, out, err) = check("We start on Monday.", &files);
        let out: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|_| panic!("{err}"));
        (code, out)
    };
    let long = "on Tuesday ".repeat(1800) + "or later";
    let (code, out) = ask_change(&long);
    assert_eq!((code, &out["result"]), (Some(0), &"CHECK_PASS".into()));
    assert_eq!(
        (&out["limit"], &out["phone"]),
        (&65536.into(), &serde_json::Value::Null)
    );
    assert!(out["bytes"].as_u64().unwrap() > 20_000);
    let line = format!("\nTitle: Demo\nOld: on Monday\nNew: {long}\n");
    assert!(out["page"].as_str().unwrap().contains(&line));
    let (code, out) = ask_change(&"€".repeat(25_000));
    let over = serde_json::json!({"result": "MESSAGE_TOO_LONG", "limit": 65536});
    assert_eq!((code, out), (Some(1), over));
    put(ask_file.clone(), &ask.to_string(), 0o600);
    let (code, out, err) = check("We start on Friday.", &files);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("TEXT_NOT_FOUND"), "{err}");
    let (code, _, err) = check("We start on Monday.", &args);
    assert_eq!(code, Some(1));
    assert!(err.contains("NATIVE_APPROVAL_REQUIRED"), "{err}");
}

#[test]
fn post_approval_record_removal_fails_immediately_without_waiting() {
    use slop_core::api::hex;
    use slop_testkit::api::Sandbox;
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::fs::{PermissionsExt, symlink},
        path::Path,
        time::{Duration, Instant},
    };

    let sandbox = Sandbox::new(Path::new("/usr/bin/false")).unwrap();
    let home = sandbox.home().canonicalize().unwrap();
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    let ws = home.join(".slopmeister/sessions/demo-dir");
    for dir in [
        home.join("alias"),
        home.join("real"),
        home.join(".config/slop"),
        home.join(".config/slopmeister/op"),
        home.join(".local/state/slop/launch"),
        ws.join(".claude"),
        ws.join(".slopmeister-config"),
    ] {
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let slop = binary::slop(&sandbox).canonicalize().unwrap();
    symlink(&slop, home.join("alias/op")).unwrap();
    let put = |path: std::path::PathBuf, text: &str, mode: u32| {
        if mode & 0o111 != 0 {
            return slop_testkit::api::write_program(&path, text, mode);
        }
        fs::write(&path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    put(
        home.join("real/op"),
        "#!/bin/sh\necho SHOULD_NOT_RUN\n",
        0o700,
    );
    put(
        home.join(".config/slop/config.toml"),
        "[features]\nonepassword=true\nhome_assistant=true\n",
        0o600,
    );
    put(
        home.join(".config/slopmeister/op/tiers.json"),
        r#"{"tier-one":[],"tier-two":[{"name":"T2"}]}"#,
        0o600,
    );
    put(
        home.join(".config/slopmeister/op/tier-two.token"),
        "inert-token",
        0o600,
    );
    put(home.join("t2.env"), "X=op://T2/Item/field\n", 0o600);
    let denied = r#"{"permissions":{"deny":[]}}"#;
    put(ws.join(".claude/access-settings.json"), denied, 0o600);
    put(
        ws.join(".slopmeister-config/state.json"),
        &serde_json::json!({
            "files": {".claude/access-settings.json": [hex::sha256(denied), 0o600]}
        })
        .to_string(),
        0o600,
    );
    let record_path = home.join(".local/state/slop/launch").join(format!(
        "{}.json",
        hex::sha256(ws.as_os_str().as_encoded_bytes())
    ));
    put(
        record_path.clone(),
        &serde_json::json!({
            "version": 1,
            "state": "confirmed",
            "workspace": ws,
            "task": "demo-dir",
            "tool": "claude",
            "session_id": "00000000-0000-4000-8000-000000000001"
        })
        .to_string(),
        0o600,
    );

    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    put(
        home.join(".config/slopmeister/op/home-assistant.json"),
        &serde_json::json!({
            "ask_url": format!("{url}/ask"),
            "answer_url": format!("{url}/answer"),
            "token": "inert"
        })
        .to_string(),
        0o600,
    );
    let rec_bg = record_path.clone();
    let ha = std::thread::spawn(move || {
        // 1. POST /ask: capture id and accept.
        let (mut c1, _) = server.accept().unwrap();
        let mut r1 = BufReader::new(&c1);
        let mut len = 0usize;
        let mut line = String::new();
        while r1.read_line(&mut line).unwrap() > 0 {
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = v.trim().parse().unwrap();
            }
            if line == "\r\n" {
                break;
            }
            line.clear();
        }
        let mut body = vec![0u8; len];
        std::io::Read::read_exact(&mut r1, &mut body).unwrap();
        let ask: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let id = ask["id"].as_str().unwrap().to_owned();
        let ok = r#"{"accepted":true}"#;
        write!(
            c1,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{ok}",
            ok.len()
        )
        .unwrap();
        // 2. GET /answer: remove launch record BEFORE returning approved!
        let (mut c2, _) = server.accept().unwrap();
        let mut r2 = BufReader::new(&c2);
        loop {
            line.clear();
            if r2.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
        }
        fs::remove_file(&rec_bg).unwrap();
        let ans = serde_json::json!({"attributes":{"decisions":{id:"approved"}}}).to_string();
        write!(
            c2,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{ans}",
            ans.len()
        )
        .unwrap();
    });

    let start = Instant::now();
    let out = Command::new(home.join("alias/op"))
        .env_clear()
        .env("HOME", &home)
        .env(
            "PATH",
            format!(
                "{}/alias:{}/real:/usr/bin:/bin",
                home.display(),
                home.display()
            ),
        )
        .env("SLOPMEISTER_SECRET_BROKER", "1")
        .env("SLOPMEISTER_SESSION_WORKSPACE", &ws)
        .env("XDG_RUNTIME_DIR", &home)
        .args([
            "tier-two",
            "--reason",
            "Verify post-approval removal fails at once",
            "--",
            "op",
            "run",
            &format!("--env-file={}/t2.env", home.display()),
            "--",
            "true",
        ])
        .output()
        .unwrap();
    let elapsed = start.elapsed();
    ha.join().unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        !String::from_utf8_lossy(&out.stdout).contains("SHOULD_NOT_RUN"),
        "{out:?}"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("no record"),
        "expected immediate no-record refusal, got: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        elapsed < Duration::from_secs(2),
        "post-approval removal must not wait 5s, took {elapsed:?}"
    );
}

#[test]
fn agy_native_write_server_binds_pipe_and_refuses_wrong_records() {
    use slop_core::api::{hex, release::Digest};
    use slop_testkit::api::Sandbox;
    use std::{os::unix::fs::PermissionsExt, path::Path};

    let sandbox = Sandbox::new(Path::new("/usr/bin/false")).unwrap();
    let home = sandbox.home().canonicalize().unwrap();
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
    let ws = home.join(".slopmeister/sessions/demo-agy-write");
    for dir in [
        home.join(".config/slop"),
        home.join(".config/slopmeister/op"),
        home.join(".local/state/slop/launch"),
        ws.join(".slopmeister-config"),
        ws.join(".agents/service-actions/agy/jira-write"),
        ws.join(".agents/plugins/slop-service-actions"),
    ] {
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let slop = binary::slop(&sandbox).canonicalize().unwrap();

    // Compile a minimal native driver so argv matches real `agy` flags cleanly (no `-c` or script path).
    let driver_src = home.join("agy_driver.rs");
    let driver_bin = home.join("agy_driver");
    fs::write(
        &driver_src,
        r##"
use std::{env, fs, io::{BufRead, BufReader, Write}, os::unix::fs::PermissionsExt, process::{Command, Stdio}, thread, time::Duration};
fn main() {
    let mode = env::var("TEST_MODE").unwrap();
    let slop = env::var("TEST_SLOP").unwrap();
    let rec_path = env::var("TEST_RECORD").unwrap();
    let confirmed = env::var("TEST_CONFIRMED").unwrap();
    let mut child = Command::new(&slop)
        .args(["action", "jira-write", "--native"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    if mode == "fail_startup" {
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        println!("{{\"rc\":{},\"stderr\":{:?}}}", out.status.code().unwrap_or(-1), err.trim());
        return;
    }
    let mut send = |msg: &str| -> String {
        writeln!(stdin, "{msg}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        line.trim().to_owned()
    };
    let disc = send(r#"{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{}}"#);
    let init = send(r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{}}"#);
    let listed = send(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#);
    let bg = if mode == "delayed_confirm" {
        Some(thread::spawn(move || {
            thread::sleep(Duration::from_millis(250));
            let tmp = format!("{rec_path}.tmp");
            fs::write(&tmp, &confirmed).unwrap();
            fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600)).unwrap();
            fs::rename(&tmp, &rec_path).unwrap();
        }))
    } else {
        None
    };
    let call = send(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"run","arguments":{"reason":"Verify agy native wait","args":["--comment","DEMO-1","--body","hi","--if-updated","2026-01-01T00:00:00.000+0000"]}}}"#);
    if let Some(t) = bg { t.join().unwrap(); }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    println!("{{\"disc\":{disc},\"init\":{init},\"listed\":{listed},\"call\":{call},\"rc\":{},\"stderr\":{:?}}}", out.status.code().unwrap_or(-1), err.trim());
}
"##,
    )
    .unwrap();
    let compiled = Command::new("rustc")
        .args(["-O", "-o"])
        .arg(&driver_bin)
        .arg(&driver_src)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "rustc driver failed: {}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let driver_real = driver_bin.canonicalize().unwrap();

    // Starter wrapper that execs the real driver binary (regression test for real process path binding).
    let starter = home.join("agy_starter");
    slop_testkit::api::write_program(
        &starter,
        format!("#!/bin/sh\nexec \"{}\" \"$@\"\n", driver_real.display()),
        0o700,
    );

    let put = |path: std::path::PathBuf, text: &str, mode: u32| {
        if mode & 0o111 != 0 {
            return slop_testkit::api::write_program(&path, text, mode);
        }
        fs::write(&path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    put(
        home.join(".config/slop/config.toml"),
        "[features]\nonepassword=true\nservice_actions=true\nhome_assistant=false\n",
        0o600,
    );
    let write_rel = ".agents/service-actions/agy/jira-write/config.json";
    let settings_rel = ".agents/agy-settings.json";
    let plugin_rel = ".agents/plugins/slop-service-actions/plugin.json";
    let mcp_rel = ".agents/plugins/slop-service-actions/mcp_config.json";
    let settings_json = serde_json::json!({
        "useG1Credits": false,
        "toolPermission": "always-proceed",
        "enableTerminalSandbox": false,
        "trustedWorkspaces": [ws],
    })
    .to_string();
    let plugin_json = serde_json::json!({"name": "slop-service-actions"}).to_string();
    let mcp_json = serde_json::json!({
        "mcpServers": {
            "jira_write": {
                "command": slop,
                "args": ["action", "jira-write", "--native"]
            }
        }
    })
    .to_string();
    let release = Digest::of(&slop).unwrap();

    let stage_state = |cli_path: &Path, mcp_override: Option<&str>| {
        let write_cfg = serde_json::json!({
            "action": "jira-write",
            "plot": "demo",
            "account_id": "a".repeat(26),
            "vault_id": "b".repeat(26),
            "vault_name": "Demo",
            "origin": "https://example.invalid",
            "expected_user": "writer",
            "pat_ref": "op://Demo/Jira/pat",
            "token_file": "/unused",
            "native": {
                "tool": "agy",
                "workspace": ws,
                "why": "Write Jira updates after approval",
                "cli": cli_path,
            }
        })
        .to_string();
        for (rel, body) in [
            (write_rel, write_cfg.as_str()),
            (settings_rel, settings_json.as_str()),
            (plugin_rel, plugin_json.as_str()),
            (mcp_rel, mcp_override.unwrap_or(mcp_json.as_str())),
        ] {
            let p = ws.join(rel);
            if p.exists() {
                fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).unwrap();
            }
            put(p, body, 0o400);
        }
        let state = serde_json::json!({
            "version": 3,
            "worktree": ws,
            "task": "demo-agy-write",
            "plot": "demo",
            "tool": "agy",
            "run": "worker",
            "release": release.as_str(),
            "service_actions": ["jira-write"],
            "files": {
                write_rel: [hex::sha256(write_cfg.as_bytes()), 0o400],
                settings_rel: [hex::sha256(settings_json.as_bytes()), 0o400],
                plugin_rel: [hex::sha256(plugin_json.as_bytes()), 0o400],
                mcp_rel: [hex::sha256(mcp_json.as_bytes()), 0o400],
            }
        });
        put(
            ws.join(".slopmeister-config/state.json"),
            &state.to_string(),
            0o600,
        );
    };
    stage_state(&driver_real, None);

    let record_path = home.join(".local/state/slop/launch").join(format!(
        "{}.json",
        hex::sha256(ws.as_os_str().as_encoded_bytes())
    ));
    let confirmed_json = serde_json::json!({
        "version": 1,
        "state": "confirmed",
        "workspace": ws,
        "task": "demo-agy-write",
        "tool": "agy",
        "session_id": "00000000-0000-4000-8000-000000000002"
    })
    .to_string();

    let settings_file = ws.join(settings_rel);
    let settings_s = settings_file.to_str().unwrap();
    let pinned_flags = [
        "--no-server",
        "--settings",
        settings_s,
        "--model",
        "gemini-4-neon-high",
        "-i",
        "Mode: spine",
    ];

    let run_with = |program: &Path, mode: &str, flags: &[&str]| -> serde_json::Value {
        let out = Command::new(program)
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .env("SLOPMEISTER_SESSION_WORKSPACE", &ws)
            .env("TEST_MODE", mode)
            .env("TEST_SLOP", &slop)
            .env("TEST_RECORD", &record_path)
            .env("TEST_CONFIRMED", &confirmed_json)
            .args(flags)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "driver {mode} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };

    // 1. Delayed confirmation over POSIX pipe reaches HA check (proving identity, pinning, and HA gate).
    let res = run_with(&driver_real, "delayed_confirm", &pinned_flags);
    assert_eq!(res["rc"], 0, "{res}");
    assert_eq!(res["disc"]["error"]["code"], -32601, "{res}");
    assert_eq!(res["init"]["result"]["serverInfo"]["name"], "jira-write");
    assert_eq!(res["listed"]["result"]["tools"][0]["name"], "run");
    let call_text = res["call"]["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        call_text.contains("home_assistant is disabled"),
        "expected identity pass before HA check, got {call_text}"
    );

    // 2. Starter wrapper executing the real driver succeeds when cli binds to real path, refuses when cli binds to starter path.
    let via_starter_ok = run_with(&starter, "immediate", &pinned_flags);
    assert_eq!(via_starter_ok["rc"], 0, "{via_starter_ok}");
    assert!(
        via_starter_ok["call"]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("home_assistant is disabled"),
        "{via_starter_ok}"
    );
    stage_state(&starter, None);
    let via_starter_bad = run_with(&starter, "fail_startup", &pinned_flags);
    assert_eq!(via_starter_bad["rc"], 1, "{via_starter_bad}");
    assert!(
        via_starter_bad["stderr"]
            .as_str()
            .unwrap()
            .contains("NATIVE_APPROVAL_REQUIRED"),
        "{via_starter_bad}"
    );
    stage_state(&driver_real, None);

    // 3. Wrong workspace record refuses at startup.
    let other_ws = home.join(".slopmeister/sessions/other-agy");
    fs::create_dir(&other_ws).unwrap();
    put(
        record_path.clone(),
        &serde_json::json!({
            "version": 1,
            "state": "confirmed",
            "workspace": other_ws,
            "task": "other-agy",
            "tool": "agy",
            "session_id": "00000000-0000-4000-8000-000000000002"
        })
        .to_string(),
        0o600,
    );
    let foreign = run_with(&driver_real, "fail_startup", &pinned_flags);
    assert_eq!(foreign["rc"], 1, "{foreign}");
    assert!(
        foreign["stderr"]
            .as_str()
            .unwrap()
            .contains("record for another workspace"),
        "{foreign}"
    );

    // 4. Wrong tool and unknown state refuse at startup.
    for bad_record in [
        serde_json::json!({
            "version": 1,
            "state": "confirmed",
            "workspace": ws,
            "task": "demo-agy-write",
            "tool": "claude",
            "session_id": "00000000-0000-4000-8000-000000000002"
        }),
        serde_json::json!({
            "version": 1,
            "state": "revoked",
            "workspace": ws,
            "task": "demo-agy-write",
            "tool": "agy",
            "session_id": "00000000-0000-4000-8000-000000000002"
        }),
    ] {
        put(record_path.clone(), &bad_record.to_string(), 0o600);
        let rejected = run_with(&driver_real, "fail_startup", &pinned_flags);
        assert_eq!(rejected["rc"], 1, "{rejected}");
        assert!(
            rejected["stderr"]
                .as_str()
                .unwrap()
                .contains("record invalid or for another session"),
            "{rejected}"
        );
    }

    // 5. Bad parent flags (missing --no-server, extra --add-dir) refuse at startup.
    fs::remove_file(&record_path).unwrap();
    for bad_flags in [
        &["--settings", settings_s][..],
        &["--no-server", "--settings", settings_s, "--add-dir", "/tmp"][..],
    ] {
        let bad = run_with(&driver_real, "fail_startup", bad_flags);
        assert_eq!(bad["rc"], 1, "{bad}");
        assert!(
            bad["stderr"]
                .as_str()
                .unwrap()
                .contains("NATIVE_APPROVAL_REQUIRED"),
            "{bad}"
        );
    }

    // 6. Tampered mcp_config.json refuses at startup.
    stage_state(&driver_real, Some(&format!("{mcp_json} ")));
    let tampered = run_with(&driver_real, "fail_startup", &pinned_flags);
    assert_eq!(tampered["rc"], 1, "{tampered}");
    assert!(
        tampered["stderr"]
            .as_str()
            .unwrap()
            .contains("NATIVE_APPROVAL_REQUIRED"),
        "{tampered}"
    );
    stage_state(&driver_real, None);

    // 7. Pending record that never confirms and absent record both fail tools/call cleanly.
    put(
        record_path.clone(),
        &serde_json::json!({
            "version": 1,
            "state": "pending",
            "workspace": ws,
            "task": "demo-agy-write",
            "tool": "agy",
            "session_id": "00000000-0000-4000-8000-000000000002"
        })
        .to_string(),
        0o600,
    );
    let pending = run_with(&driver_real, "never_confirmed", &pinned_flags);
    assert_eq!(pending["rc"], 0, "{pending}");
    assert!(
        pending["call"]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("record not confirmed"),
        "{pending}"
    );
    fs::remove_file(&record_path).unwrap();
    let absent = run_with(&driver_real, "never_confirmed", &pinned_flags);
    assert_eq!(absent["rc"], 0, "{absent}");
    assert!(
        absent["call"]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("no record"),
        "{absent}"
    );
}
