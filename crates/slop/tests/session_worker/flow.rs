use super::*;

#[test]
fn quiet_night_needs_no_remote_or_mail() {
    let w = World::new();
    for args in [&["flow"][..], &["flow", "--event"], &["flow", "--event"]] {
        assert_eq!(result(&mut w.slop(args), 0)["findings"], json!([]));
    }
    assert!(!w.home.join("calls").exists());
    assert!(!w.slop(&["flow", "wrong"]).status().unwrap().success());
}

fn prepare(w: &World) -> (PathBuf, String, impl Fn(bool) -> Value + '_) {
    let (config, manager, run) = report(w);
    (config, manager, move |event| run(event)["findings"].clone())
}

fn report(w: &World) -> (PathBuf, String, impl Fn(bool) -> Value + '_) {
    let ws = w.home.join("demo");
    private_dir(&ws);
    let config = recovery::prepare(w, &ws, recovery::FAKE);
    let config = watch::merged::own_repository(w, &ws, &config);
    let mut saved: Value = load(&config).unwrap();
    let manager = format!("bot:{}", "1".repeat(32));
    saved["manager_run"] = json!(manager);
    saved["shipping"] = "allow".into();
    saved["commit"] = "allow".into();
    save(&config, &saved).unwrap();
    let id = identity(&ws, "codex", "00000000-0000-0000-0000-000000000001");
    let mut worker: Value = load(&id).unwrap();
    worker["manager_run"] = "run_demo".into();
    worker["terminal"] = "term_demo".into();
    save(&id, &worker).unwrap();
    let trees = json!({"truncated":false,"worktrees":[{"path":ws,"agents":[{"hasLivePty":true,"agentType":"codex","state":"done"}]}]});
    write_file(
        &w.home.join("fake-bin/gh"),
        br#"#!/bin/sh
echo "$*" >>"$HOME/reads"
case "$*" in
    *"pr list"*) cat "$HOME/pulls" ;;
    */issues/1) echo '{"number":1,"state":"open","assignees":[],"labels":[]}' ;;
    */dependencies/*) echo '[]' ;;
    */issues/2) echo '{"number":2,"state":"closed","labels":[]}' ;;
    *) exit 2 ;;
esac
"#,
        0o700,
    );
    let pulls = w.home.join("pulls");
    let ready = json!({"number":8,"headRefName":"task-1","state":"OPEN","isDraft":false,"mergeable":"MERGEABLE","mergeStateStatus":"CLEAN","statusCheckRollup":[{"conclusion":"SUCCESS"}],"createdAt":watch::iso(200)});
    save(
        &pulls,
        &json!([ready,{"number":7,"state":"MERGED","mergedAt":watch::iso(130)}]),
    )
    .unwrap();
    let run = move |event: bool| {
        let mut cmd = w.slop(&["flow"]);
        // The shipping reader requires a clean Git environment even for a local read.
        cmd.env_remove("GIT_CEILING_DIRECTORIES");
        cmd.env(
            "PATH",
            format!(
                "{}/fake-bin:{}",
                w.home.display(),
                std::env::var("PATH").unwrap()
            ),
        );
        if event {
            cmd.arg("--event");
        }
        result(cmd.env("TEST_WORKERS", trees.to_string()), 0)
    };
    (config, manager, run)
}

#[test]
fn plan_reads_are_shared_across_events_but_expire_and_follow_selection() {
    let w = World::new();
    let (_, _, run) = prepare(&w);
    let config = w.home.join(".config/ikarus/flow.json");
    private_dir(config.parent().unwrap());
    let state = w.home.join(".local/state/slop/flow.json");
    let reads = || {
        fs::read_to_string(w.home.join("reads"))
            .unwrap()
            .matches("/issues/")
            .count()
    };
    save(&config, &json!({"plans":{"demo/own":[1]}})).unwrap();
    run(true);
    assert_eq!(reads(), 2);
    run(true);
    assert_eq!(reads(), 2);
    let mut stored: Value = load(&state).unwrap();
    stored["plans"]["demo/own"]["at"] = json!(1);
    save(&state, &stored).unwrap();
    run(true);
    assert_eq!(reads(), 4);
    save(&config, &json!({"plans":{"demo/own":[2]}})).unwrap();
    run(true);
    assert_eq!(reads(), 5);
}

const WAIT: &str = "Waiting on: merge of https://github.com/Demo/own/pull/7, look again 18:00 UTC";

#[test]
fn launcher_empty_manager_puts_the_wait_in_attention_without_mail() {
    let w = World::new();
    let (file, _, run) = report(&w);
    let mut saved: Value = load(&file).unwrap();
    saved["manager_run"] = json!("");
    save(&file, &saved).unwrap();
    fs::write(w.home.join("demo/demo-NOTES.md"), WAIT).unwrap();
    let v = run(true);
    assert_eq!(v["attention"][0]["kind"], "resolved");
    assert!(
        !fs::read_to_string(w.home.join("calls"))
            .unwrap()
            .contains("orchestration send")
    );
}

