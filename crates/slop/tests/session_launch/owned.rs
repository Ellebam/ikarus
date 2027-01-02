//! A launch can end at any moment after Orca opened its tab. That tab still belongs to somebody.
use super::{
    sheet::{TOOL, during, number, plain, restart, world},
    *,
};
use std::{
    os::unix::fs::OpenOptionsExt,
    time::{Duration, Instant},
};

/// The next start looks at the list of tabs this many times before the late tab takes its first step.
const LOOKS: &str = r#"looks() { grep -c '^terminal list' "$PLOT_SESSION_STATE_DIR/calls"; }
n=0
while [ $(($(looks) - first)) -lt $wait ] && [ $n -lt 200 ]; do n=$((n + 1)); sleep 0.1; done"#;

/// Runs the tab in a process group of its own, so that `CLOSE` can end all of it, and then ends the launcher.
const GROUP: &str = "const tab = require('child_process').spawn(process.argv[1], process.argv.slice(2), \
    {detached: true, stdio: 'inherit'}); require('fs').writeFileSync(process.env.HOME + '/tab', '' + tab.pid); \
    process.kill(+process.env.LAUNCHER, 'SIGKILL')";

/// Orca ends the processes of a tab that it closes.
const CLOSE: &str = r#"[ ! -s "$HOME/tab" ] || kill -9 "-$(cat "$HOME/tab")""#;

/// What Orca does when the launcher ends right after the order for a tab. The tab takes its first step after this many
/// looks of the next start.
fn late(t: &World, wait: &str) -> String {
    let tab = t.tools.join("tab");
    let step = "exec node \"$TEST_ORCA\" \"$@\"";
    executable(&tab, format!("#!/bin/sh\nwait={wait}\n{LOOKS}\n{step}\n"));
    format!(
        "export LAUNCHER=$PPID first=$(grep -c '^terminal list' \"$PLOT_SESSION_STATE_DIR/calls\")\n\
         node -e \"{GROUP}\" '{}' \"$@\" >\"$HOME/pane\" 2>&1\n\
         rm -f \"$HOME/tab\"\necho ended >>\"$HOME/pane\"\nexit",
        path(&tab)
    )
}

/// A start waits this long for the tab of a cut one. A busy computer can need more for the first step of that tab.
const WAIT: Duration = Duration::from_secs(10);

/// The launcher ended just now. A busy computer otherwise uses up the time in which its tab can still come.
fn just_now(t: &World) -> Instant {
    let since = Instant::now();
    let file = t.config(&t.ws).join("pending.json");
    let mut start = read(&file);
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_millis();
    start["time"] = json!(now as u64);
    put(&file, start.to_string());
    since
}

/// A start whose launcher ends right after Orca opened the tab, before it gets the handle. The tab takes its first
/// step after this many looks of the next start.
fn cut(t: &World, wait: &str) -> Instant {
    cut_with(t, wait, &TOOL)
}

fn cut_with(t: &World, wait: &str, args: &[&str]) -> Instant {
    let listed = ": >\"$PLOT_SESSION_STATE_DIR/live\"";
    let script = format!("{listed}\n{}", late(t, wait));
    during(t, "terminal create", &script, false);
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let command = ["launch", path(&t.repo), "slopmeister", name];
    let out = run_with_input(t.cmd(&t.home, SLOP).args(command).args(args), t.kickoff);
    assert_eq!(out.status.code(), None, "{out:?}");
    let since = just_now(t);
    during(t, "terminal close", CLOSE, false);
    since
}

