use super::*;

fn send(ws: Option<&Path>, params: &str, code: i32, count: usize) -> Value {
    let w = World::new();
    save_manager(&w);
    let mut args = params.split_whitespace();
    let mut cmd = w.slop(&["mail", args.next().unwrap(), "--workspace"]);
    cmd.arg(ws.unwrap_or(&w.home))
        .args(args)
        .env("GIT_AUTHOR_NAME", "Demo")
        .env("ORCA_TERMINAL_HANDLE", "term_test")
        .env("ORCA_ENVIRONMENT", "wrong");
    if params.contains("--body-file") {
        let path = w.home.join("input");
        fs::write(&path, "ping").unwrap();
        cmd.stdin(fs::File::open(path).unwrap());
    }
    if params.contains("--check-leak") {
        let path = w.home.join("patterns");
        fs::write(&path, "SYNTHETIC_99").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        cmd.env("SLOPMEISTER_PRIVATE_PATTERNS", path);
    }
    let receipt = result(&mut cmd, code);
    let calls = fs::read_to_string(w.home.join("calls")).unwrap_or_default();
    assert_eq!(calls.lines().count(), count, "{calls} {receipt}");
    if count > 0 {
        assert!(
            calls.contains("orchestration send ") && calls.contains("--body-file -"),
            "{calls}"
        );
        if params.contains("--subject blocked") {
            assert!(calls.contains("--type handoff "), "{calls}");
        }
        if params.contains("test") && !params.starts_with("bot-clear") {
            assert!(
                calls.contains("--subject test ") && calls.contains("\tping\n"),
                "{calls}"
            );
        }
        if params.contains("--wait-ms 110000") {
            assert!(calls.contains("--timeout-ms 30000 "), "{calls}");
        }
        if params.contains("req_1") {
            assert!(calls.contains("req_1"), "{calls}");
        }
        if params.contains("--body-file") {
            assert!(
                calls.contains("bot:Demo") && calls.contains("paired"),
                "{calls}"
            );
        }
    } else {
        assert!(receipt["error"].as_str().unwrap().contains(
            if receipt["checks"]["leak_scan"] == false {
                "--check-leak failed: "
            } else if receipt["checks"]["head_match"] == true {
                "git status"
            } else {
                "--head"
            }
        ));
    }
    receipt
}

#[test]
fn routes_retries_and_uncertain_sends() {
    assert_eq!(
        send(
            None,
            "send --to bot:Demo --subject test --body ping --wait-ms 0",
            0,
            1
        )["sent"],
        true
    );
    assert_eq!(
        send(None, "send --subject test --body-file - --wait-ms 1", 0, 3)["received"][0]["body"],
        "response"
    );
    let uncertain = send(
        None,
        "send --to run:run_other --subject uncertain --body ping",
        1,
        3,
    );
    assert_eq!(uncertain["sent"], "unknown");
    assert_eq!(uncertain["send_request_id"].as_str().unwrap().len(), 36);
    send(
        None,
        "send --to paired:term_demo --retry-request req_1 --subject test --body ping --wait-ms 0",
        0,
        1,
    );
    send(
        None,
        "bot-reply --host paired --to term_demo --subject test --body ping",
        0,
        1,
    );
    send(
        None,
        "bot-clear-push --host local --to term_demo --head deadbee --subject test --body deadbee",
        1,
        0,
    );
}

#[test]
fn long_bot_notes_do_not_stop_a_reply() {
    let w = World::new();
    let notes = w.home.join("Demo-NOTES.md");
    let old = "- old line\n".repeat(2000);
    fs::write(&notes, format!("- [demo] first\n{old}")).unwrap();
    let mut cmd = w.slop(&["mail", "bot-reply", "--host", "local"]);
    cmd.env("ORCA_TERMINAL_HANDLE", "term_test")
        .args(["--to", "term_demo", "--subject", "test", "--body", "ping"])
        .args(["--note-key", "demo", "--note", "second", "--note-file"])
        .arg(&notes);
    assert_eq!(result(&mut cmd, 0)["note_updated"], true);
    let text = fs::read_to_string(&notes).unwrap();
    assert_eq!(text, format!("- [demo] second\n{old}"));
}

