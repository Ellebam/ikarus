use super::*;

pub(super) const TOOL: [&str; 4] = ["--tool", "codex", "--model", "fixture-model"];

/// Somebody switches the notes of this computer off.
const OFF: &str = "(umask 077; printf '\\n[features]\\nmainframe = false\\n' >>\"$HOME/.config/slop/config.toml\")";

pub(super) fn world(name: &str) -> World {
    let mut t = World::new(name);
    t.env.insert("TEST_TOOL", "codex".into());
    let agent = t.home.join(".local/bin/codex");
    executable(agent, "#!/bin/sh\necho \"$*\" >>\"$HOME/agent\"\n");
    t
}

/// Runs `script` inside this call to Orca. With `apart` the tab runs the worker after Orca answered,
/// as a real one does, and keeps its output and exit code in the home.
pub(super) fn during(t: &World, call: &str, script: &str, apart: bool) {
    let node = "node \"$TEST_ORCA\" \"$@\"";
    let create = if apart {
        format!(
            "TEST_SILENT=1 {node}\nORCA_TERMINAL_HANDLE=term_fixture \
             \"$PLOT_SESSION_STATE_DIR/$(basename \"$TEST_WS\").command\" >\"$HOME/pane\" 2>&1\n\
             echo $? >>\"$HOME/pane\"\nexit 0"
        )
    } else {
        format!("exec {node}")
    };
    let text = format!(
        "#!/bin/sh\nif [ \"$1 $2\" = \"{call}\" ]; then\n{script}\nfi\n\
         if [ \"$1 $2\" = \"terminal create\" ]; then\n{create}\nfi\nexec {node}\n"
    );
    executable(t.tools.join("orca"), text);
}

pub(super) fn plain(t: &World) {
    during(t, "none", ":", false);
}

pub(super) fn state(t: &World) -> Value {
    read(t.config(&t.ws).join("state.json"))
}

pub(super) fn number(t: &World) -> String {
    state(t)["sheet"]["number"].as_str().unwrap().into()
}

/// The hash of the text that the worker got. It ends with the standing orders of the planet.
fn delivered(t: &World) -> String {
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let text = text(t.state.join(format!("{name}.md")));
    assert!(text.contains(t.kickoff), "{text}");
    sha256(text.trim_end().as_bytes())
}

pub(super) fn restart(t: &World, more: &[&str]) -> Value {
    let _ = fs::remove_file(t.state.join("live"));
    let reply = t.launch(&[&TOOL[..], &["--redispatch"], more].concat());
    assert_eq!(reply["ok"], true, "{reply}");
    reply
}

fn update(t: &World, mark: &str) -> String {
    fs::remove_file(t.home.join(".local/share/slop/current")).unwrap();
    let program = format!("#!/bin/sh\n# {mark}\nexec \"$TEST_SLOP\" \"$@\"\n");
    release(&t.home, program.as_bytes(), true)
}