/// Waits for the end of the tab that `cut` opened.
fn tab(t: &World) {
    let start = Instant::now();
    let ended = || fs::read_to_string(t.home.join("pane")).is_ok_and(|s| s.ends_with("ended\n"));
    while !ended() {
        assert!(start.elapsed() < Duration::from_secs(120));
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

/// The next start after a cut one. Only after its whole wait it may refuse, and then it opens and closes nothing and names
/// the way out. When the tab has ended, the same command goes on.
fn after_cut(t: &World, since: Instant, way: &str) -> Value {
    let args = [&TOOL[..], &[way]].concat();
    let reply = patient(t, &args);
    if reply["ok"] == true || since.elapsed() < WAIT {
        return reply;
    }
    let why = reply["error"].as_str().unwrap();
    assert!(
        why.contains("unowned terminal") && why.contains("then repeat this command"),
        "{why}"
    );
    tab(t);
    assert_eq!(
        (calls(t, "terminal create"), calls(t, "terminal close")),
        (1, 0),
        "{way}"
    );
    patient(t, &args)
}

/// A restart found the tab of the cut start and closed it before it opened its own. Only after its whole wait it may open
/// its own without that.
fn found(t: &World, since: Instant) {
    assert_eq!(calls(t, "terminal create"), 2);
    let closed = calls(t, "terminal close");
    assert!(
        closed == 1 || closed == 0 && since.elapsed() >= WAIT,
        "{closed}"
    );
}

fn goes_on(wait: &str, way: &str) {
    let t = world("slopmeister-cut");
    let since = cut(&t, wait);
    if wait == "0" {
        tab(&t);
    }
    let first = number(&t);
    let reply = after_cut(&t, since, way);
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
        for wait in ["0", "1"] {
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

    // Also with a known terminal only the tab of the start runs it, and the record stays. Without one a tab takes the
    // start only when the sheet is the one of the start.
    let (ran, error) = rerun(&t, "term_other");
    assert!(
        !ran && error.contains("another tab has this start") && error.contains("--redispatch"),
        "{error}"
    );
    let (ran, error) = rerun(&t, &own);
    assert!(ran, "{error}");
    assert_eq!(handle(&t), own);
    let record = t.state.join("slopmeister-foreign.orca");
    let pending = t.config(&t.ws).join("pending.json");
    let saved = read(&pending);
    // Outside a tab of the app it starts nothing then either, unless an older release made the start.
    for (app, runs) in [(saved["app"].clone(), false), (Value::Null, true)] {
        let mut row = saved.clone();
        row["app"] = app;
        put(&pending, row.to_string());
        for handle in ["", "no terminal"] {
            let (ran, error) = rerun(&t, handle);
            assert_eq!(ran, runs, "{error}");
            assert_eq!(error.contains("has no handle"), !runs, "{error}");
            assert_eq!(error.contains("--redispatch"), !runs, "{error}");
        }
    }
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
    let since = just_now(&t);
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
    found(&t, since);
}

/// `World::launch` waits three seconds for the worker. A tab that comes late can need more on a busy computer.
fn patient(t: &World, args: &[&str]) -> Value {
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let base = ["launch", path(&t.repo), "slopmeister", name];
    t.reply(&t.home, &[&base[..], args].concat())
}

fn restart_open(t: &World) {
    let reply = patient(t, &[&TOOL[..], &["--redispatch"]].concat());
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

/// A worker has its kickoff for a while, and the label of another one comes during a later `--confirm`. Only the call that
/// started a worker ends it, so this one goes on, and both named ways out work once the label is gone.
#[test]
fn a_later_confirm_never_ends_a_worker_that_lost_its_issue() {
    for way in ["--confirm", "--abandon"] {
        let t = world("slopmeister-later");
        github(&t);
        let gh = t.tools.join("gh");
        during(
            &t,
            "terminal create",
            "mv \"$(dirname \"$0\")/gh\" \"$HOME/gh\"; ln -s /usr/bin/false \"$(dirname \"$0\")/gh\"",
            false,
        );
        let issue = [&TOOL[..], &["--issue-id", "17"]].concat();
        let refused = t.launch(&issue);
        let first = refused["error"].as_str().unwrap_or_default();
        assert!(first.contains("--confirm"), "{refused}");
        // The first look at the issue finds no label, and every later one finds it.
        fs::remove_file(&gh).unwrap();
        let look = "\"$HOME/gh\" \"$@\" || exit\ncase \"$*\" in *issues/17*) echo claimed >\"$PLOT_SESSION_STATE_DIR/claimed\" ;; esac\n";
        executable(&gh, format!("#!/bin/sh\n{look}"));
        plain(&t);
        let again = [&issue[..], &["--confirm"]].concat();
        let refused = t.launch(&again);
        let error = refused["error"].as_str().unwrap_or_default();
        for part in [
            "claim belongs to another worker. This worker goes on",
            "--abandon",
            "--confirm",
        ] {
            assert!(error.contains(part), "{refused}");
        }
        fs::rename(t.home.join("gh"), &gh).unwrap();
        // While the other label is there, both refuse and end nothing.
        for refused in [t.launch(&again), abandon(&t)] {
            assert_eq!(refused["ok"], false, "{refused}");
        }
        assert!(t.state.join("live").exists());
        assert_eq!(calls(&t, "terminal close"), 0);
        let receipt = t.config(&t.ws).join("issue.json");
        assert_eq!(read(&receipt)["phase"], "pending");
        assert!(t.state.join("claimed").exists());

        fs::remove_file(t.state.join("claimed")).unwrap();
        let (reply, phase, closed) = if way == "--confirm" {
            (t.launch(&again), "claimed", 0)
        } else {
            (abandon(&t), "released", 1)
        };
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(read(&receipt)["phase"], phase);
        assert_eq!(calls(&t, "terminal close"), closed);
    }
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
    during(&t, "terminal create", &late(&t, "2"), false);
    let name = ["launch", path(&t.repo), "slopmeister", "slopmeister-unseen"];
    let out = run_with_input(t.cmd(&t.home, SLOP).args(name).args(TOOL), t.kickoff);
    assert_eq!(out.status.code(), None, "{out:?}");
    let since = just_now(&t);
    during(&t, "terminal close", CLOSE, false);
    let reply = after_cut(&t, since, "--redispatch");
    assert_eq!(reply["ok"], true, "{reply}");
    tab(&t);
    found(&t, since);
}

/// Notes the command that each new tab gets.
const NOTE: &str =
    "(while [ $# -gt 0 ]; do [ \"$1\" != --command ] || echo \"$2\" >>\"$HOME/tabs\"; shift; done)";

/// Two restarts of one worker at the same moment. The second one waits for its turn or is refused before it opens a
/// tab, so two tabs never get the same word.
#[test]
fn two_starts_at_the_same_moment_never_get_the_same_word() {
    let t = world("slopmeister-pair");
    let reply = patient(&t, &TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    during(&t, "terminal create", NOTE, false);
    let again = [&TOOL[..], &["--redispatch"]].concat();
    let replies = std::thread::scope(|s| {
        [(); 2]
            .map(|()| s.spawn(|| patient(&t, &again)))
            .map(|run| run.join().unwrap())
    });
    let (went, refused): (Vec<_>, Vec<_>) = replies.iter().partition(|r| r["ok"] == true);
    for reply in refused {
        let error = reply["error"].as_str().unwrap();
        assert!(error.contains("launch busy"), "{reply}");
    }
    assert!(!went.is_empty(), "{replies:?}");
    restart_open(&t);
    let tabs = text(t.home.join("tabs"));
    let mut tabs: Vec<&str> = tabs.lines().collect();
    assert_eq!(tabs.len(), went.len() + 1, "{replies:?}");
    let started = read(t.config(&t.ws).join("pending.json"))["time"].to_string();
    assert!(
        tabs.last().unwrap().ends_with(&format!(" {started}")),
        "{tabs:?}"
    );
    tabs.dedup();
    assert_eq!(tabs.len(), went.len() + 1);
    assert_eq!(calls(&t, "terminal create"), tabs.len() + 1);
    assert_eq!(calls(&t, "terminal close"), tabs.len());
}

/// An older release opened this tab. Its command names no word and its record no app, so the tab goes on as before.
#[test]
fn a_tab_of_an_older_release_goes_on_without_a_word() {
    let t = world("slopmeister-wordless");
    let reply = patient(&t, &TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    let command = t.state.join("slopmeister-wordless.command");
    let now = text(&command);
    let word = "PLOT_SESSION_START=\"${1-}\" ";
    assert!(now.contains(word), "{now}");
    executable(command, now.replace(word, ""));
    let pending = t.config(&t.ws).join("pending.json");
    let mut row = read(&pending);
    row.as_object_mut().unwrap().remove("app");
    put(&pending, row.to_string());
    let own = handle(&t);
    for terminal in ["term_again", ""] {
        let (ran, error) = rerun(&t, terminal);
        assert!(ran, "{error}");
    }
    assert_eq!(handle(&t), own);
    restart_open(&t);
    assert_eq!(opened(&t), "Orca");
}

fn opened(t: &World) -> Value {
    read(t.config(&t.ws).join("pending.json"))["app"].clone()
}

/// The tab of a cut start opens when the next start has its own for a while. A tab that its app opens again has another
/// handle and is still the right one.
#[test]
fn a_tab_that_comes_after_the_next_start_starts_no_agent() {
    let mut t = world("slopmeister-older");
    t.env.insert("TEST_PANE", "tab:leaf".into());
    let agent = "#!/bin/sh\necho \"$*\" >>\"$HOME/agent\"\nenv >>\"$HOME/agent\"\n";
    executable(t.home.join(".local/bin/codex"), agent);
    let note = NOTE;
    let cut = format!("{note}\nkill -9 $PPID; exit");
    during(&t, "terminal create", &cut, false);
    let name = ["launch", path(&t.repo), "slopmeister", "slopmeister-older"];
    let out = run_with_input(t.cmd(&t.home, SLOP).args(name).args(TOOL), t.kickoff);
    assert_eq!(out.status.code(), None, "{out:?}");
    during(&t, "terminal create", note, false);
    restart_open(&t);
    let tabs = text(t.home.join("tabs"));
    let tabs: Vec<&str> = tabs.lines().collect();
    assert_eq!(tabs.len(), 2);
    let open = |tab: &str, handle: &str| {
        let _ = fs::remove_file(t.home.join("agent"));
        let mut cmd = t.cmd(&t.ws, "/bin/sh");
        let cmd = cmd.args(["-c", tab]).env("ORCA_TERMINAL_HANDLE", handle);
        let error = String::from_utf8(cmd.output().unwrap().stderr).unwrap();
        (t.home.join("agent").exists(), error)
    };
    let (own, run) = (handle(&t), t.state.join("slopmeister-older.run"));
    let inbox = fs::read(&run).ok();
    let (ran, error) = open(tabs[0], "term_late");
    assert!(!ran && error.contains("an older start"), "{error}");
    assert_eq!((handle(&t), fs::read(&run).ok()), (own, inbox));
    // The app lists the new handle in the pane of the old one.
    put(t.state.join("live"), r#"{"handle":"term_again"}"#);
    let (ran, error) = open(tabs[1], "term_again");
    assert!(ran, "{error}");
    // The agent sees neither the two words nor their names.
    let seen = text(t.home.join("agent"));
    assert!(seen.contains("Check it.") && seen.contains("PATH="));
    let names = ["PLOT_SESSION_START", "PLOT_SESSION_TIME"];
    for word in tabs[1].rsplitn(3, ' ').take(2).chain(names) {
        assert!(!seen.contains(word), "{word} {seen}");
    }

    // It also leaves a start alone that waits for its own tab.
    let pending = t.config(&t.ws).join("pending.json");
    let (saved, record) = (text(&pending), t.state.join("slopmeister-older.orca"));
    let mut row = read(&pending);
    row["terminal"] = Value::Null;
    put(&pending, row.to_string());
    fs::remove_file(&record).unwrap();
    let (ran, error) = open(tabs[0], "term_late");
    assert!(!ran && !record.exists(), "{error}");
    put(&pending, saved);

    // The next start comes while the tab is between its first and its last look. Its launcher hears nothing of it.
    let next = format!(
        "sed 's/\"time\":[0-9]*/\"time\":1/' '{0}' >\"$HOME/next\"; cat \"$HOME/next\" >'{0}'",
        path(&pending)
    );
    during(&t, "terminal list", &next, false);
    let (ran, error) = open(tabs[1], "term_again");
    assert!(!ran && error.contains("an older start"), "{error}");
    assert!(!t.config(&t.ws).join("refused.json").exists());
}

/// A finished worker and the command of its tab.
fn finished(name: &str) -> (World, String) {
    let mut t = world(name);
    t.env.insert("TEST_PANE", "tab:leaf".into());
    during(&t, "terminal create", NOTE, false);
    let reply = t.launch(&TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    plain(&t);
    let tab = text(t.home.join("tabs")).trim().to_owned();
    (t, tab)
}

/// Another start writes its record.
fn next_start(t: &World) -> String {
    let pending = t.config(&t.ws).join("pending.json");
    format!(
        "sed 's/\"time\":[0-9]*/\"time\":1/' '{0}' >\"$HOME/next\"; cat \"$HOME/next\" >'{0}'",
        path(&pending)
    )
}

/// Opens the tab again and again and runs `script` one step later each time. The tab asks Git before each look at a
/// record, so each call of Git is a step. No agent may start in any of them.
/// The answer is how many there were, and whether the tab starts its agent when nothing comes in between.
fn at_each_step(t: &World, tab: &str, handle: &str, script: &str) -> (usize, bool) {
    at_each_step_then(t, tab, handle, script, |_| ())
}

/// `then` comes after each step.
fn at_each_step_then(
    t: &World,
    tab: &str,
    handle: &str,
    script: &str,
    then: impl Fn(usize),
) -> (usize, bool) {
    let mut find = t.cmd(&t.ws, "/bin/sh");
    let real = find.args(["-c", "command -v git"]).output().unwrap().stdout;
    let real = String::from_utf8(real).unwrap();
    let (git, steps) = (t.tools.join("git"), t.home.join("steps"));
    let pending = t.config(&t.ws).join("pending.json");
    let saved = text(&pending);
    let mut step = 0;
    loop {
        step += 1;
        for file in ["steps", "agent"] {
            put(t.home.join(file), "");
        }
        let text = format!(
            "#!/bin/sh\necho >>\"$HOME/steps\"\nif [ $(grep -c '' \"$HOME/steps\") -eq {step} ]; then\n{script}\nfi\n\
             exec {} \"$@\"\n",
            real.trim()
        );
        executable(&git, text);
        let mut cmd = t.cmd(&t.ws, "/bin/sh");
        let cmd = cmd.args(["-c", tab]).env("ORCA_TERMINAL_HANDLE", handle);
        let error = String::from_utf8(cmd.output().unwrap().stderr).unwrap();
        fs::remove_file(&git).unwrap();
        put(&pending, &saved);
        let agent = fs::read_to_string(t.home.join("agent")).unwrap();
        if fs::read(&steps).unwrap().len() < step {
            return (step - 1, !agent.is_empty());
        }
        assert_eq!(agent, "", "step {step} {error}");
        then(step);
    }
}

/// The next start comes at any step of a tab, also at the last one. A new record is never the one of this tab.
#[test]
fn a_tab_starts_no_agent_when_the_next_start_comes_at_any_step() {
    let (t, tab) = finished("slopmeister-steps");
    let (steps, runs) = at_each_step(&t, &tab, "term_fixture", &next_start(&t));
    assert!(steps > 10 && runs, "{steps} {runs}");
}

/// A look that fails once says nothing about the start, so a tab without a handle still starts no agent.
#[test]
fn a_tab_without_a_handle_starts_no_agent_when_a_look_fails() {
    let (t, tab) = finished("slopmeister-look");
    let (steps, runs) = at_each_step(&t, &tab, "", "exit 1");
    assert!(steps > 1 && !runs, "{steps} {runs}");
}

/// The app answers slowly, and the next start comes in the meantime. The inbox then belongs to that one.
#[test]
fn a_tab_leaves_the_inbox_alone_when_the_next_start_comes() {
    let (t, tab) = finished("slopmeister-slow");
    let pending = t.config(&t.ws).join("pending.json");
    let saved = text(&pending);
    let run = t.state.join("slopmeister-slow.run");
    let all = [
        "terminal list",
        "orchestration run-current",
        "orchestration run-create",
    ];
    for (i, call) in all.iter().enumerate() {
        let _ = fs::remove_file(&run);
        put(t.state.join("calls"), "");
        during(&t, call, &next_start(&t), false);
        let mut cmd = t.cmd(&t.ws, "/bin/sh");
        let cmd = cmd
            .args(["-c", &tab])
            .env("ORCA_TERMINAL_HANDLE", "term_fixture");
        let error = String::from_utf8(cmd.output().unwrap().stderr).unwrap();
        assert!(error.contains("an older start"), "{call} {error}");
        assert!(!run.exists(), "{call}");
        let asked = text(t.state.join("calls"));
        assert_eq!(asked.lines().collect::<Vec<_>>(), all[..=i], "{call}");
        put(&pending, &saved);
    }
}

/// An app that keeps its inboxes as the real one does: each has one owner, and a new owner replaces the old one. The
/// tab of the next start is `term_next`. `first` comes before each answer and `after` once an inbox changed.
fn inboxes(t: &World, first: &str, after: &str) {
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let text = format!(
        r#"#!/bin/sh
node() {{ command node "$TEST_ORCA" "$@"; }}
reply() {{ echo "{{\"ok\":true,\"result\":$1}}"; }}
run() {{ reply "{{\"run\":{{\"id\":\"$1\",\"objective\":\"{name}\",\"coordinator_handle\":\"$2\",\"legacy\":0}}}}"; }}
mkdir -p "$HOME/runs"
{first}
case "$1 $2" in
"orchestration run-current") handle=$4; id=$(cd "$HOME/runs" && grep -lx "$handle" * 2>/dev/null) ;;
"orchestration run-use") handle=$6; id=$4; echo "$handle" >"$HOME/runs/$id" ;;
"orchestration run-create") handle=$4; id=run_of_$handle; echo "$handle" >"$HOME/runs/$id" ;;
"terminal create") TEST_TAB=term_next node "$@"; exit ;;
*) node "$@"; exit ;;
esac
{after}
if [ -n "$id" ]; then run "$id" "$handle"; else reply '{{"run":null}}'; fi
"#
    );
    executable(t.tools.join("orca"), text);
}

/// A finished worker whose agents note their tab, and the command of its tab.
fn noted(name: &str) -> (World, String) {
    let (t, tab) = finished(name);
    let agent = "#!/bin/sh\necho \"$ORCA_TERMINAL_HANDLE\" >>\"$HOME/agents\"\n";
    executable(t.home.join(".local/bin/codex"), agent);
    (t, tab)
}

/// Exactly one agent ran, in the tab of the next start, and the inbox of the worker belongs to that tab.
fn only_the_next_one(t: &World, case: &str) {
    assert_eq!(text(t.home.join("agents")), "term_next\n", "{case}");
    assert_eq!(handle(t), "term_next", "{case}");
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let run = text(t.state.join(format!("{name}.run")));
    let owner = text(t.home.join("runs").join(run.trim()));
    assert_eq!(owner, "term_next\n", "{case}");
}

/// The next start looked at the tabs already when the old one opens again. The old tab is past its last look and its
/// agent comes a moment later. The app shows that tab only to itself by then.
#[test]
fn a_next_start_right_after_the_last_look_of_a_tab_gives_one_worker() {
    let (t, tab) = noted("slopmeister-last-look");
    put(t.home.join("tab"), &tab);
    // Between the last look and the agent there is only this program.
    let env = "#!/bin/sh\ncase \"$OLD $1\" in\n\"1 SLOPMEISTER_SESSION_WORKSPACE=\"*)\n\
               echo $$ >\"$HOME/pid\"\nn=0\n\
               while [ ! -e \"$HOME/go\" ] && [ $n -lt 600 ]; do n=$((n + 1)); sleep 0.1; done ;;\nesac\n\
               exec /usr/bin/env \"$@\"\n";
    executable(t.tools.join("env"), env);
    let first = r#"case "${OLD-} $1 $2" in
"1 terminal list")
    reply "{\"truncated\":false,\"terminals\":[{\"handle\":\"term_fixture\",\"worktreePath\":\"$TEST_WS\"}]}"; exit ;;
" terminal close")
    echo "$4" >>"$HOME/closed"
    if [ -e "$HOME/pid" ]; then
        kill -9 "$(cat "$HOME/pid")"
        reply "{\"close\":{\"handle\":\"$4\",\"ptyKilled\":true}}"; exit
    fi ;;
" terminal list")
    if [ -e "$HOME/closed" ] && mkdir "$HOME/once" 2>/dev/null; then
        (cd "$TEST_WS" && OLD=1 ORCA_TERMINAL_HANDLE=term_fixture /bin/sh "$HOME/tab" >"$HOME/old" 2>&1
         echo ended >>"$HOME/old") >/dev/null 2>&1 &
        n=0
        while [ ! -e "$HOME/pid" ] && ! grep -qs ended "$HOME/old" && [ $n -lt 300 ]; do n=$((n + 1)); sleep 0.1; done
    fi ;;
esac"#;
    inboxes(&t, first, "");
    restart_open(&t);
    assert!(t.home.join("pid").exists(), "{}", text(t.home.join("old")));
    put(t.home.join("go"), "");
    let start = Instant::now();
    while !text(t.home.join("old")).ends_with("ended\n") {
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
    }
    only_the_next_one(&t, "last look");
    assert_eq!(
        text(t.home.join("closed")),
        "term_fixture\nterm_fixture\n",
        "the next start closes the old tab once more"
    );
}