#[test]
fn clearance_requires_a_matching_clean_head() {
    let w = World::new();
    let repo = w.home.join("repo");
    fs::create_dir(&repo).unwrap();
    let git = |args: &[&str]| {
        let out = w
            .command("git")
            .current_dir(&repo)
            .args([
                "-c",
                "user.name=Demo",
                "-c",
                "user.email=demo@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "--quiet"]);
    let file = repo.join("tracked");
    fs::write(&file, "first").unwrap();
    git(&["add", "tracked"]);
    git(&["commit", "-m", "Add tracked file"]);
    let gate = |sha: String| {
        format!(
            "bot-clear-push --host local --to term_demo --head {sha} --base {sha} --subject test --body {sha}"
        )
    };
    let request = gate(git(&["rev-parse", "HEAD"]));
    assert_eq!(send(Some(&repo), &request, 0, 1)["cleared"], true);
    fs::write(file, "second").unwrap();
    assert_eq!(
        send(Some(&repo), &request, 1, 0)["checks"]["clean_tree"],
        false
    );
    git(&["commit", "-am", "Change tracked file"]);
    assert_eq!(
        send(Some(&repo), &request, 1, 0)["checks"]["head_match"],
        false
    );
    git(&[
        "init",
        "--quiet",
        "--object-format=sha256",
        "-b",
        "trunk",
        "app",
    ]);
    git(&["-C", "app", "commit", "--allow-empty", "-qm", "Start"]);
    git(&[
        "-C",
        "app",
        "update-ref",
        "refs/remotes/origin/trunk",
        "HEAD",
    ]);
    git(&[
        "-C",
        "app",
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/trunk",
    ]);
    let request = gate(git(&["-C", "app", "rev-parse", "HEAD"])) + " --check-leak";
    let receipt = send(Some(&repo.join("app")), &request, 0, 1);
    assert_eq!(receipt["cleared"], true);
    assert_eq!(receipt["checks"]["leak_scan"], true);
    // A failed check names its cause and never the matched value.
    let app = repo.join("app");
    let refused = |request: &str, cause: &str| {
        let receipt = send(Some(&app), request, 1, 0);
        assert_eq!(receipt["checks"]["leak_scan"], false);
        assert!(
            receipt["error"].as_str().unwrap().contains(cause),
            "{receipt}"
        );
        assert!(!receipt.to_string().contains("SYNTHETIC_99"), "{receipt}");
    };
    git(&[
        "-C",
        "app",
        "symbolic-ref",
        "--delete",
        "refs/remotes/origin/HEAD",
    ]);
    refused(&request, "cannot verify origin/HEAD");
    git(&[
        "-C",
        "app",
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/trunk",
    ]);
    fs::write(app.join("leak"), "SYNTHETIC_99").unwrap();
    git(&["-C", "app", "add", "leak"]);
    git(&["-C", "app", "commit", "-qm", "Add leak"]);
    let request = gate(git(&["-C", "app", "rev-parse", "HEAD"])) + " --check-leak";
    refused(&request, "failed: private identifier or secret found");
}

#[test]
fn manager_status_reports_use_waking_mail() {
    for flags in ["", "--type status", "--to paired:bot:Demo --type status"] {
        let request = format!("send {flags} --subject blocked --body ping --wait-ms 0");
        assert_eq!(send(None, &request, 0, 1)["sent"], true);
    }
}

#[test]
fn rejected_or_misdirected_manager_mail_never_succeeds_or_resends() {
    let refused = send(
        None,
        "send --subject rejected --body ping --wait-ms 0",
        1,
        2,
    );
    assert_eq!(refused["sent"], false);
    let dropped = send(None, "send --subject dropped --body ping --wait-ms 0", 1, 2);
    assert_eq!(dropped["sent"], "unknown");
    assert_eq!(dropped["send_request_id"].as_str().unwrap().len(), 36);
    let wrong = send(
        None,
        "send --subject wrong-target --body ping --wait-ms 0",
        1,
        2,
    );
    assert_eq!(wrong["sent"], "unknown");
    assert_eq!(wrong["send_request_id"].as_str().unwrap().len(), 36);
}

fn settle(subject: &str, extra: &[&str], code: i32) -> (Value, Vec<String>, usize) {
    let w = World::new();
    save_manager(&w);
    let mut cmd = w.slop(&["mail", "send", "--workspace"]);
    cmd.arg(&w.home)
        .arg(format!("--subject={subject}"))
        .args(["--body", "ping", "--wait-ms", "0"])
        .args(extra)
        .env("ORCA_TERMINAL_HANDLE", "term_test");
    let receipt = result(&mut cmd, code);
    let read = |name: &str| fs::read_to_string(w.home.join(name)).unwrap_or_default();
    let calls = read("calls").lines().map(String::from).collect();
    (receipt, calls, read("calls.mailbox").lines().count())
}

pub(super) fn number(call: &str) -> &str {
    let (_, rest) = call.split_once("--retry-request ").expect(call);
    rest.split_whitespace().next().unwrap()
}

#[test]
fn slow_reply_is_settled_as_sent_once() {
    let (receipt, calls, mails) = settle("slow", &["--to", "paired:bot:Demo"], 0);
    assert_eq!(receipt["sent"], true, "{receipt}");
    assert_eq!(receipt["message_id"], "msg_demo");
    assert_eq!(receipt["send_request_id"], number(&calls[0]));
    assert_eq!(mails, 1);
    let sends = |c: &&String| c.starts_with("orchestration send ");
    assert_eq!(calls.iter().filter(sends).count(), 1, "{calls:?}");
}

#[test]
fn lost_send_repeats_with_the_same_number() {
    let (receipt, calls, mails) = settle("lost", &["--to", "run:run_other"], 0);
    assert_eq!(receipt["sent"], true, "{receipt}");
    assert_eq!((calls.len(), mails), (3, 1), "{calls:?}");
    assert_eq!(calls[0], calls[2]);
    assert!(calls[1].starts_with("orchestration request-show --request "));
    assert!(calls[1].contains(number(&calls[0])));
}

#[test]
fn open_result_names_one_command() {
    let start = std::time::Instant::now();
    let (receipt, calls, _) = settle("open", &["--to", "run:run_other"], 1);
    assert!(start.elapsed().as_secs() < 45, "{:?}", start.elapsed());
    assert_eq!(receipt["sent"], "unknown");
    let command = format!(
        "fixtures/session/orca orchestration request-show --request {} --json",
        number(&calls[0])
    );
    let error = receipt["error"].as_str().unwrap();
    assert!(error.contains(&command), "{error}");
}

#[test]
fn answered_failures_report_what_orca_knows() {
    for (subject, sent, calls) in [
        ("refused", json!(false), 2),
        ("orca-down", json!(false), 1),
        ("timeout", json!(true), 2),
    ] {
        let out = settle(subject, &["--to", "run:run_other"], (sent != true) as i32);
        assert_eq!(out.0["sent"], sent, "{subject} {}", out.0);
        assert_eq!(out.1.len(), calls, "{subject} {:?}", out.1);
    }
}

#[test]
fn a_too_old_app_is_named_but_never_a_word_of_the_mail() {
    for (subject, unknown, names) in [
        ("plain", "--retry-request", true),
        // A word of the command as subject hides nothing.
        ("send", "--retry-request", true),
        ("--private", "--private", false),
        // Looks like an option of ours, but it can just as well be the subject.
        ("--full", "--full", false),
    ] {
        let w = World::new();
        save_manager(&w);
        let orca = w.home.join("bin/old-orca");
        let reply = json!({"ok":false,"error":{"code":"invalid_argument","message":format!("Unknown flag {unknown} for command: orchestration send")}});
        // An app without our request number does not know the question about it either.
        let asked = if names { "orca" } else { "request-show" };
        let script = format!(
            r#"#!/bin/sh
echo "$1" >>"$HOME/asked"
case "$1 $2" in
    "--version "*) echo 1.4.290; exit ;;
    *" {asked}") echo '{{"ok":true,"result":{{"state":"absent"}}}}'; exit ;;
esac
echo '{reply}'
exit 1
"#
        );
        write_file(&orca, script, 0o700);
        let mut cmd = w.slop(&["mail", "send", "--workspace"]);
        cmd.arg(&w.home)
            .arg(format!("--subject={subject}"))
            .args(["--body", "ping", "--wait-ms", "0", "--to", "run:run_other"])
            .env("PLOT_SESSION_ORCA", &orca)
            .env("ORCA_TERMINAL_HANDLE", "term_test");
        let receipt = result(&mut cmd, 1);
        let error = receipt["error"].as_str().unwrap();
        let asked = fs::read_to_string(w.home.join("asked")).unwrap();
        let versions = asked.lines().filter(|l| *l == "--version").count();
        let sentence =
            "Orca 1.4.290 does not know `orchestration send --retry-request`, which Ikarus needs";
        assert_eq!(error.contains(sentence), names, "{subject}: {error}");
        assert!(!error.contains("--private"), "{error}");
        assert_eq!(versions, names as usize, "{subject}: {asked}");
    }
}

/// A reply that looks like one of a too old app, but says that the mail went out or may have.
#[test]
fn a_mail_that_may_be_out_is_looked_up_first() {
    for data in [
        json!({"requestSent":true}),
        json!({"committed":true}),
        json!({"recovery":"look"}),
    ] {
        let w = World::new();
        save_manager(&w);
        let orca = w.home.join("bin/odd-orca");
        let error = json!({"code":"invalid_argument","message":"Unknown flag --retry-request for command: orchestration send","data":data});
        let reply = json!({"ok":false,"error":error});
        let receipt =
            json!({"ok":true,"result":{"state":"completed","receipt":{"messageId":"msg_demo"}}});
        let script = format!(
            "#!/bin/sh\n[ \"$2\" = request-show ] && echo '{receipt}' && exit\necho '{reply}'\nexit 1\n"
        );
        write_file(&orca, script, 0o700);
        let mut cmd = w.slop(&["mail", "send", "--workspace"]);
        cmd.arg(&w.home)
            .args([
                "--subject",
                "plain",
                "--body",
                "ping",
                "--wait-ms",
                "0",
                "--to",
                "run:run_other",
            ])
            .env("PLOT_SESSION_ORCA", &orca)
            .env("ORCA_TERMINAL_HANDLE", "term_test");
        let receipt = result(&mut cmd, 0);
        assert_eq!(receipt["sent"], true, "{data} {receipt}");
    }
}

#[test]
fn a_command_names_what_a_too_old_app_lacks() {
    let w = World::new();
    save_manager(&w);
    let orca = w.home.join("bin/old-orca");
    let script = r#"#!/bin/sh
echo "$1" >>"$HOME/asked"
[ "$1" = --version ] && echo 1.4.290 && exit
echo '{"ok":false,"error":{"code":"invalid_argument","message":"Unknown command: word"}}'
exit 1
"#;
    write_file(&orca, script, 0o700);
    let home = w.home.to_str().unwrap();
    for (args, lacks) in [
        (&["worker", "status"][..], "worktree ps"),
        (
            &[
                "mail",
                "send",
                "--workspace",
                home,
                "--subject",
                "x",
                "--body",
                "ping",
            ],
            "orchestration run-current",
        ),
    ] {
        let _ = fs::remove_file(w.home.join("asked"));
        let mut cmd = w.slop(args);
        cmd.env("PLOT_SESSION_ORCA", &orca)
            .env("ORCA_TERMINAL_HANDLE", "term_test");
        let receipt = result(&mut cmd, 1);
        let error = receipt["error"].as_str().unwrap();
        let sentence = format!("Orca 1.4.290 does not know `{lacks}`, which Ikarus needs");
        assert!(error.contains(&sentence), "{error}");
        assert!(!error.contains("hosts.json"), "{error}");
        let asked = fs::read_to_string(w.home.join("asked")).unwrap();
        assert_eq!(asked.matches("--version").count(), 1, "{asked}");
    }
}

#[test]
fn success_needs_a_message_number_of_this_mail() {
    let to = ["--to", "run:run_other"];
    let (receipt, calls, _) = settle("no-number", &to, 0);
    assert_eq!(receipt["message_id"], "msg_demo", "{receipt}");
    assert_eq!(calls.len(), 2, "{calls:?}");

    let (receipt, _, _) = settle("odd-number", &to, 1);
    assert_eq!(receipt["sent"], "unknown");
    assert!(!receipt.to_string().contains("private text"), "{receipt}");

    let (receipt, calls, _) = settle("taken-back", &to, 1);
    assert_eq!(receipt["sent"], "unknown", "{receipt}");
    assert_eq!(receipt["send_request_id"], number(&calls[0]));

    let retry = [&to[..], &["--retry-request", "req_first"]].concat();
    let (receipt, calls, _) = settle("replayed", &retry, 0);
    assert_eq!(receipt["message_id"], "msg_demo", "{receipt}");
    assert_eq!(calls.len(), 4, "{calls:?}");
    let (receipt, calls, _) = settle("other-mail", &retry, 1);
    assert_eq!(receipt["sent"], false, "{receipt}");
    assert_eq!(calls.len(), 3, "{calls:?}");
}

#[test]
fn refused_mail_names_the_reason_and_the_long_bot_address() {
    let unknown = "runtime_error: There is no bot named Sample on this computer.";
    for (subject, to, reason, long) in [
        ("unknown-bot", "bot:Sample", unknown, true),
        ("unknown-bot", "paired:bot:Sample", unknown, false),
        ("refused", "bot:Sample", "run_not_found", false),
        (
            "orca-down",
            "bot:Sample",
            "runtime_unavailable: Orca is not running.",
            false,
        ),
        ("--private", "bot:Sample", "invalid_argument", false),
        // Orca repeats one line of this subject.
        (
            "unknown-bot \n Sample ",
            "bot:Sample",
            "runtime_error (for",
            true,
        ),
    ] {
        let (receipt, _, mails) = settle(subject, &["--to", to], 1);
        assert_eq!((&receipt["sent"], mails), (&json!(false), 0), "{receipt}");
        let error = receipt["error"].as_str().unwrap();
        assert!(error.contains(reason), "{error}");
        assert_eq!(error.contains("<host>:bot:Sample"), long, "{error}");
        assert!(!error.contains("--private") && !error.contains("orca-down"));
        // The text of the mail stands nowhere in the answer, also where Orca repeats the command.
        assert!(!receipt.to_string().contains("ping"), "{receipt}");
    }
}

#[test]
fn each_address_that_the_error_names_is_taken() {
    for wrong in ["Sample", "term_other", "bot:"] {
        let w = World::new();
        let mut cmd = w.slop(&["mail", "send", "--to", wrong, "--subject", "test"]);
        cmd.args(["--body", "ping"])
            .env("ORCA_TERMINAL_HANDLE", "term_test");
        let refused = result(&mut cmd, 1);
        assert!(!w.home.join("calls").exists());
        let error = refused["error"].as_str().unwrap();
        let (_, forms) = error.split_once(", use ").expect(error);
        let forms: Vec<_> = forms.split(", ").flat_map(|s| s.split(" or ")).collect();
        assert_eq!(forms.len(), 4, "{error}");
        for form in forms {
            let to = form.replace("<name>", "Demo").replace("<id>", "other");
            let to = to.replace("<host>", "paired");
            assert!(!to.contains('<'), "{to}");
            let (receipt, calls, _) = settle("test", &["--to", &to], 0);
            assert_eq!(receipt["sent"], true, "{to} {receipt}");
            let own = to.strip_prefix("paired:").unwrap_or(&to);
            assert!(calls[0].contains(&format!("--to {own} ")), "{calls:?}");
            assert_eq!(calls[0].contains("--on paired "), own != to, "{calls:?}");
        }
    }
}

#[test]
fn a_long_wait_is_cut_and_the_reply_says_so() {
    let sent = send(
        None,
        "send --subject test --body ping --wait-ms 110000",
        0,
        3,
    );
    let limit = sent["wait_limit"].as_str().unwrap();
    assert!(
        limit.contains("30000") && limit.contains("110000"),
        "{sent}"
    );
    let (short, calls, _) = settle("test", &["--to", "bot:Demo"], 0);
    assert!(short["wait_limit"].is_null() && calls.len() == 1, "{short}");
    let w = World::new();
    let mut cmd = w.slop(&["mail", "send", "--to", "bot:Demo", "--subject", "test"]);
    cmd.args(["--body", "ping", "--wait-ms", "soon"])
        .env("ORCA_TERMINAL_HANDLE", "term_test");
    let refused = result(&mut cmd, 1);
    assert!(refused["error"].as_str().unwrap().contains("--wait-ms"));
    assert!(!w.home.join("calls").exists());
}

fn save_manager(w: &World) {
    let config = w.home.join(".slopmeister-config");
    fs::create_dir(&config).unwrap();
    slop_core::state::save(
        &config.join("state.json"),
        &json!({"manager_run":"paired:bot:Demo"}),
    )
    .unwrap();
}

#[test]
fn manager_route_only_changes_after_a_confirmed_local_miss() {
    let to = ["--to", "bot:Demo"];
    let (local, calls, _) = settle("test", &to, 0);
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].contains("--on "));

    for subject in ["missing-local", "missing-absent", "missing-runtime"] {
        let (receipt, calls, mails) = settle(subject, &to, 0);
        if subject == "missing-runtime" {
            assert_eq!(calls.len(), 3);
            assert!(calls[1].starts_with("orchestration request-show "));
            assert!(calls[1].contains(number(&calls[0])));
        }
        let sends: Vec<_> = calls
            .iter()
            .filter(|c| c.starts_with("orchestration send "))
            .collect();
        assert_eq!((sends.len(), mails), (2, 1), "{calls:?}");
        assert!(!sends[0].contains("--on "));
        assert!(sends[1].contains("--on paired --from term_test --to bot:Demo --type handoff "));
        assert_eq!(receipt["to"], "paired:bot:Demo");
        assert_eq!(receipt["send_request_id"], number(sends[1]));
    }
    assert_eq!(local["to"], "bot:Demo");
}