#[test]
fn unreadable_issue_is_unknown_and_does_not_silence_a_merge() {
    let w = World::new();
    let (_, _, run) = report(&w);
    write_file(
        &w.home.join(".config/ikarus/flow.json"),
        r#"{"plans":{"demo/own":[99]}}"#,
        0o600,
    );
    fs::write(w.home.join("demo/demo-NOTES.md"), WAIT).unwrap();
    for _ in 0..2 {
        let v = run(true);
        assert_eq!(v["unknown"], json!(["demo/own #99"]));
        assert_eq!(v["findings"][0]["kind"], "resolved");
    }
    assert_eq!(
        fs::read_to_string(w.home.join("calls"))
            .unwrap()
            .matches("orchestration send")
            .count(),
        1
    );
}

#[test]
fn unreadable_pulls_are_unknown_and_do_not_silence_a_flake() {
    let w = World::new();
    let (_, _, run) = report(&w);
    fs::write(w.home.join("pulls"), "invalid").unwrap();
    let origin = sha256(b"https://github.com/Demo/own.git");
    let end = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let rows = ["a","b"].map(|task| json!({"origin":origin,"task":task,"kind":"gate","exit_code":1,"failed_tests":["check"],"end":end}).to_string());
    write_file(
        &w.home.join(".local/state/slop/cost.jsonl"),
        rows.join("\n"),
        0o600,
    );
    let v = run(true);
    assert_eq!(v["unknown"], json!(["demo/own pull requests"]));
    assert_eq!(v["findings"][0]["kind"], "flake");
}

#[test]
fn brief_absence_does_not_repeat_mail_but_an_hour_resets_it() {
    let w = World::new();
    let (_, _, run) = prepare(&w);
    let notes = w.home.join("demo/demo-NOTES.md");
    let state = w.home.join(".local/state/slop/flow.json");
    let mails = || {
        fs::read_to_string(w.home.join("calls"))
            .unwrap()
            .matches("orchestration send")
            .count()
    };
    for (round, expected) in [1, 1, 2].into_iter().enumerate() {
        fs::write(&notes, WAIT).unwrap();
        run(true);
        assert_eq!(mails(), expected);
        if expected == 2 {
            break;
        }
        fs::write(&notes, "Waiting on: a date").unwrap();
        run(true);
        if round == 1 {
            let mut stored: Value = load(&state).unwrap();
            for record in stored["seen"].as_object_mut().unwrap().values_mut() {
                record["away"] = json!(1);
            }
            save(&state, &stored).unwrap();
        }
    }
}

#[test]
fn events_report_only_new_or_worse_findings_to_the_saved_manager() {
    let w = World::new();
    let (config, manager, run) = prepare(&w);
    let mut saved: Value = load(&config).unwrap();
    let state = w.home.join(".local/state/slop");
    let notes = w.home.join("demo/demo-NOTES.md");
    let wait = WAIT;
    let mails = || {
        let calls = fs::read_to_string(w.home.join("calls")).unwrap_or_default();
        assert!(!calls.contains("launch ") && !calls.contains("timer "));
        calls
            .lines()
            .filter(|l| l.starts_with("orchestration send"))
            .map(|l| {
                assert!(l.contains(&format!("--to {manager} ")), "{l}");
                assert!(l.contains("--type handoff "), "{l}");
                l.to_owned()
            })
            .collect::<Vec<_>>()
    };
    for text in [
        "Waiting on: an answer",
        "Waiting on: 5 January",
        "Waiting on: merge of https://github.com/Demo/own/pull/9",
    ] {
        fs::write(&notes, text).unwrap();
        assert_eq!(run(true), json!([]));
    }
    fs::write(&notes, wait).unwrap();
    assert_eq!(run(false)[0]["kind"], "resolved");
    assert!(mails().is_empty());
    assert_eq!(run(true).as_array().unwrap().len(), 1);
    run(true);
    assert_eq!(mails().len(), 1);
    fs::write(&notes, "").unwrap();
    assert_eq!(run(true)[0]["kind"], "stalled");
    assert_eq!(mails().len(), 2);
    let failed = |tasks: &[&str]| {
        let end = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let origin = sha256(b"https://github.com/Demo/own.git");
        let lines = tasks
            .iter()
            .map(|task| {
                let row = json!({"origin":origin,"kind":"gate","task":task,"end":end,
                "exit_code":1,"failed_tests":["module::check"]});
                format!("{row}\n")
            })
            .collect::<String>();
        write_file(&state.join("cost.jsonl"), lines, 0o600);
        run(true)
    };
    failed(&["demo", "demo"]);
    assert_eq!(mails().len(), 2);
    failed(&["demo", "two"]);
    failed(&["demo", "two", "three"]);
    failed(&["demo", "two"]);
    failed(&["demo", "two", "three"]);
    assert_eq!(mails().len(), 4);
    saved["manager_run"] = Value::Null;
    save(&config, &saved).unwrap();
    fs::write(&notes, wait).unwrap();
    run(true);
    assert_eq!(mails().len(), 4);
    let stored: Value = load(&state.join("flow.json")).unwrap();
    assert!(stored["attention"].to_string().contains("resolved"));
    assert!(
        !fs::read_to_string(w.home.join("reads"))
            .unwrap()
            .contains("issue list")
    );
}