#[test]
fn the_sheet_is_complete_before_the_terminal_opens() {
    let mut t = world("slopmeister-sheet");
    t.kickoff = "Mode: freeform\n\nCheck it with password=made-up-secret.";
    during(
        &t,
        "terminal create",
        "cp \"$(git -C \"$TEST_WS\" rev-parse --absolute-git-dir)/slopmeister-config/state.json\" \"$HOME/seen\"",
        false,
    );
    let reply = t.launch(&TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    let seen = read(t.home.join("seen"));
    for key in [
        "task", "plot", "worktree", "tool", "release", "files", "grants",
    ] {
        assert!(!seen[key].is_null(), "{key} {seen}");
    }
    let sheet = &seen["sheet"];
    assert!(slop_core::api::validate::is_uuid_lower(
        sheet["number"].as_str().unwrap()
    ));
    assert_eq!(
        sheet,
        &json!({
            "number": sheet["number"],
            "kickoff_sha256": delivered(&t),
            "worker": {"tool":"codex","model":"fixture-model","effort":sheet["worker"]["effort"],"tier":"default"},
        })
    );
    // A confirmation changes nothing in it, and no command says more than before.
    assert_eq!(state(&t)["sheet"], *sheet);
    assert!(
        !reply
            .to_string()
            .contains(sheet["number"].as_str().unwrap())
    );
    let config = t.config(&t.ws);
    assert!(!text(config.join("state.json")).contains("made-up-secret"));
    for (file, mode) in [(config.join("state.json"), 0o600), (config, 0o700)] {
        let found = file.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(found, mode, "{file:?}");
    }
}

#[test]
fn a_worker_keeps_its_number_until_it_is_removed() {
    let fail = "TEST_ORCA_ADD_FAIL";
    let mut t = world("slopmeister-number");
    let second = t.target("companion");
    let args = [&TOOL[..], &["--repository", path(&second)]].concat();
    t.env.insert(fail, "1".into());
    t.launch(&args);
    let first = number(&t);
    // The repeat is stopped too, after it deleted the saved state of the first try.
    let real = t.cmd(&t.home, "sh").args(["-c", "command -v git"]).output();
    let real = String::from_utf8(real.unwrap().stdout).unwrap();
    let git = format!(
        "#!/bin/sh\ncase \"$*\" in *\"worktree add\"*) kill -9 $PPID; exit 1;; esac\nexec {} \"$@\"\n",
        real.trim()
    );
    executable(t.tools.join("git"), git);
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let command = ["launch", path(&t.repo), "slopmeister", name];
    let killed = run_with_input(t.cmd(&t.home, SLOP).args(command).args(&args), t.kickoff);
    assert_eq!(killed.status.code(), None, "{killed:?}");
    assert!(!t.ws.exists());
    fs::remove_file(t.tools.join("git")).unwrap();
    t.env.remove(fail);
    let reply = t.launch(&args);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(number(&t), first);
    let companion = t.config(&t.ws.join(".slopmeister-repos/companion"));
    let companion = companion.join("state.json");
    assert_eq!(read(&companion)["sheet"], json!({"number": first}));

    // A restart renews the rest of the sheet, and an older release left the whole sheet in a companion.
    let mut row = read(&companion);
    row["sheet"] = state(&t)["sheet"].clone();
    put(&companion, row.to_string());
    t.kickoff = "Mode: freeform\n\nGo on.";
    restart(&t, &[]);
    assert_eq!(number(&t), first);
    assert_eq!(state(&t)["sheet"]["kickoff_sha256"], delivered(&t));
    assert_eq!(read(&companion)["sheet"], json!({"number": first}));
    update(&t, "next");
    restart(&t, &["--upgrade"]);
    t.ok(&t.home, &[&command[..], &["--reload"]].concat());
    assert_eq!(number(&t), first);
    t.env.insert("TEST_MODEL", "other-model".into());
    fs::remove_file(t.state.join("live")).unwrap();
    let repin = ["--tool", "codex", "--model", "other-model"];
    let reply = t.launch(&[&repin[..], &["--redispatch", "--repin"]].concat());
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(number(&t), first);
    assert_eq!(state(&t)["sheet"]["worker"]["model"], "other-model");
    t.env.remove("TEST_MODEL");

    fs::remove_file(t.state.join("live")).unwrap();
    t.ok(&t.home, &["workspace", "remove", path(&t.ws)]);
    t.git(&t.repo, &["branch", "-D", name]);
    let reply = t.launch(&TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_ne!(number(&t), first);
}

#[test]
fn two_computers_never_make_the_same_number() {
    let worlds = [world("slopmeister-both"), world("slopmeister-both")];
    let numbers = std::thread::scope(|s| {
        let starts = worlds.each_ref().map(|t| {
            s.spawn(|| {
                let reply = t.launch(&TOOL);
                assert_eq!(reply["ok"], true, "{reply}");
                number(t)
            })
        });
        starts.map(|start| start.join().unwrap())
    });
    assert_ne!(numbers[0], numbers[1]);
    // The fixed bits of a random number. The other 122 come from the system.
    for number in numbers {
        assert_eq!(&number[14..15], "4", "{number}");
        assert!("89ab".contains(&number[19..20]), "{number}");
    }
}

/// The way out after a changed rule. The refused start leaves nothing that blocks a new worker.
fn another(mut t: World) {
    let name = format!("{}-again", t.ws.file_name().unwrap().to_str().unwrap());
    t.ws = t.repo.join(".worktrees").join(&name);
    t.env.insert("TEST_WS", path(&t.ws).into());
    let _ = fs::remove_file(t.state.join("live"));
    let reply = t.launch(&TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
}

/// Each change comes after the sheet and before the terminal. The next start goes on after it.
#[test]
fn a_change_between_the_sheet_and_the_start_is_refused() {
    let config =
        "state=$(git -C \"$TEST_WS\" rev-parse --absolute-git-dir)/slopmeister-config/state.json";
    let edit = |from: &str, to: &str| {
        format!(
            "{config}; cp \"$state\" \"$HOME/kept\"; sed 's/{from}/{to}/' \"$HOME/kept\" >\"$state\""
        )
    };
    let rule = "echo more >>\"$TEST_WS/AGENTS.md\"";
    let program = "file=$(echo \"$HOME\"/.local/share/slop/releases/*/slop); cp -p \"$file\" \"$HOME/kept\"; echo '#' >>\"$file\"";
    for (script, words, back) in [
        (rule.to_owned(), "a rule changed", ""),
        (OFF.to_owned(), "the switch for the notes changed", ""),
        (
            edit("\"commit\":\"allow\"", "\"commit\":\"deny\""),
            "a right changed",
            "",
        ),
        (
            edit("\"repository_add\":true", "\"repository_add\":false"),
            "a right changed",
            "",
        ),
        (
            edit("\"tool\":\"codex\",\"u", "\"tool\":\"claude\",\"u"),
            "the agent or its model changed",
            "",
        ),
        (
            edit("\"release\":\"[0-9a-f]*\"", "\"release\":\"0\""),
            "the Ikarus release changed",
            "",
        ),
        (
            edit(
                "\"kickoff_sha256\":\"[0-9a-f]*\"",
                "\"kickoff_sha256\":\"0\"",
            ),
            "the kickoff changed",
            "state.json",
        ),
        (
            edit("\"model\":\"fixture-model\"", "\"model\":\"other\""),
            "the agent or its model changed",
            "state.json",
        ),
        (program.to_owned(), "the Ikarus release changed", "slop"),
    ] {
        let t = world("slopmeister-change");
        let id = fs::read_link(t.home.join(".local/share/slop/current")).unwrap();
        during(&t, "repo add", &script, false);
        let refused = t.launch(&TOOL);
        let error = refused["error"].as_str().unwrap_or_default();
        for part in [
            words,
            "Ikarus starts no worker then",
            "no terminal started",
            if back.is_empty() {
                "--tool codex --model fixture-model < <kickoff-file>"
            } else {
                "--redispatch"
            },
        ] {
            assert!(error.contains(part), "{part} {refused}");
        }
        assert!(!t.state.join("live").exists(), "{words}");
        for file in ["pending.json", "issue.json"] {
            assert!(!t.config(&t.ws).join(file).exists(), "{words} {file}");
        }
        plain(&t);
        // A restart refuses these, also later, so the message named a new worker.
        if back.is_empty() {
            another(t);
            continue;
        }
        let first = number(&t);
        let to = match back {
            "slop" => t.home.join(".local/share/slop").join(id).join(back),
            _ => t.config(&t.ws).join(back),
        };
        fs::copy(t.home.join("kept"), to).unwrap();
        restart(&t, &[]);
        assert_eq!(number(&t), first, "{words}");
    }
}

#[test]
fn a_changed_rule_of_a_companion_is_refused() {
    let t = world("slopmeister-member");
    let second = t.target("companion");
    let script = "echo more >>\"$TEST_WS/.slopmeister-repos/companion/AGENTS.md\"";
    during(&t, "repo add", script, false);
    let refused = t.launch(&[&TOOL[..], &["--repository", path(&second)]].concat());
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(
        error.contains("a rule changed") && error.contains("Go on with ikarus launch"),
        "{refused}"
    );
    assert!(!t.state.join("live").exists());
    plain(&t);
    another(t);
}

/// The tab can open late. What changed by then starts no agent program either.
#[test]
fn the_pane_refuses_what_changed_after_the_terminal_opened() {
    let rule = "echo more >>\"$TEST_WS/AGENTS.md\"";
    let edit = |file: &str, change: &str| {
        format!(
            "file=$(git -C \"$TEST_WS\" rev-parse --absolute-git-dir)/slopmeister-config/{file}; cp \"$file\" \"$HOME/kept\"; sed '{change}' \"$HOME/kept\" >\"$file\""
        )
    };
    let model = edit(
        "state.json",
        "s/\"model\":\"fixture-model\"/\"model\":\"other\"/",
    );
    let right = edit("state.json", "s/\"commit\":\"allow\"/\"commit\":\"deny\"/");
    let release = edit(
        "state.json",
        "s/\"release\":\"[0-9a-f]*\"/\"release\":\"0\"/",
    );
    let record = edit("pending.json", "s/^.//");
    let partial = edit("pending.json", "s/\"sheet\":\"[0-9a-f]*\",//");
    // The pane asks Orca for its tabs while it sets up the inbox.
    let inbox = "[ ! -e \"$HOME/pane\" ] || echo more >>\"$TEST_WS/AGENTS.md\"";
    let program = "chmod a-x \"$HOME\"/.local/share/slop/releases/*/slop";
    let kickoff = "echo more >>\"$PLOT_SESSION_STATE_DIR/slopmeister-pane.md\"";
    for (script, words, way) in [
        (rule, "a rule changed", "Go on with ikarus launch"),
        (
            OFF,
            "the switch for the notes changed",
            "Go on with ikarus launch",
        ),
        (kickoff, "the kickoff changed", "--redispatch"),
        (&model, "the agent or its model changed", "--redispatch"),
        (&right, "a right changed", "Go on with ikarus launch"),
        (
            &release,
            "the Ikarus release changed",
            "Go on with ikarus launch",
        ),
        (&partial, "the record of this start", "--redispatch"),
        (inbox, "a rule changed", "Go on with ikarus launch"),
        // Without the record or the program nobody can look, and the launcher does not know why.
        (&record, "the record of this start", "--confirm"),
        (program, "the check could not run", "--confirm"),
    ] {
        let t = world("slopmeister-pane");
        let call = ["terminal create", "terminal list"][usize::from(script == inbox)];
        during(&t, call, script, true);
        let refused = t.launch(&TOOL);
        let error = refused["error"].as_str().unwrap_or_default();
        let known = way != "--confirm";
        assert!(
            error.contains(if known { words } else { "delivery unconfirmed" })
                && error.contains(way),
            "{refused}"
        );
        let pane = text(t.home.join("pane"));
        assert!(pane.contains(words) && pane.ends_with("\n1\n"), "{pane}");
        let agent = fs::read_to_string(t.home.join("agent")).unwrap_or_default();
        assert!(!agent.contains("Check it."), "{agent}");

        plain(&t);
        if way.starts_with("Go on") {
            another(t);
            continue;
        }
        if !known {
            continue;
        }
        // The launcher closes the tab of the refused start by itself.
        let again = t.launch(&[&TOOL[..], &["--redispatch"]].concat());
        assert_eq!(again["ok"], true, "{again}");
        assert!(text(t.home.join("agent")).contains("Check it."));
    }
}

/// The new worker can take the issue of a start that the pane refused.
#[test]
fn a_refused_start_gives_its_issue_back() {
    let t = world("slopmeister-issue");
    fs::remove_file(t.tools.join("gh")).unwrap();
    executable(t.tools.join("gh"), super::claims::GH);
    let origin = "https://github.com/example/demo.git";
    t.git(&t.repo, &["remote", "add", "origin", origin]);
    let args = [&TOOL[..], &["--issue-id", "17"]].concat();
    let script = "cp -p \"$TEST_WS/AGENTS.md\" \"$HOME/kept\"; echo more >>\"$TEST_WS/AGENTS.md\"";
    during(&t, "terminal create", script, true);
    let refused = t.launch(&args);
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(error.contains("a rule changed"), "{refused}");
    plain(&t);
    let first = t.config(&t.ws).join("issue.json");
    let mut t = t;
    let name = "slopmeister-issue-again";
    t.ws = t.repo.join(".worktrees").join(name);
    t.env.insert("TEST_WS", path(&t.ws).into());
    fs::remove_file(t.state.join("live")).unwrap();
    let reply = t.launch(&args);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(read(t.config(&t.ws).join("issue.json"))["phase"], "claimed");
    assert_eq!(read(&first)["phase"], "released");

    // Once nobody else has the issue and the file is back, the worker of that start takes it again.
    fs::remove_file(t.state.join("live")).unwrap();
    fs::remove_file(t.state.join("claimed")).unwrap();
    fs::remove_file(t.config(&t.ws).join("issue.json")).unwrap();
    t.ws = t.repo.join(".worktrees/slopmeister-issue");
    t.env.insert("TEST_WS", path(&t.ws).into());
    fs::copy(t.home.join("kept"), t.ws.join("AGENTS.md")).unwrap();
    let reply = t.launch(&[&args[..], &["--redispatch"]].concat());
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(read(first)["phase"], "claimed");
}

/// Gives the home of another computer that sends its starts to this one.
fn remote(t: &mut World) -> PathBuf {
    let sender = t.root.join("sender");
    put(sender.join(".ssh/slopmeister-remote.conf"), "Host sample\n");
    let config = t.home.join(".config/slop");
    put(config.join("host"), "sample");
    put(
        config.join("hosts.json"),
        r#"{"agent_hosts":{"hosts":{"sample":{}}}}"#,
    );
    put(
        config.join("config.toml"),
        "[features]\norca=true\ngithub=true\n",
    );
    executable(
        t.home.join(".local/bin/ssh"),
        "#!/bin/sh\nexport HOME=\"$TEST_REMOTE_HOME\"\nexec \"$TEST_SLOP\" remote-stdio\n",
    );
    t.env.insert("TEST_REMOTE_HOME", path(&t.home).into());
    sender
}

/// A refusal on the other computer names a command that goes on there, and gives the issue back.
#[test]
fn a_remote_start_refuses_a_changed_rule_too() {
    let mut t = world("slopmeister-far");
    fs::remove_file(t.tools.join("gh")).unwrap();
    executable(t.tools.join("gh"), super::claims::GH);
    let origin = "https://github.com/example/demo.git";
    t.git(&t.repo, &["remote", "add", "origin", origin]);
    let sender = remote(&mut t);
    during(
        &t,
        "terminal create",
        "echo more >>\"$TEST_WS/AGENTS.md\"",
        true,
    );
    let mut command = t.cmd(&t.home, SLOP);
    command
        .env("HOME", &sender)
        .args(["launch", path(&t.repo), "slopmeister", "slopmeister-far"])
        .args(["--host", "sample", "--issue-id", "17"])
        .args(["--confirm-timeout", "3"])
        .args(TOOL);
    let out = run_with_input(&mut command, t.kickoff);
    let error = String::from_utf8(out.stderr).unwrap();
    for part in [
        "a rule changed",
        "Go on with ikarus launch",
        "--host sample",
        "slopmeister-far-<new-name>",
    ] {
        assert!(error.contains(part), "{part} {error}");
    }
    assert!(!error.contains("--redispatch"), "{error}");
    assert_eq!(
        read(t.config(&t.ws).join("issue.json"))["phase"],
        "released"
    );
}

#[test]
fn a_refused_folder_session_names_another_folder_session() {
    let name = "slopmeister-folder";
    let mut t = world(name);
    t.ws = t.root.join("sessions").join(name);
    t.env.insert("TEST_WS", path(&t.ws).into());
    let script = "echo more >>\"$TEST_WS/AGENTS.md\"";
    during(&t, "terminal create", script, true);
    let args = ["launch", "slopmeister", name, "--directory"];
    let args = [&args[..], &TOOL, &["--confirm-timeout", "3"]].concat();
    let refused = t.reply(&t.home, &args);
    let error = refused["error"].as_str().unwrap_or_default();
    let next = format!("Go on with ikarus launch slopmeister {name}-<new-name> --directory");
    assert!(
        error.contains("a rule changed") && error.contains(&next),
        "{refused}"
    );
}

/// A change after the look of the pane. The worker may run, so nobody else gets its task.
#[test]
fn a_change_after_the_pane_denies_no_worker() {
    let t = world("slopmeister-late");
    fs::remove_file(t.tools.join("gh")).unwrap();
    executable(t.tools.join("gh"), super::claims::GH);
    let origin = "https://github.com/example/demo.git";
    t.git(&t.repo, &["remote", "add", "origin", origin]);
    let agent = "#!/bin/sh\necho \"$*\" >>\"$HOME/agent\"\necho more >>AGENTS.md\necho more >>\"$HOME/late\"\n";
    executable(t.home.join(".local/bin/codex"), agent);
    // The note of an earlier refused try says nothing about this one.
    let note = "dir=$(git -C \"$TEST_WS\" rev-parse --absolute-git-dir)/slopmeister-config; echo '{\"time\":1,\"cause\":\"Ikarus starts no worker then\"}' >\"$dir/refused.json\"; chmod 600 \"$dir/refused.json\"";
    during(&t, "terminal create", note, true);
    let reply = t.launch(&[&TOOL[..], &["--issue-id", "17"]].concat());
    let error = reply["error"].as_str().unwrap_or_default();
    assert!(t.home.join("late").exists(), "{reply}");
    assert!(
        error.contains("delivery unconfirmed") && error.contains("--confirm"),
        "{reply}"
    );
    assert!(!error.contains("starts no worker"), "{reply}");
    assert_eq!(read(t.config(&t.ws).join("issue.json"))["phase"], "pending");
}

/// The worker runs already, so a look at it says what it said before and stops nothing.
#[test]
fn a_confirmation_refuses_a_changed_kickoff_as_before() {
    let t = world("slopmeister-look");
    let reply = t.launch(&TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    let file = t.state.join("slopmeister-look.md");
    put(&file, format!("{}\nmore", text(&file)));
    let refused = t.launch(&["--confirm"]);
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(
        error.starts_with("kickoff changed;") && !error.contains("starts no worker"),
        "{refused}"
    );
    assert!(t.state.join("live").exists());
}

/// The pane looks at nothing else, so a failed inbox still gives the notice of before.
#[test]
fn a_worker_without_a_current_sheet_starts_as_before() {
    let t = world("slopmeister-before");
    let reply = t.launch(&TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    let config = t.config(&t.ws);
    let (state_file, pending) = (config.join("state.json"), config.join("pending.json"));
    let first = number(&t);
    // An older release restarted the worker with another kickoff. It kept the sheet and named none.
    let mut row = read(&pending);
    row.as_object_mut().unwrap().remove("sheet");
    put(&pending, row.to_string());
    let mut row = read(&state_file);
    row["sheet"]["kickoff_sha256"] = json!("0");
    row["sheet"]["worker"]["model"] = json!("older");
    put(&state_file, row.to_string());
    let confirm = t.launch(&["--confirm"]);
    assert_eq!(confirm["ok"], true, "{confirm}");
    let command = t.state.join("slopmeister-before.command");
    // Its start command does not ask for the look.
    let asks = text(&command);
    assert!(asks.contains("PLOT_SESSION_SHEET=1 "), "{asks}");
    executable(command.clone(), asks.replace("PLOT_SESSION_SHEET=1 ", ""));
    let run = |t: &World| {
        let mut cmd = t.cmd(&t.ws, path(&command));
        let out = cmd.env("ORCA_TERMINAL_HANDLE", "term_other").output();
        out.unwrap()
    };
    let out = run(&t);
    assert!(out.status.success(), "{out:?}");
    assert!(
        text(t.home.join("agent")).contains("Launcher notice"),
        "{out:?}"
    );
    restart(&t, &[]);
    assert_eq!(number(&t), first);
    assert_eq!(state(&t)["sheet"]["worker"]["model"], "fixture-model");

    // A worker from before this part has no sheet at all. Its next restart makes one.
    let mut row = read(&state_file);
    row.as_object_mut().unwrap().remove("sheet");
    put(&state_file, row.to_string());
    let mut row = read(&pending);
    row.as_object_mut().unwrap().remove("sheet");
    put(&pending, row.to_string());
    let confirm = t.launch(&["--confirm"]);
    assert_eq!(confirm["ok"], true, "{confirm}");
    assert!(state(&t)["sheet"].is_null());
    restart(&t, &[]);
    assert_ne!(number(&t), first);
}

#[test]
fn an_update_during_a_start_refuses_nothing() {
    let t = world("slopmeister-update");
    let data = t.home.join(".local/share/slop");
    let next = release(
        &t.home,
        b"#!/bin/sh\n# next\nexec \"$TEST_SLOP\" \"$@\"\n",
        false,
    );
    let script = format!("ln -sfn releases/{next} '{}'", path(&data.join("current")));
    during(&t, "repo add", &script, true);
    let started = t.launch(&TOOL);
    // The tab ran the worker, which leaves no transcript in this test.
    let error = started["error"].as_str().unwrap_or_default();
    assert!(error.contains("delivery unconfirmed"), "{started}");
    assert!(text(t.home.join("agent")).contains("Check it."));
    assert_ne!(state(&t)["release"], json!(next));
    plain(&t);
    restart(&t, &[]);
    assert_ne!(state(&t)["release"], json!(next));
    restart(&t, &["--upgrade"]);
    assert_eq!(state(&t)["release"], json!(next));
}

/// A worker that started and ended.
fn first(t: &World, tool: &[&str]) {
    let first = t.launch(tool);
    assert_eq!(first["ok"], true, "{first}");
    fs::remove_file(t.state.join("live")).unwrap();
}

/// The tab of each kind of worker runs its real start command, and the tool gets the kickoff.
#[test]
fn every_kind_of_worker_passes_the_look_in_its_pane() {
    let kinds = [
        "worker", "restart", "resume", "folder", "slot", "proof", "remote",
    ];
    for kind in kinds {
        let name = "slopmeister-kind";
        let mut t = world(name);
        let repo = path(&t.repo).to_owned();
        let mut args = vec!["launch", &repo, "slopmeister", name];
        let mut home = t.home.clone();
        let mut tool = TOOL;
        let session;
        match kind {
            "folder" => {
                args = vec!["launch", "slopmeister", name, "--directory"];
                t.ws = t.root.join("sessions").join(name);
                t.env.insert("TEST_WS", path(&t.ws).into());
            }
            "slot" => {
                args.splice(..1, ["slot", "up"]);
                let slots = path(&t.home.join("slots")).to_owned();
                t.env.insert("SLOT_STATE_DIR", slots);
                let ports = format!("max = 2\n[slots.ports]\nAPP_PORT = {}", free_ports());
                let plot = ".config/slop/overlay/plots/slopmeister/plot.toml";
                put(t.home.join(plot), PLOT.replace("none = true", &ports));
            }
            "restart" => {
                first(&t, &TOOL);
                args.push("--redispatch");
            }
            "resume" => {
                // Only Claude goes on with a session, after the hook of an account switch stopped it.
                tool[1] = "claude";
                t.env.insert("TEST_TOOL", "claude".into());
                private_dir(&t.root.join("claude/projects"));
                let agent = "#!/bin/sh\n[ \"$1\" = agents ] && echo '[]' && exit\necho \"$*\" >>\"$HOME/agent\"\n";
                executable(t.tools.join("claude"), agent);
                first(&t, &tool);
                let ws = sha256(t.ws.as_os_str().as_encoded_bytes());
                let file = t.home.join(format!(".local/state/slop/launch/{ws}.json"));
                session = read(&file)["session_id"].as_str().unwrap().to_owned();
                let stop = json!({"version":1,"workspace":t.ws,"session_id":session,"task":name});
                put(file.with_extension("stopped"), stop.to_string());
                args.extend(["--redispatch", "--resume", &session]);
            }
            "proof" => {
                first(&t, &TOOL);
                t.env.insert("TEST_OWNER", path(&t.ws).into());
                args[3] = "slopmeister-kind-proof";
                args.extend(["--proof-for", name]);
                t.ws = t.repo.join(".worktrees").join(args[3]);
                t.env.insert("TEST_WS", path(&t.ws).into());
            }
            "remote" => {
                home = remote(&mut t);
                args.extend(["--host", "sample"]);
            }
            _ => (),
        }
        let _ = fs::remove_file(t.home.join("agent"));
        during(&t, "none", ":", true);
        args.extend(["--confirm-timeout", "3"]);
        let mut cmd = t.cmd(&t.home, SLOP);
        cmd.env("HOME", home).args(&args).args(tool);
        let out = run_with_input(&mut cmd, t.kickoff);
        let error = String::from_utf8(out.stderr).unwrap();
        // The stand-in leaves no transcript.
        assert!(error.contains("delivery unconfirmed"), "{kind} {error}");
        let pane = text(t.home.join("pane"));
        assert!(pane.ends_with("0\n"), "{kind} {pane}");
        let agent = text(t.home.join("agent"));
        let order = if kind == "resume" {
            "Resume the interrupted session"
        } else {
            "Check it."
        };
        assert!(agent.contains(order), "{kind} {agent}");
        let file = t.ws.file_name().unwrap().to_str().unwrap();
        let command = text(t.state.join(format!("{file}.command")));
        assert!(command.contains("PLOT_SESSION_SHEET=1 "), "{kind}");
    }
}

/// Somebody runs the saved start command of a confirmed worker by hand.
#[test]
fn a_saved_start_command_runs_again_until_something_changed() {
    let t = world("slopmeister-rerun");
    let reply = t.launch(&TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    let command = t.state.join("slopmeister-rerun.command");
    let run = || {
        let _ = fs::remove_file(t.home.join("agent"));
        let mut cmd = t.cmd(&t.ws, path(&command));
        let out = cmd.env("ORCA_TERMINAL_HANDLE", "term_fixture").output();
        let error = String::from_utf8(out.unwrap().stderr).unwrap();
        (t.home.join("agent").exists(), error)
    };
    let (started, error) = run();
    assert!(started, "{error}");

    // A restart that stopped early can leave another manager in the state.
    let file = t.config(&t.ws).join("state.json");
    let before = text(&file);
    let mut row = read(&file);
    row["manager_run"] = json!("bot:other");
    put(&file, row.to_string());
    let (started, error) = run();
    assert!(!started && error.contains("the manager changed"), "{error}");
    put(&file, before);

    // A reload gives the worker other rules, and only a restart writes a command for them.
    let plot = t
        .home
        .join(".config/slop/overlay/plots/slopmeister/plot.md");
    put(plot, "Another rule.\n");
    let repo = path(&t.repo);
    let reload = [
        "launch",
        repo,
        "slopmeister",
        "slopmeister-rerun",
        "--reload",
    ];
    t.ok(&t.home, &reload);
    let (started, error) = run();
    assert!(!started && error.contains("a rule changed"), "{error}");
    restart(&t, &[]);
    let (started, error) = run();
    assert!(started, "{error}");
}