#[test]
fn manager_route_keeps_other_refusals_and_unknown_outcomes_local() {
    for (subject, to, sent) in [
        ("missing-local", "bot:Other", json!(false)),
        ("refused", "bot:Demo", json!(false)),
        ("unknown-bot", "bot:Demo", json!(false)),
        ("unknown-bot", "bot:Sample", json!(false)),
        ("uncertain", "bot:Demo", json!("unknown")),
        ("wrong-target", "bot:Demo", json!("unknown")),
    ] {
        let (receipt, calls, _) = settle(subject, &["--to", to], 1);
        assert_eq!(receipt["sent"], sent, "{receipt}");
        assert_eq!(
            calls
                .iter()
                .filter(|c| c.starts_with("orchestration send "))
                .count(),
            1,
            "{calls:?}"
        );
        assert!(!calls[0].contains("--on "));
        if to == "bot:Other" {
            assert!(
                receipt["error"]
                    .as_str()
                    .unwrap()
                    .contains("<host>:bot:Other")
            );
        }
        assert_eq!(receipt["to"], to);
    }
}

#[test]
fn manager_route_never_repeats_a_possibly_delivered_request() {
    let to = ["--to", "bot:Demo"];
    let retry = [&to[..], &["--retry-request", "req_old"]].concat();
    for (subject, args) in [
        ("missing-uncertain", &to[..]),
        ("missing-runtime-unknown", &to[..]),
        ("missing-retry", &retry[..]),
    ] {
        let (receipt, calls, mails) = settle(subject, args, 1);
        assert_eq!(receipt["sent"], "unknown");
        assert_eq!(receipt["send_request_id"], number(&calls[0]));
        assert_eq!((calls.len(), mails), (2, 0), "{calls:?}");
        assert!(calls[1].starts_with("orchestration request-show "));
        assert_eq!(receipt["to"], "bot:Demo");
    }
}