/// The next start comes and ends while the app still answers the old tab about its inbox. The clock was set back, so
/// both starts have the same time. The old tab writes nothing any more, also not over the reason of a newer refusal.
#[test]
fn a_next_start_during_the_answer_about_the_inbox_gives_one_worker() {
    std::thread::scope(|s| {
        for (i, call) in ["run-current", "run-use", "run-create"].iter().enumerate() {
            s.spawn(move || {
                let (t, tab) = noted(&format!("slopmeister-answer-{i}"));
                let name = t.ws.file_name().unwrap().to_str().unwrap().to_owned();
                let pending = t.config(&t.ws).join("pending.json");
                let refused = t.config(&t.ws).join("refused.json");
                let run = t.state.join(format!("{name}.run"));
                if *call == "run-create" {
                    fs::remove_file(&run).unwrap();
                }
                let time = read(&pending)["time"].to_string();
                let next = format!(
                    r#"if [ "${{OLD-}} $2" = "1 {call}" ]; then
    printf 'Mode: freeform\n\nCheck it.\n' | env -u OLD -u ORCA_TERMINAL_HANDLE "$TEST_SLOP" --json launch '{repo}' \
        slopmeister {name} --tool codex --model fixture-model --redispatch >"$HOME/next" 2>&1
    sed 's/"time":[0-9]*/"time":{time}/' '{pending}' >"$HOME/same"; cat "$HOME/same" >'{pending}'
    echo '{{"cause":"newer"}}' >'{refused}'
    mkdir "$HOME/then"; cp '{pending}' '{refused}' "$PLOT_SESSION_STATE_DIR/{name}.run" \
        "$PLOT_SESSION_STATE_DIR/{name}.orca" "$HOME/then"
fi"#,
                    repo = path(&t.repo),
                    pending = path(&pending),
                    refused = path(&refused),
                );
                inboxes(&t, "", &next);
                let mut cmd = t.cmd(&t.ws, "/bin/sh");
                let cmd = cmd.args(["-c", &tab]).env("OLD", "1");
                let out = cmd.env("ORCA_TERMINAL_HANDLE", "term_fixture").output();
                let error = String::from_utf8(out.unwrap().stderr).unwrap();
                let next = text(t.home.join("next"));
                assert!(next.contains("\"confirmed\":true"), "{call} {next}");
                only_the_next_one(&t, call);
                assert!(error.contains("an older start"), "{call} {error}");
                for file in [&pending, &refused, &run, &run.with_extension("orca")] {
                    let then = t.home.join("then").join(file.file_name().unwrap());
                    assert_eq!(text(file), text(then), "{call} {file:?}");
                }
            });
        }
    });
}