#[test]
fn safety_net_is_hourly_and_does_not_consume_a_live_notice() {
    let w = World::new();
    let file = w.home.join(".local/state/slop/flow.json");
    private_dir(file.parent().unwrap());
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let meter = || {
        result(
            w.slop(&["meter", "run"])
                .env("TEST_WORKERS", r#"{"truncated":false,"worktrees":[]}"#),
            0,
        )
    };
    save(&file, &json!({"at":t-300,"attention":[{"kind":"gate"}]})).unwrap();
    meter();
    let read = || load::<Value>(&file).unwrap();
    assert_eq!(read()["at"], t - 300);
    let status = result(
        w.slop(&["worker", "status"])
            .env("TEST_WORKERS", r#"{"truncated":false,"worktrees":[]}"#),
        0,
    );
    assert_eq!(status["attention"][0]["kind"], "gate");
    save(&file, &json!({"at":t-3601})).unwrap();
    meter();
    assert!(read()["at"].as_u64().unwrap() >= t);
    assert_eq!(read()["attention"], json!([]));
}

#[test]
fn off_hides_saved_attention_from_worker_status() {
    let w = World::new();
    write_file(
        &w.home.join(".config/ikarus/flow.json"),
        r#"{"off":true}"#,
        0o600,
    );
    write_file(
        &w.home.join(".local/state/slop/flow.json"),
        r#"{"attention":[{"kind":"gate"}]}"#,
        0o600,
    );
    let status = result(
        w.slop(&["worker", "status"])
            .env("TEST_WORKERS", r#"{"truncated":false,"worktrees":[]}"#),
        0,
    );
    assert!(status.get("attention").is_none());
}

#[test]
fn active_wait_triggers_a_look_before_the_hour_is_up() {
    let w = World::new();
    let ws = w.home.join("demo");
    private_dir(&ws);
    recovery::prepare(&w, &ws, recovery::FAKE);
    let session = "00000000-0000-0000-0000-000000000001";
    identity(&ws, "codex", session);
    fs::write(ws.join("demo-NOTES.md"), "Waiting on: a date\n").unwrap();
    let flow = w.home.join(".local/state/slop/flow.json");
    save(&flow, &json!({"at":1})).unwrap();
    let mut child = w
        .command(SLOP)
        .args(["hook", "turn-end"])
        .env("SLOPMEISTER_SESSION_WORKSPACE", &ws)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    write!(
        child.stdin.take().unwrap(),
        "{}",
        json!({"session_id":session})
    )
    .unwrap();
    assert!(child.wait().unwrap().success());
    for _ in 0..100 {
        if load::<Value>(&flow).unwrap()["at"] != 1 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    panic!("wait did not trigger a look");
}

#[test]
fn invalid_flow_settings_name_the_file_and_required_permissions() {
    let w = World::new();
    let config = w.home.join(".config/ikarus/flow.json");
    for (text, mode) in [
        ("{}", 0o644),
        ("{", 0o600),
        (r#"{"plans":"oops"}"#, 0o600),
        (r#"{"plans":{"demo/own":[0]}}"#, 0o600),
    ] {
        write_file(&config, text, mode);
        let reply = result(&mut w.slop(&["flow"]), 1);
        let error = reply["error"].as_str().unwrap();
        assert!(
            error.contains("flow.json") && error.contains("0600"),
            "{error}"
        );
    }
}

#[test]
fn empty_lists_and_usage_match_a_normal_report() {
    let w = World::new();
    write_file(
        &w.home.join(".config/ikarus/flow.json"),
        r#"{"off":true}"#,
        0o600,
    );
    assert_eq!(result(&mut w.slop(&["flow"]), 0)["attention"], json!([]));
}

#[test]
fn flow_help_does_not_suggest_positional_arguments() {
    let w = World::new();
    let help = w.slop(&["flow", "--help"]).output().unwrap();
    assert!(help.status.success());
    assert!(!String::from_utf8_lossy(&help.stdout).contains("[operands]"));
}