/// Without bots nothing is sent, at once, and the text names the place for the result.
#[test]
fn without_a_manager_and_bots_the_chat_is_the_place() {
    let w = World::new();
    let dir = w.home.join(".config/ikarus");
    fs::create_dir_all(&dir).unwrap();
    let settings = dir.join("config.toml");
    let send_to = |to: &[&str]| {
        let mut cmd = w.slop(&["mail", "send", "--subject", "done", "--body", "ping"]);
        cmd.arg("--workspace").arg(&w.home).args(to);
        cmd.env("ORCA_TERMINAL_HANDLE", "term_test");
        let start = std::time::Instant::now();
        let receipt = result(&mut cmd, 1);
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
        assert_eq!(receipt["sent"], false);
        assert!(!w.home.join("calls").exists());
        receipt["error"].as_str().unwrap().to_owned()
    };
    let send = || send_to(&[]);
    // Without the setting the answer is the one of today.
    let today = "no manager_run in saved session state; pass --to explicitly";
    assert_eq!(send(), today);
    for (line, chat) in [("bots = true", false), ("bots = false", true)] {
        fs::write(&settings, format!("[features]\n{line}\n")).unwrap();
        fs::set_permissions(&settings, fs::Permissions::from_mode(0o600)).unwrap();
        let error = send();
        assert_eq!(
            error.contains("the last message of your chat"),
            chat,
            "{error}"
        );
        assert_eq!(error == today, !chat, "{error}");
    }
    // A named bot is no way out either.
    let error = send_to(&["--to", "bot:Dispatcher"]);
    assert!(error.contains("the last message of your chat"), "{error}");
}
