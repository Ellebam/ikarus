//! A launch can end at any moment after Orca opened its tab. That tab still belongs to somebody.
use super::{
    sheet::{TOOL, during, number, plain, restart, world},
    *,
};
use std::time::{Duration, Instant};

/// A start whose launcher ends right after Orca opened the tab, before it gets the handle. The tab takes its first
/// step after this time.
fn cut(t: &World, wait: &str) {
    cut_with(t, wait, &TOOL);
}

fn cut_with(t: &World, wait: &str, args: &[&str]) {
    let node = "node \"$TEST_ORCA\" \"$@\"";
    let text = format!(
        "#!/bin/sh\nif [ \"$1 $2\" = \"terminal create\" ]; then\n\
         : >\"$PLOT_SESSION_STATE_DIR/live\"\nkill -9 $PPID\nsleep {wait}\n{node} >\"$HOME/pane\" 2>&1\n\
         echo ended >>\"$HOME/pane\"\nexit\nfi\nexec {node}\n"
    );
    executable(t.tools.join("orca"), text);
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let command = ["launch", path(&t.repo), "slopmeister", name];
    let out = run_with_input(t.cmd(&t.home, SLOP).args(command).args(args), t.kickoff);
    assert_eq!(out.status.code(), None, "{out:?}");
    plain(t);
}