/// A program of a test that ends with it, also when the test fails.
struct Ends(std::process::Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn sleeper(input: Stdio) -> Ends {
    let mut cmd = Command::new("sleep");
    let cmd = cmd.arg("60").stdin(input).stdout(Stdio::null());
    Ends(cmd.stderr(Stdio::null()).spawn().unwrap())
}

/// A process that holds the record of this start until it ends. Others can share its lock, but nobody gets it alone.
fn holder(t: &World) -> Ends {
    let lock = t.config(&t.ws).join("pending.lock");
    let mut file = fs::File::options();
    let file = file.create(true).truncate(false).write(true).mode(0o600);
    let held = file.open(lock).unwrap();
    held.try_lock_shared().unwrap();
    sleeper(held.into())
}

fn record(t: &World) -> Value {
    read(t.config(&t.ws).join("pending.json"))
}

/// Writes these keys into the record of the last start.
fn rewrite(t: &World, keys: &[(&str, Value)]) {
    let mut row = record(t);
    for (key, value) in keys {
        row[key] = value.clone();
    }
    put(t.config(&t.ws).join("pending.json"), row.to_string());
}

/// After a crash the app opens the tab again with a new handle in its old pane. Only that tab runs the worker again, and
/// only once the old handle is gone or its agent has ended.
#[test]
fn a_tab_that_the_app_opens_again_runs_its_own_worker() {
    let (mut t, _) = finished("slopmeister-reopened");
    assert_eq!(record(&t)["pane"], "tab:leaf");
    let live = t.state.join("live");
    let refused = |t: &World, cause: &str| {
        let (ran, error) = rerun(t, "term_new");
        assert!(!ran && error.contains(cause), "{cause} {error}");
        let way = format!(
            "run ikarus launch {} slopmeister slopmeister-reopened --redispatch --tool codex < ",
            path(&t.repo)
        );
        assert!(error.contains(&way), "{cause} {error}");
        assert_eq!(handle(t), "term_fixture", "{cause}");
        assert_eq!(record(t)["terminal"], "term_fixture", "{cause}");
    };
    // The app lists this tab elsewhere, or not at all.
    put(&live, r#"{"handle":"term_new","leafId":"other"}"#);
    refused(&t, "another tab has this start");
    put(&live, "");
    refused(&t, "another tab has this start");
    // The app is off.
    let orca = text(t.tools.join("orca"));
    executable(t.tools.join("orca"), "#!/bin/sh\nexit 1\n");
    refused(&t, "nobody knows whether another tab has this start");
    // The old handle is still there, and nothing says that its agent has ended.
    let rows = ["term_new", "term_fixture"]
        .map(|h| json!({"handle":h,"worktreePath":t.ws,"tabId":"tab","leafId":"leaf"}));
    let list = json!({"ok":true,"result":{"truncated":false,"terminals":rows}});
    executable(
        t.tools.join("orca"),
        orca.replacen(
            "\n",
            &format!("\nif [ \"$1 $2\" = \"terminal list\" ]; then echo '{list}'; exit; fi\n"),
            1,
        ),
    );
    let begun = record(&t)["begun"].clone();
    rewrite(&t, &[("begun", Value::Null)]);
    refused(&t, "another tab has this start");
    // The app shows only a part of its tabs, so the old one can be among the rest.
    // Without a clear word that the list is complete it counts as a part too.
    let full = text(t.tools.join("orca"));
    for part in [
        json!({"truncated":true,"terminals":[rows[0]]}),
        json!({"terminals":[rows[0]]}),
    ] {
        let part = json!({"ok":true,"result":part});
        let cut = full.replace(&list.to_string(), &part.to_string());
        executable(t.tools.join("orca"), cut);
        refused(&t, "nobody knows whether another tab has this start");
    }
    executable(t.tools.join("orca"), full);
    rewrite(&t, &[("begun", begun)]);
    let (ran, error) = rerun(&t, "term_new");
    assert!(ran, "{error}");
    rewrite(&t, &[("terminal", json!("term_fixture"))]);
    put(t.state.join("slopmeister-reopened.orca"), "term_fixture");

    // The old handle is gone. Right after a crash the app does not answer, and then its list lacks the new one for a moment.
    executable(
        t.tools.join("orca"),
        orca.replacen(
            "\n",
            "\nif [ \"$1 $2\" = \"terminal list\" ]; then echo >>\"$HOME/looks\"; \
             n=$(grep -c '' \"$HOME/looks\"); [ $n -gt 1 ] || exit 1; if [ $n -lt 4 ]; then echo \
             '{\"ok\":true,\"result\":{\"truncated\":false,\"terminals\":[{\"handle\":\"term_other\"}]}}'; \
             exit; fi; fi\n",
            1,
        ),
    );
    put(&live, r#"{"handle":"term_new"}"#);
    rewrite(&t, &[("begun", Value::Null)]);
    let (ran, error) = rerun(&t, "term_new");
    assert!(ran, "{error}");
    assert_eq!(handle(&t), "term_new");
    assert_eq!(record(&t)["terminal"], "term_new");

    // A restart finds the tab with its next handle too, and the worker keeps its inbox.
    let run = t.state.join("slopmeister-reopened.run");
    put(&run, "run_kept\n");
    put(&live, r#"{"handle":"term_third"}"#);
    t.env.insert("TEST_SILENT", "1".into());
    let reply = t.launch(&[&TOOL[..], &["--redispatch"]].concat());
    assert!(!reply.to_string().contains("unowned"), "{reply}");
    assert_eq!(calls(&t, "terminal close"), 1);
    assert_eq!(text(&run), "run_kept\n");
}

/// The app loses a tab that still waits for its inbox, and a new tab in the same pane takes the start over. The old tab
/// then reaches its last step first. Only the new one may begin, because the record names it by now.
#[test]
fn a_tab_that_lost_its_start_while_it_waited_starts_no_agent() {
    std::thread::scope(|s| {
        for known in [true, false] {
            s.spawn(move || {
                let (t, tab) = noted(&format!("slopmeister-lost-{known}"));
                put(t.home.join("tab"), tab);
                if !known {
                    rewrite(&t, &[("terminal", Value::Null)]);
                }
                let first = r#"wait_for() { n=0; while [ ! -e "$1" ] && [ $n -lt 300 ]; do n=$((n + 1)); sleep 0.1; done; }
case "${TAB-} $1 $2" in
"old orchestration run-current")
    echo '{"handle":"term_new"}' >"$PLOT_SESSION_STATE_DIR/live"
    (TAB=new ORCA_TERMINAL_HANDLE=term_new /bin/sh "$HOME/tab" >"$HOME/new" 2>&1; : >"$HOME/end") >/dev/null 2>&1 &
    wait_for "$HOME/took" ;;
"new orchestration run-current") : >"$HOME/took"; wait_for "$HOME/go" ;;
esac"#;
                inboxes(&t, first, "");
                let mut cmd = t.cmd(&t.ws, "/bin/sh");
                cmd.args([path(&t.home.join("tab"))]).env("TAB", "old");
                let out = cmd.env("ORCA_TERMINAL_HANDLE", "term_fixture").output();
                put(t.home.join("go"), "");
                let start = Instant::now();
                while !t.home.join("end").exists() {
                    assert!(start.elapsed() < Duration::from_secs(40));
                    std::thread::sleep(Duration::from_millis(20));
                }
                let error = String::from_utf8(out.unwrap().stderr).unwrap();
                let agents = text(t.home.join("agents"));
                let new = text(t.home.join("new"));
                assert_eq!(agents, "term_new\n", "{known} {error} {new}");
                assert!(error.contains("another tab has this start"), "{error}");
                assert_eq!(handle(&t), "term_new", "{known}");
                assert_eq!(record(&t)["begun"]["terminal"], "term_new", "{known}");
            });
        }
    });
}

/// The launcher ended before it knew the tab, and then the whole app crashed.
#[test]
fn a_cut_start_goes_on_in_the_tab_that_the_app_opens_again() {
    let mut t = world("slopmeister-crashed");
    t.env.insert("TEST_PANE", "tab:leaf".into());
    cut(&t, "0");
    tab(&t);
    assert_eq!(record(&t)["terminal"], Value::Null);
    put(t.state.join("live"), r#"{"handle":"term_new"}"#);
    let refused = t.launch(&["--confirm"]);
    assert!(refused.to_string().contains("mismatch"), "{refused}");
    let (ran, error) = rerun(&t, "term_new");
    assert!(ran, "{error}");
    assert_eq!(handle(&t), "term_new");
    let reply = t.launch(&["--confirm"]);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(record(&t)["terminal"], "term_new");
}

/// A computer gives the number of an ended process to another one. Nobody touches that one.
#[test]
fn a_foreign_process_with_the_number_of_a_worker_lives_on() {
    let (t, tab) = finished("slopmeister-number");
    // A Mac knows only the second in which a process started, so the foreign one starts in a later one.
    std::thread::sleep(Duration::from_millis(1100));
    let mut foreign = sleeper(Stdio::null());
    let born = record(&t)["begun"]["born"].clone();
    assert!(born.is_string());
    let begun = json!({"pid":foreign.0.id(),"born":born,"terminal":"term_foreign"});
    rewrite(&t, &[("begun", begun.clone())]);
    let mut cmd = t.cmd(&t.ws, "/bin/sh");
    let cmd = cmd.args(["-c", &tab]);
    let out = cmd.env("ORCA_TERMINAL_HANDLE", "term_fixture").output();
    assert!(out.unwrap().status.success());
    assert!(t.home.join("agent").exists());
    rewrite(&t, &[("begun", begun)]);
    let close = "echo \"$4\" >>\"$HOME/closed\"";
    during(&t, "terminal close", close, false);
    restart_open(&t);
    assert!(foreign.0.try_wait().unwrap().is_none());
    assert_eq!(text(t.home.join("closed")), "term_fixture\n");
}

/// The tab of a start runs its command a second time beside its living agent, for example inside that agent.
#[test]
fn a_start_with_a_living_agent_starts_no_second_one() {
    let (t, tab) = finished("slopmeister-beside");
    let agent = "#!/bin/sh\necho $$ >>\"$HOME/agents\"\nexec sleep 60 >/dev/null 2>&1\n";
    executable(t.home.join(".local/bin/codex"), agent);
    let run = |terminal: &str| {
        let mut cmd = t.cmd(&t.ws, "/bin/sh");
        cmd.args(["-c", &format!("exec {tab}")]);
        cmd.env("ORCA_TERMINAL_HANDLE", terminal);
        cmd.stderr(Stdio::piped());
        cmd
    };
    let first = Ends(run("term_fixture").spawn().unwrap());
    let start = Instant::now();
    while fs::read_to_string(t.home.join("agents")).is_err() {
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
    }
    let second = run("term_fixture").output().unwrap();
    let saved = record(&t);
    // The app has lost the tab of the living agent and shows a new one in its pane. That one writes nothing.
    put(t.state.join("live"), r#"{"handle":"term_new"}"#);
    let third = run("term_new").output().unwrap();
    assert_eq!(
        (record(&t), handle(&t)),
        (saved.clone(), "term_fixture".into())
    );
    let pid = saved["begun"]["pid"].to_string();
    drop(first);
    for (out, cause) in [
        (second, "runs already"),
        (third, "another tab has this start"),
    ] {
        let error = String::from_utf8(out.stderr).unwrap();
        assert!(error.contains(cause), "{error}");
    }
    assert_eq!(text(t.home.join("agents")), format!("{pid}\n"));
}

/// Whoever holds the record can be killed at any moment. The next start never waits for a dead one.
#[test]
fn a_killed_holder_of_the_record_blocks_no_start() {
    let (t, tab) = finished("slopmeister-holder");
    let (steps, runs) = at_each_step(&t, &tab, "term_fixture", "kill -9 $PPID; exit 1");
    assert!(steps > 10 && runs, "{steps} {runs}");
    let holder = holder(&t);
    let refused = patient(&t, &[&TOOL[..], &["--redispatch"]].concat());
    drop(holder);
    assert!(refused.to_string().contains("is busy"), "{refused}");
    assert_eq!(calls(&t, "terminal create"), 1);
    restart_open(&t);
}

/// The release before gave a tab only the time, and its record has no number. Such a start goes on as it did.
#[test]
fn a_start_of_the_release_before_goes_on_with_its_time_alone() {
    let (t, tab) = finished("slopmeister-before");
    let (command, time) = tab.rsplit_once(' ').unwrap();
    let command = command.rsplit_once(' ').unwrap().0;
    let pending = t.config(&t.ws).join("pending.json");
    let mut row = record(&t);
    for key in ["number", "pane", "begun"] {
        row.as_object_mut().unwrap().remove(key).unwrap();
    }
    put(&pending, row.to_string());
    for (word, runs) in [(time, true), ("1", false)] {
        let _ = fs::remove_file(t.home.join("agent"));
        let mut cmd = t.cmd(&t.ws, "/bin/sh");
        let cmd = cmd.args(["-c", &format!("{command} {word}")]);
        let out = cmd.env("ORCA_TERMINAL_HANDLE", "term_other").output();
        let error = String::from_utf8(out.unwrap().stderr).unwrap();
        assert_eq!(t.home.join("agent").exists(), runs, "{error}");
        assert_eq!(error.contains("an older start"), !runs, "{error}");
        assert_eq!(read(&pending), row);
    }
    assert_eq!(handle(&t), "term_fixture");
    restart_open(&t);
    assert!(record(&t)["number"].is_string());
}

/// Somebody gives the start up at any step of its tab, also between the last look and the note that the worker begins.
#[test]
fn a_tab_starts_no_agent_when_its_start_is_given_up_at_any_step() {
    let (t, tab) = finished("slopmeister-given-up");
    let pending = t.config(&t.ws).join("pending.json");
    let end = format!(
        "sed 's/\"sheet\":\"[0-9a-f]*\"/\"sheet\":null/' '{0}' >\"$HOME/next\"; cat \"$HOME/next\" >'{0}'",
        path(&pending)
    );
    let (steps, runs) = at_each_step(&t, &tab, "term_fixture", &end);
    assert!(steps > 10 && runs, "{steps} {runs}");
}

/// Also the tab of a confirmed start takes nothing once the start was given up, whatever handle it has by then.
#[test]
fn a_finished_start_that_was_given_up_starts_no_agent() {
    let (t, tab) = finished("slopmeister-ended");
    let run = t.state.join("slopmeister-ended.run");
    let reply = abandon(&t);
    assert_eq!(reply["ok"], true, "{reply}");
    let _ = fs::remove_file(&run);
    for terminal in ["term_fixture", "term_new"] {
        put(
            t.state.join("live"),
            json!({"handle": terminal}).to_string(),
        );
        put(t.state.join("calls"), "");
        let _ = fs::remove_file(t.home.join("agent"));
        let mut cmd = t.cmd(&t.ws, "/bin/sh");
        let cmd = cmd.args(["-c", &tab]).env("ORCA_TERMINAL_HANDLE", terminal);
        let error = String::from_utf8(cmd.output().unwrap().stderr).unwrap();
        assert!(!t.home.join("agent").exists(), "{terminal} {error}");
        assert!(error.contains("record of this start"), "{terminal} {error}");
        let asked = text(t.state.join("calls"));
        assert!(!asked.contains("orchestration"), "{terminal} {asked}");
        assert!(!run.exists(), "{terminal}");
    }
    fs::remove_file(t.state.join("live")).unwrap();
    restart_open(&t);
    let (ran, error) = rerun(&t, "term_fixture");
    assert!(ran, "{error}");
}

/// A tab without a readable record says once that no worker starts, and names the command that starts one.
#[test]
fn a_tab_without_its_record_names_the_way_out_once() {
    let (t, _) = finished("slopmeister-way");
    let pending = t.config(&t.ws).join("pending.json");
    for record in [
        Some("{"),
        Some(""),
        Some(r#"{"app":"Orca","sheet":null}"#),
        None,
    ] {
        match record {
            Some(text) => put(&pending, text),
            None => fs::remove_file(&pending).unwrap(),
        }
        let (ran, error) = rerun(&t, "term_fixture");
        let said = error.matches("starts no worker then").count();
        assert!(!ran && said == 1, "{record:?} {error}");
        let way = format!(
            "Run ikarus launch {} slopmeister slopmeister-way --redispatch --tool codex < ",
            path(&t.repo)
        );
        assert!(error.contains(&way), "{record:?} {error}");
    }
    let (ran, error) = {
        put(t.config(&t.ws).join("state.json"), "{");
        rerun(&t, "term_fixture")
    };
    assert!(!ran && error.contains("record of this start"), "{error}");
}

/// A record that holds something else than a start counts as a damaged one, and the worker can still be ended.
#[test]
fn a_record_that_is_no_start_lets_the_worker_be_given_up() {
    let (t, _) = finished("slopmeister-odd");
    for record in ["[]", "\"x\"", "5", "null"] {
        put(t.config(&t.ws).join("pending.json"), record);
        let reply = abandon(&t);
        assert_eq!(reply["ok"], true, "{record} {reply}");
    }
    restart_open(&t);
}

/// The launcher ended too early, so only the record of the start is there. The refusal names the command that reads the
/// receipt, and after it the worker restarts the normal way.
#[test]
fn a_cut_start_is_confirmed_by_the_named_command_and_restarts_normally() {
    let t = world("slopmeister-named");
    let inspect = ["redispatch", "inspect"];
    cut(&t, "0");
    tab(&t);
    let repo = path(&t.repo);
    let way = format!(
        "is not confirmed yet. Run ikarus launch {repo} slopmeister slopmeister-named --confirm"
    );
    let reason = || t.reply(&t.ws, &inspect)["result"]["reason"].to_string();
    let unknown = r#""unknown launch identity""#;
    // Its worker has ended by now, so a restart is the way.
    assert_eq!(reason(), unknown);
    let codex = t.home.join(".local/bin/codex");
    let quick = text(&codex);
    let agent = "#!/bin/sh\n: >\"$HOME/lives\"\nexec sleep 60 >/dev/null 2>&1\n";
    executable(codex.clone(), agent);
    let command = format!(
        "exec '{}'",
        path(&t.state.join("slopmeister-named.command"))
    );
    let mut cmd = t.cmd(&t.ws, "/bin/sh");
    cmd.args(["-c", &command])
        .env("ORCA_TERMINAL_HANDLE", "term_fixture");
    let living = Ends(cmd.spawn().unwrap());
    let begin = Instant::now();
    while !t.home.join("lives").exists() {
        assert!(begin.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(reason().contains(&way), "{}", reason());
    let start = record(&t);
    for none in ["", "{}", r#"{"sheet":null}"#] {
        put(t.config(&t.ws).join("pending.json"), none);
        assert_eq!(reason(), unknown, "{none}");
    }
    put(t.config(&t.ws).join("pending.json"), start.to_string());
    // The tab of a start that did not begin yet can still come. An older release gives no number, so nobody knows.
    rewrite(&t, &[("begun", Value::Null)]);
    assert!(reason().contains(&way), "{}", reason());
    rewrite(&t, &[("number", Value::Null)]);
    assert_eq!(reason(), unknown);
    put(t.config(&t.ws).join("pending.json"), start.to_string());
    drop(living);
    assert_eq!(reason(), unknown);
    executable(codex, quick);
    let reply = t.launch(&["--confirm"]);
    assert_eq!(reply["ok"], true, "{reply}");
    let refused = t.reply(&t.ws, &inspect);
    assert!(!refused.to_string().contains("--confirm"), "{refused}");
    let first = record(&t);
    let again = t.launch(&[&TOOL[..], &["--redispatch"]].concat());
    assert_eq!(
        (&again["ok"], &again["result"]["confirmed"]),
        (&json!(true), &json!(true)),
        "{again}"
    );
    assert_ne!(record(&t)["number"], first["number"]);
    assert_eq!(
        (calls(&t, "terminal close"), calls(&t, "terminal create")),
        (1, 2)
    );
}

/// Without the file of its inbox nothing restarts a worker by itself. `--confirm` asks the app for it once more.
#[test]
fn confirm_brings_a_lost_inbox_back_or_says_so() {
    let (mut t, _) = finished("slopmeister-inbox");
    let file = t.state.join("slopmeister-inbox.run");
    let good = text(&file);
    // The caller can be a worker itself, and then it has the number of its own start.
    let caller = "00000000-0000-4000-8000-00000000000a";
    t.env.insert("PLOT_SESSION_START", caller.into());
    let row = |id: &str, tab: &str, task: &str, legacy: u8| json!({"id":id,"coordinator_handle":tab,"objective":task,"legacy":legacy});
    let own = row(good.trim(), "term_fixture", "slopmeister-inbox", 0);
    let others = [
        row("run_tab", "term_other", "slopmeister-inbox", 0),
        row("run_task", "term_fixture", "other", 0),
        row("run_old", "term_fixture", "slopmeister-inbox", 1),
    ];
    let second = row("run_second", "term_fixture", "slopmeister-inbox", 0);
    let bad = row("other", "term_fixture", "slopmeister-inbox", 0);
    let with = |more: &[&Value]| {
        json!(
            [
                &others[..],
                &more.iter().map(|v| (*v).clone()).collect::<Vec<_>>()
            ]
            .concat()
        )
    };
    for (runs, found) in [
        (with(&[&own]), true),
        (with(&[]), false),
        (with(&[&own, &second]), false),
        (with(&[&bad]), false),
    ] {
        fs::remove_file(&file).unwrap_or_default();
        t.env.insert("TEST_RUN_LIST", runs.to_string());
        let reply = t.launch(&["--confirm"]);
        assert_eq!(reply["result"]["confirmed"], true, "{reply}");
        assert_eq!(
            fs::read_to_string(&file).ok(),
            found.then(|| good.clone()),
            "{runs}"
        );
        let said = reply["result"]["inbox"]
            .to_string()
            .contains("--redispatch --tool codex");
        assert_eq!(said, !found, "{reply}");
    }
    // Another start comes while the app answers. Its inbox is not this one.
    t.env.insert("TEST_RUN_LIST", with(&[&own]).to_string());
    let record = path(&t.config(&t.ws).join("pending.json")).to_owned();
    let other =
        format!("sed -i.bak 's/\"number\": *\"[^\"]*\"/\"number\":\"{caller}\"/' '{record}'");
    during(&t, "orchestration run-list", &other, false);
    let reply = t.launch(&["--confirm"]);
    let said = reply["result"]["inbox"].to_string();
    assert!(
        said.contains("another start came") && !file.exists(),
        "{reply}"
    );
    // The tab writes the file itself while the app answers.
    let own = format!("(umask 077; echo run_tab >'{}')", path(&file));
    during(&t, "orchestration run-list", &own, false);
    let reply = t.launch(&["--confirm"]);
    assert!(reply["result"]["inbox"].is_null(), "{reply}");
    assert_eq!(text(&file), "run_tab\n");
    plain(&t);
    // A file that is there stays, and nobody asks.
    put(&file, &good);
    let asked = calls(&t, "orchestration run-list");
    let reply = t.launch(&["--confirm"]);
    assert!(reply["result"]["inbox"].is_null(), "{reply}");
    assert_eq!(
        (text(&file), calls(&t, "orchestration run-list")),
        (good.clone(), asked)
    );
    // A restart keeps a damaged file, so the answer says what to do first.
    put(&file, "");
    let reply = t.launch(&["--confirm"]);
    let said = reply["result"]["inbox"].to_string();
    let first = format!("Remove {} first", path(&file));
    assert!(said.contains(&first), "{reply}");
    fs::remove_file(&file).unwrap();
    restart_open(&t);
    assert_eq!(text(&file), good);
    // The pages of the app never end.
    fs::remove_file(&file).unwrap();
    t.env.insert("TEST_RUN_LOOP", "1".into());
    let reply = t.launch(&["--confirm"]);
    assert_eq!(reply["result"]["confirmed"], true, "{reply}");
    let said = reply["result"]["inbox"].to_string();
    assert!(said.contains("does not end") && !file.exists(), "{reply}");
}

/// The worker stopped itself and its workspace stays. Its old command starts nothing, and only a restart goes on.
#[test]
fn a_worker_that_stopped_itself_starts_again_only_by_a_restart() {
    let (mut t, _) = finished("slopmeister-itself");
    let inspect = ["redispatch", "inspect"];
    t.env.insert("ORCA_TERMINAL_HANDLE", "term_fixture".into());
    let reply = super::notes::leave(&t, "Not done.", &["--stop-only"]);
    super::notes::ends(&reply, "workspace kept");
    t.env.remove("ORCA_TERMINAL_HANDLE");
    let seen = t.reply(&t.ws, &inspect);
    assert_eq!(
        seen["result"]["reason"], "unknown launch identity",
        "{seen}"
    );
    // Another worker of the app, or a person, can have the handle of the closed tab.
    put(t.state.join("live"), r#"{"handle":"term_fixture"}"#);
    let (ran, error) = rerun(&t, "term_fixture");
    assert!(!ran && error.contains("starts no worker then"), "{error}");
    fs::remove_file(t.state.join("live")).unwrap();
    restart_open(&t);
    let (ran, error) = rerun(&t, "term_fixture");
    assert!(ran, "{error}");
}

/// Only the stop of an account switch leaves a session that can go on. A worker that stopped itself left none, and a
/// restart without that option works.
#[test]
fn a_claude_worker_that_stopped_itself_has_no_session_to_resume() {
    let mut t = world("slopmeister-switch");
    let tool = ["--tool", "claude", "--model", "fixture-model"];
    t.env.insert("TEST_TOOL", "claude".into());
    private_dir(&t.root.join("claude/projects"));
    executable(
        t.tools.join("claude"),
        "#!/bin/sh\n[ \"$1\" = agents ] && echo '[]'\nexit 0\n",
    );
    let first = t.launch(&tool);
    assert_eq!(first["ok"], true, "{first}");
    let session = first["result"]["session"].as_str().unwrap();
    t.env.insert("ORCA_TERMINAL_HANDLE", "term_fixture".into());
    let reply = super::notes::leave(&t, "Not done.", &["--stop-only"]);
    super::notes::ends(&reply, "workspace kept");
    t.env.remove("ORCA_TERMINAL_HANDLE");
    let again = [&["--redispatch"], &tool[..]].concat();
    let resume = t.launch(&[&again[..], &["--resume", session]].concat());
    assert_eq!(resume["error"], "unknown launch identity", "{resume}");
    let reply = patient(&t, &again);
    assert_eq!(reply["ok"], true, "{reply}");
}

/// A restart stopped the worker and then failed. Nothing is there to confirm.
#[test]
fn a_restart_that_failed_after_the_stop_has_nothing_to_confirm() {
    let (t, _) = finished("slopmeister-half");
    let refs = t.home.join(".local/state/slop/launch-refs");
    fs::set_permissions(&refs, fs::Permissions::from_mode(0o755)).unwrap();
    let failed = t.launch(&[&TOOL[..], &["--redispatch"]].concat());
    assert!(
        failed.to_string().contains("previous worker stopped"),
        "{failed}"
    );
    let seen = t.reply(&t.ws, &["redispatch", "inspect"]);
    assert_eq!(
        seen["result"]["reason"], "unknown launch identity",
        "{seen}"
    );
}

/// The saved handle of the last tab cannot be removed, so the next start stops there and its record stays away.
#[test]
fn a_restart_stops_when_the_last_handle_cannot_be_removed() {
    let (t, _) = finished("slopmeister-stuck");
    let before = record(&t);
    let (saved, command) = (
        t.state.join("slopmeister-stuck.orca"),
        t.state.join("slopmeister-stuck.command"),
    );
    put(&command, "old");
    let real = t.cmd(&t.ws, "/bin/sh");
    let real = { real }.args(["-c", "command -v git"]).output().unwrap();
    let real = String::from_utf8(real.stdout).unwrap();
    // The launcher asks Git once more between the new start command and the new record.
    let git = format!(
        "#!/bin/sh\n[ \"$(cat '{}')\" = old ] || [ -d '{1}' ] || {{ rm -f '{1}'; mkdir '{1}'; }}\nexec {2} \"$@\"\n",
        path(&command),
        path(&saved),
        real.trim()
    );
    executable(t.tools.join("git"), git);
    let reply = t.launch(&[&TOOL[..], &["--redispatch"]].concat());
    let error = reply["error"].as_str().unwrap_or_default();
    assert!(
        error.contains("cannot retire previous terminal") && error.contains("no terminal started"),
        "{reply}"
    );
    assert_eq!(record(&t), before);
    assert_eq!(calls(&t, "terminal create"), 1, "only the first start");
}

/// An old tab finds a changed rule while the next start comes and is refused. The reason of the next start stays.
#[test]
fn an_old_tab_leaves_the_reason_of_the_next_start_alone() {
    let (t, tab) = finished("slopmeister-reason");
    let refused = t.config(&t.ws).join("refused.json");
    let mut rules = text(t.ws.join("AGENTS.md"));
    rules.push_str("more\n");
    put(t.ws.join("AGENTS.md"), rules);
    let next = format!(
        "umask 077\n{}\necho newer >'{}'",
        next_start(&t),
        path(&refused)
    );
    let (steps, runs) = at_each_step_then(&t, &tab, "term_fixture", &next, |step| {
        assert_eq!(text(&refused), "newer\n", "step {step}");
    });
    assert!(steps > 10 && !runs, "{steps} {runs}");
    assert!(text(&refused).contains("a rule changed"));
}

/// Somebody runs the saved command by hand, so the tab has no word. The next start comes at the same time of a clock that
/// was set back, and only its number differs.
#[test]
fn a_tab_without_a_word_notices_the_next_start_too() {
    let (t, _) = finished("slopmeister-by-hand");
    let pending = t.config(&t.ws).join("pending.json");
    let next = format!(
        "sed 's/\"number\":\"[0-9a-f-]*\"/\"number\":\"next\"/' '{0}' >\"$HOME/next\"; cat \"$HOME/next\" >'{0}'",
        path(&pending)
    );
    during(&t, "terminal list", &next, false);
    let (ran, error) = rerun(&t, "term_fixture");
    assert!(!ran && error.contains("an older start"), "{error}");
    assert_eq!(record(&t)["number"], "next");
    plain(&t);
    let (ran, error) = rerun(&t, "term_fixture");
    assert!(ran, "{error}");
}

/// Nobody writes about a start while another one holds its record.
#[test]
fn each_writer_waits_for_the_holder_of_the_record() {
    let inbox = || {
        let (t, _) = finished("slopmeister-hold-run");
        let run = t.state.join("slopmeister-hold-run.run");
        fs::remove_file(&run).unwrap();
        let _holder = holder(&t);
        let before = record(&t);
        let (ran, error) = rerun(&t, "term_fixture");
        assert!(!ran && error.contains("is busy"), "{error}");
        assert!(!run.exists());
        assert_eq!(record(&t), before);
    };
    let reopened = || {
        let (t, _) = finished("slopmeister-hold-new");
        put(t.state.join("live"), r#"{"handle":"term_new"}"#);
        let _holder = holder(&t);
        let (ran, error) = rerun(&t, "term_new");
        assert!(!ran && error.contains("is busy"), "{error}");
        assert_eq!(handle(&t), "term_fixture");
    };
    let reason = || {
        let (t, _) = finished("slopmeister-hold-why");
        put(t.ws.join("AGENTS.md"), "more");
        let _holder = holder(&t);
        let (ran, error) = rerun(&t, "term_fixture");
        assert!(!ran && error.contains("a rule changed"), "{error}");
        assert!(!t.config(&t.ws).join("refused.json").exists());
    };
    let first = || {
        let t = on_its_way("slopmeister-hold-cut");
        let _holder = holder(&t);
        let (ran, error) = rerun(&t, "term_late");
        assert!(!ran && error.contains("is busy"), "{error}");
        assert!(!t.state.join("slopmeister-hold-cut.orca").exists());
        let before = record(&t);
        let reply = abandon(&t);
        assert!(reply.to_string().contains("is busy"), "{reply}");
        assert_eq!(record(&t), before);
    };
    let confirm = || {
        let t = world("slopmeister-hold-tab");
        cut(&t, "0");
        tab(&t);
        let _holder = holder(&t);
        let reply = t.launch(&["--confirm"]);
        assert!(reply.to_string().contains("is busy"), "{reply}");
        assert_eq!(record(&t)["terminal"], Value::Null);
    };
    let all: [&(dyn Fn() + Sync); 5] = [&inbox, &reopened, &reason, &first, &confirm];
    std::thread::scope(|s| {
        for one in all {
            s.spawn(one);
        }
    });
}

/// After a crash nothing runs in the tab that the app opens again. The app closes it and says that it ended no process.
#[test]
fn a_restart_after_a_crash_closes_the_empty_tab() {
    let (t, _) = finished("slopmeister-empty");
    put(t.state.join("live"), r#"{"handle":"term_new"}"#);
    let close = |gone: &str| {
        format!(
            "{gone}; echo \"{{\\\"ok\\\":true,\\\"result\\\":{{\\\"close\\\":{{\\\"handle\\\":\\\"$4\\\",\\\"ptyKilled\\\":false}}}}}}\"; exit"
        )
    };
    let gone = close("rm \"$PLOT_SESSION_STATE_DIR/live\"");
    let refused = |cause: &str| {
        let reply = patient(&t, &[&TOOL[..], &["--redispatch"]].concat());
        assert!(
            reply.to_string().contains("unconfirmed terminal stop"),
            "{cause} {reply}"
        );
    };
    // The tab stays, or nobody knows whether its agent ended.
    during(&t, "terminal close", &close(":"), false);
    refused("the tab stays");
    let begun = record(&t)["begun"].clone();
    rewrite(&t, &[("begun", Value::Null)]);
    during(&t, "terminal close", &gone, false);
    refused("no note");
    rewrite(&t, &[("begun", begun)]);
    put(t.state.join("live"), r#"{"handle":"term_new"}"#);
    restart_open(&t);
    assert_eq!(calls(&t, "terminal create"), 2);
}