/// Waits for the end of the tab that `cut` opened.
fn tab(t: &World) {
    let start = Instant::now();
    let ended = || fs::read_to_string(t.home.join("pane")).is_ok_and(|s| s.ends_with("ended\n"));
    while !ended() {
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn handle(t: &World) -> String {
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    text(t.state.join(format!("{name}.orca"))).trim().to_owned()
}

fn calls(t: &World, call: &str) -> usize {
    let calls = text(t.state.join("calls"));
    calls.lines().filter(|line| *line == call).count()
}

fn goes_on(wait: &str, way: &str) {
    let t = world("slopmeister-cut");
    cut(&t, wait);
    if wait == "0" {
        tab(&t);
    }
    let first = number(&t);
    let reply = t.launch(&[&TOOL[..], &[way]].concat());
    assert_eq!(reply["ok"], true, "{wait} {way} {reply}");
    assert_eq!(number(&t), first, "{wait} {way}");
    tab(&t);
    // A restart closes the tab that it finds. A confirmation keeps it.
    let tabs = 1 + usize::from(way == "--redispatch");
    assert_eq!(calls(&t, "terminal create"), tabs, "{wait} {way}");
    assert_eq!(calls(&t, "terminal close"), tabs - 1, "{wait} {way}");
    let pending = read(t.config(&t.ws).join("pending.json"));
    assert_eq!(pending["terminal"], handle(&t), "{wait} {way}");
    restart(&t, &[]);
}

#[test]
fn a_launch_cut_after_the_tab_goes_on_with_one_worker() {
    std::thread::scope(|s| {
        for wait in ["0", "2"] {
            for way in ["--confirm", "--redispatch"] {
                s.spawn(move || goes_on(wait, way));
            }
        }
    });
}

/// Runs the saved start command of the worker in this terminal. The answer is what it said and whether an agent ran.
fn rerun(t: &World, terminal: &str) -> (bool, String) {
    let _ = fs::remove_file(t.home.join("agent"));
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let mut cmd = t.cmd(&t.ws, path(&t.state.join(format!("{name}.command"))));
    let out = cmd.env("ORCA_TERMINAL_HANDLE", terminal).output().unwrap();
    let error = String::from_utf8(out.stderr).unwrap();
    (t.home.join("agent").exists(), error)
}

#[test]
fn a_foreign_tab_and_an_old_command_take_nothing_over() {
    let t = world("slopmeister-foreign");
    cut(&t, "0");
    tab(&t);
    let own = handle(&t);
    // The start has its tab already, also before the launcher knows that.
    let (ran, error) = rerun(&t, "term_other");
    assert!(
        !ran && error.contains("another tab has this start"),
        "{error}"
    );
    assert_eq!(handle(&t), own);
    for handle in ["", "no terminal"] {
        let (ran, error) = rerun(&t, handle);
        assert!(!ran && error.contains("has no handle"), "{error}");
    }
    let reply = t.launch(&["--confirm"]);
    assert_eq!(reply["ok"], true, "{reply}");

    // With a known terminal it runs again as before, and the record stays. Without one a tab takes the start only when
    // the sheet is the one of the start.
    rerun(&t, "term_other");
    assert_eq!(handle(&t), own);
    let record = t.state.join("slopmeister-foreign.orca");
    let pending = t.config(&t.ws).join("pending.json");
    let saved = read(&pending);
    for (key, value, taken) in [
        ("sheet", json!("0"), false),
        ("app", Value::Null, false),
        ("workspace", saved["workspace"].clone(), true),
    ] {
        let mut row = saved.clone();
        row["terminal"] = Value::Null;
        row[key] = value;
        put(&pending, row.to_string());
        let _ = fs::remove_file(&record);
        rerun(&t, "term_other");
        assert_eq!(record.exists(), taken, "{key}");
    }
}

#[test]
fn a_tab_that_cannot_save_its_handle_starts_no_agent() {
    let t = world("slopmeister-full");
    let lock = "chmod 500 \"$PLOT_SESSION_STATE_DIR\"";
    during(&t, "none", ":", true);
    let text = text(t.tools.join("orca"));
    executable(
        t.tools.join("orca"),
        text.replace(
            "\nORCA_TERMINAL_HANDLE",
            &format!("\n{lock}\nORCA_TERMINAL_HANDLE"),
        ),
    );
    let reply = t.launch(&TOOL);
    fs::set_permissions(&t.state, fs::Permissions::from_mode(0o700)).unwrap();
    let pane = fs::read_to_string(t.home.join("pane")).unwrap();
    assert!(
        pane.contains("cannot save the terminal record") && pane.contains("starts no worker"),
        "{pane}"
    );
    assert!(pane.ends_with("\n1\n"), "{pane}");
    assert!(
        !fs::read_to_string(t.home.join("agent"))
            .unwrap_or_default()
            .contains("Check it.")
    );
    assert!(
        reply["error"]
            .as_str()
            .unwrap()
            .contains("cannot save the terminal record"),
        "{reply}"
    );
    plain(&t);
    fs::remove_file(t.state.join("live")).unwrap();
    restart(&t, &[]);
}

/// Orca opens the tab of a cut start only when the next start opens its own. The first one that asks has the start.
#[test]
fn a_late_tab_and_the_tab_of_the_next_start_give_one_worker() {
    let mut t = world("slopmeister-late-tab");
    t.env.insert("TEST_KILL", "repo add".into());
    let name = [
        "launch",
        path(&t.repo),
        "slopmeister",
        "slopmeister-late-tab",
    ];
    run_with_input(t.cmd(&t.home, SLOP).args(name).args(TOOL), t.kickoff);
    t.env.remove("TEST_KILL");
    let orca = r#"#!/bin/sh
node() { command node "$TEST_ORCA" "$@"; }
case "$1 $2" in
"terminal create")
    TEST_TAB=term_late node "$@" >/dev/null
    ORCA_TERMINAL_HANDLE=term_next "$PLOT_SESSION_STATE_DIR/slopmeister-late-tab.command" >"$HOME/pane" 2>&1
    echo '{"ok":true,"result":{"terminal":{"handle":"term_next"}}}' ;;
"terminal close")
    echo "$*" >>"$HOME/closed"
    echo '{"ok":true,"result":{"close":{"handle":"term_next","ptyKilled":true}}}' ;;
*) node "$@" ;;
esac
"#;
    executable(t.tools.join("orca"), orca);
    let reply = t.launch(&[&TOOL[..], &["--redispatch"]].concat());
    assert_eq!(reply["result"]["terminal"], "term_late", "{reply}");
    assert!(text(t.home.join("pane")).contains("another tab has this start"));
    assert_eq!(
        text(t.home.join("closed")),
        "terminal close --terminal term_next --json\n"
    );
    let agent = text(t.home.join("agent"));
    assert_eq!(agent.matches("Check it.").count(), 1, "{agent}");
    assert_eq!(handle(&t), "term_late");
    plain(&t);
    let confirm = t.launch(&["--confirm"]);
    assert_eq!(confirm["ok"], true, "{confirm}");
}

/// Orca lists the tab of a cut start only after some looks.
#[test]
fn a_tab_that_the_list_shows_late_is_found_before_another_opens() {
    let t = world("slopmeister-unlisted");
    cut(&t, "0");
    tab(&t);
    let list = "echo x >>\"$HOME/looks\"; if [ $(wc -l <\"$HOME/looks\") -lt 5 ]; then\n\
                echo '{\"ok\":true,\"result\":{\"truncated\":false,\"terminals\":[]}}'; exit; fi";
    during(&t, "terminal list", list, false);
    // No agent process is there yet.
    let lsof = text(t.tools.join("lsof"));
    let young = "[ $(wc -l <\"$HOME/looks\" 2>/dev/null || echo 9) -ge 5 ] || exit 0";
    executable(
        t.tools.join("lsof"),
        lsof.replacen("#!/bin/sh", &format!("#!/bin/sh\n{young}"), 1),
    );
    restart_open(&t);
    assert_eq!(calls(&t, "terminal close"), 1);
    assert_eq!(calls(&t, "terminal create"), 2);
}

fn restart_open(t: &World) {
    let reply = t.launch(&[&TOOL[..], &["--redispatch"]].concat());
    assert_eq!(reply["ok"], true, "{reply}");
}

fn github(t: &World) {
    fs::remove_file(t.tools.join("gh")).unwrap();
    executable(t.tools.join("gh"), super::claims::GH);
    let origin = "https://github.com/example/demo.git";
    t.git(&t.repo, &["remote", "add", "origin", origin]);
}

/// A start is cut, its repeat is cut too, and the issue is closed by then. The next start still goes on once.
#[test]
fn a_restart_cut_twice_after_its_issue_closed_goes_on_with_one_worker() {
    let t = world("slopmeister-twice");
    github(&t);
    let issue = [&TOOL[..], &["--issue-id", "17"]].concat();
    let again = [&TOOL[..], &["--redispatch"]].concat();
    let reply = t.launch(&issue);
    assert_eq!(reply["ok"], true, "{reply}");
    let first = number(&t);
    put(t.state.join("closed"), "");
    for _ in 0..2 {
        let _ = fs::remove_file(t.home.join("pane"));
        cut_with(&t, "0", &again);
        tab(&t);
    }
    restart_open(&t);
    assert_eq!(number(&t), first);
    assert_eq!(calls(&t, "terminal create"), 4);
    assert_eq!(calls(&t, "terminal close"), 3);
    assert_eq!(read(t.config(&t.ws).join("issue.json"))["phase"], "claimed");
}

/// Another computer took the issue between the check and the delivery. Only this refusal ends the new worker.
#[test]
fn a_start_that_lost_its_issue_to_another_computer_ends_its_worker() {
    let t = world("slopmeister-lost");
    github(&t);
    let issue = [&TOOL[..], &["--issue-id", "17"]].concat();
    let other = "echo claimed >\"$PLOT_SESSION_STATE_DIR/claimed\"";
    during(&t, "terminal create", other, false);
    let refused = t.launch(&issue);
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(
        error.contains("claim belongs to another worker"),
        "{refused}"
    );
    assert!(
        error.contains("its own worker is stopped") && !error.contains("--confirm"),
        "{refused}"
    );
    assert!(!t.state.join("live").exists());
    assert_eq!(calls(&t, "terminal close"), 1);
    // The label of the other computer stays, and this workspace holds the issue no longer.
    assert!(t.state.join("claimed").exists());
    let receipt = t.config(&t.ws).join("issue.json");
    assert_eq!(read(&receipt)["phase"], "released");
    plain(&t);
    let again = [&issue[..], &["--redispatch"]].concat();
    let refused = t.launch(&again);
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("already claimed"),
        "{refused}"
    );
    fs::remove_file(t.state.join("claimed")).unwrap();
    let reply = t.launch(&again);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(read(&receipt)["phase"], "claimed");
}

/// Any other trouble with the claim leaves the delivered worker running.
#[test]
fn a_worker_stays_when_only_github_fails_after_the_delivery() {
    let t = world("slopmeister-stays");
    github(&t);
    during(
        &t,
        "terminal create",
        "mv \"$(dirname \"$0\")/gh\" \"$HOME/gh\"; ln -s /usr/bin/false \"$(dirname \"$0\")/gh\"",
        false,
    );
    let refused = t.launch(&[&TOOL[..], &["--issue-id", "17"]].concat());
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(error.contains("--confirm"), "{refused}");
    assert!(t.state.join("live").exists());
    assert_eq!(calls(&t, "terminal close"), 0);
}

fn abandon(t: &World) -> Value {
    put(t.ws.join("handoff.md"), "Done.");
    let handoff = path(&t.ws.join("handoff.md")).to_owned();
    t.launch(&["--abandon", "--handoff", &handoff])
}

/// A start of an issue whose tab did not run yet, and that the app does not list yet.
fn on_its_way(name: &str) -> World {
    let t = world(name);
    github(&t);
    during(&t, "terminal create", "kill -9 $PPID; exit", false);
    let command = [
        "launch",
        path(&t.repo),
        "slopmeister",
        name,
        "--issue-id",
        "17",
    ];
    let out = run_with_input(t.cmd(&t.home, SLOP).args(command).args(TOOL), t.kickoff);
    assert_eq!(out.status.code(), None, "{out:?}");
    plain(&t);
    t
}

/// The issue is free only when no tab of the start can begin any more.
#[test]
fn a_tab_of_an_abandoned_start_starts_no_agent() {
    let phase = |t: &World| read(t.config(&t.ws).join("issue.json"))["phase"].clone();
    // The tab comes after the end of the command.
    let t = on_its_way("slopmeister-left");
    let reply = abandon(&t);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(phase(&t), "released");
    let (ran, error) = rerun(&t, "term_late");
    assert!(!ran && error.contains("record of this start"), "{error}");
    restart_open(&t);

    // The tab read the record before and sees the end only in its last look.
    let t = on_its_way("slopmeister-read");
    put(t.ws.join("handoff.md"), "Done.");
    let script = format!(
        "#!/bin/sh\nif [ ! -e \"$HOME/once\" ]; then\n: >\"$HOME/once\"\nrm -f \"$PLOT_SESSION_STATE_DIR\"/*.orca\n\
         env -u ORCA_TERMINAL_HANDLE \"$TEST_SLOP\" --json launch '{}' slopmeister slopmeister-read --abandon \
         --handoff \"$TEST_WS/handoff.md\" >\"$HOME/left\" 2>&1 </dev/null\nfi\nexec node \"$TEST_ORCA\" \"$@\"\n",
        path(&t.repo)
    );
    executable(t.tools.join("orca"), script);
    let (ran, error) = rerun(&t, "term_late");
    let left = text(t.home.join("left"));
    assert!(left.contains("\"abandoned\":true"), "{left}");
    assert!(!ran && error.contains("record of this start"), "{error}");
    assert_eq!(phase(&t), "released");

    // A tab that runs its agent already keeps the issue.
    let t = world("slopmeister-runs");
    github(&t);
    cut_with(&t, "0", &[&TOOL[..], &["--issue-id", "17"]].concat());
    tab(&t);
    let reply = abandon(&t);
    assert!(
        reply["error"]
            .as_str()
            .unwrap()
            .contains("unverified occupant"),
        "{reply}"
    );
    assert_eq!(phase(&t), "pending");
    restart_open(&t);
}

/// The next start comes before the tab of the cut one, and nothing shows yet that a tab is on its way.
#[test]
fn a_restart_waits_for_a_tab_that_nobody_sees_yet() {
    let t = world("slopmeister-unseen");
    let node = "node \"$TEST_ORCA\" \"$@\"";
    let late = format!(
        "kill -9 $PPID; sleep 4; {node} >\"$HOME/pane\" 2>&1; echo ended >>\"$HOME/pane\"; exit"
    );
    during(&t, "terminal create", &late, false);
    let name = ["launch", path(&t.repo), "slopmeister", "slopmeister-unseen"];
    let out = run_with_input(t.cmd(&t.home, SLOP).args(name).args(TOOL), t.kickoff);
    assert_eq!(out.status.code(), None, "{out:?}");
    plain(&t);
    restart_open(&t);
    tab(&t);
    assert_eq!(calls(&t, "terminal create"), 2);
    assert_eq!(calls(&t, "terminal close"), 1);
}
