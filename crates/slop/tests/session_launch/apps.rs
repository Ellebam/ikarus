//! One worker for two apps. Only code can name a second app, so these tests run this test program again as `slop`.
use super::{
    sheet::{TOOL, number, world},
    *,
};
use slop_core::api::app::{App, know};
use std::{env, process::exit};

const GUEST: &str = "TEST_TWO_APPS";

/// What Orca 1.4.329 answers when it is off.
const OFF: &str = r#"{"id":"local","ok":false,"error":{"code":"runtime_unavailable","message":"Orca is not running: the process that last served this profile has exited.","data":{"requestSent":false}},"_meta":{"runtimeId":null}}"#;

/// The apps Orca and Second with their own tabs. A file `off` beside the program switches the app off and is its answer.
/// Each refuses the data folder of the other one, which the calling terminal names.
const APP: &str = r#"#!/bin/sh
app=${0##*/}
echo "$1 $2" >>"$HOME/apps/$app/calls"
[ ! -e "$HOME/apps/$app/off" ] || { cat "$HOME/apps/$app/off"; exit 1; }
[ "${ORCA_USER_DATA_PATH-$HOME/$app}" = "$HOME/$app" ] || { echo "$app got the data of another app" >&2; exit 1; }
export TEST_TAB="term_$app" PLOT_SESSION_ORCA="$0"
export ORCA_CLI_BIN_DIR="$HOME/apps/$app/bin"
[ ! -e "$HOME/apps/$app/before" ] || [ "$1 $2" != "terminal create" ] || . "$HOME/apps/$app/before"
exec node "$TEST_ORCA" "$@"
"#;

/// The tab asks `slop` too, and there it also needs to know both apps.
const TAB: &str = r#"#!/bin/sh
[ "$1" = __inbox ] || exec "$REAL_SLOP" "$@"
export TEST_TWO_APPS='["__inbox"]'
exec "$TEST_GUEST" apps::guest --exact --nocapture
"#;

fn program(home: &Path, name: &str) -> PathBuf {
    home.join("apps").join(name).join("bin").join(name)
}

/// In the guest this is `slop` with two apps. In the run of all tests it does nothing.
#[test]
fn guest() {
    let Ok(args) = env::var(GUEST) else {
        return;
    };
    let args: Vec<String> = serde_json::from_str(&args).unwrap();
    let home = PathBuf::from(env::var_os("HOME").unwrap());
    let app = |name: &str, dir: &str| {
        let bots = format!(".{dir}/bots");
        App::new(name, path(&program(&home, dir)), dir, &bots)
    };
    know(vec![app("Orca", "orca"), app("Second", "second")]);
    if args == ["__inbox"] {
        let code = match slop_session::api::bootstrap() {
            Ok(()) => 0,
            Err((code, error)) => {
                eprintln!("{error}");
                code.into()
            }
        };
        exit(code);
    }
    let commands = slop_session::api::COMMANDS.iter().copied().flatten();
    let command = commands
        .filter(|c| args.starts_with(&c.path.iter().map(|s| s.to_string()).collect::<Vec<_>>()))
        .max_by_key(|c| c.path.len())
        .unwrap();
    let mut cli = clap::Command::new("slop").arg(clap::arg!(--json));
    for name in ["operands", "native"] {
        let arg = clap::Arg::new(name).num_args(0..);
        let arg = arg.value_parser(clap::value_parser!(std::ffi::OsString));
        cli = cli.arg(if name == "native" {
            arg.last(true)
        } else {
            arg
        });
    }
    for &(flag, arity, _) in command.flags {
        let arg = clap::Arg::new(flag).long(flag);
        cli = cli.arg(match arity {
            0 => arg.action(clap::ArgAction::SetTrue),
            n => arg.action(clap::ArgAction::Append).num_args(n),
        });
    }
    let words = ["slop", "--json"].map(String::from);
    let words = words.iter().chain(&args[command.path.len()..]);
    let matches = cli.get_matches_from(words);
    println!();
    let render = slop_setup::api::workspace_tree;
    let code = slop_session::api::run(command.path, &matches, render);
    exit(i32::from(code != Some(std::process::ExitCode::SUCCESS)));
}

fn apps(name: &str) -> World {
    let mut t = world(name);
    t.env.remove("PLOT_SESSION_ORCA");
    let slop = t.home.join("slop-of-the-tab");
    executable(&slop, TAB);
    t.env.insert("REAL_SLOP", SLOP.into());
    t.env
        .insert("TEST_GUEST", path(&env::current_exe().unwrap()).into());
    t.env.insert("TEST_SLOP", path(&slop).into());
    for app in ["orca", "second"] {
        executable(program(&t.home, app), APP);
    }
    t
}

/// Runs `slop` in a terminal of this app.
fn within(t: &World, app: &str, args: &[&str]) -> Value {
    let guest = env::current_exe().unwrap();
    let mut cmd = t.cmd(&t.home, path(&guest));
    cmd.env("ORCA_CLI_BIN_DIR", program(&t.home, app).parent().unwrap())
        .env("ORCA_USER_DATA_PATH", t.home.join(app))
        .env(GUEST, json!(args).to_string())
        .args(["apps::guest", "--exact", "--nocapture"]);
    let out = run_with_input(&mut cmd, text_for(args, t.kickoff));
    let said = String::from_utf8(out.stdout).unwrap();
    let reply = said.lines().rfind(|line| line.starts_with('{'));
    serde_json::from_str(reply.unwrap_or_else(|| panic!("{said} {:?}", out.stderr))).unwrap()
}

fn launch(t: &World, app: &str, more: &[&str]) -> Value {
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let base = ["launch", path(&t.repo), "slopmeister", name];
    within(
        t,
        app,
        &[&base[..], &["--confirm-timeout", "3"], more].concat(),
    )
}

fn count(t: &World, app: &str, call: &str) -> usize {
    let calls = fs::read_to_string(t.home.join("apps").join(app).join("calls")).unwrap_or_default();
    calls.lines().filter(|line| *line == call).count()
}

fn opened_by(t: &World) -> Value {
    read(t.config(&t.ws).join("pending.json"))["app"].clone()
}

#[test]
fn a_worker_of_one_app_is_seen_restarted_and_stopped_from_the_other() {
    let t = apps("slopmeister-apps");
    let reply = launch(&t, "orca", &TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(opened_by(&t), "Orca");
    let first = number(&t);

    // A second start sees the worker, and a look at it asks its app.
    let second = launch(&t, "second", &TOOL);
    assert_eq!(second["ok"], false, "{second}");
    let seen = launch(&t, "second", &["--confirm"]);
    assert_eq!(seen["result"]["terminal"], "term_orca", "{seen}");
    let session = "00000000-0000-4000-8000-000000000001";
    assert_eq!(seen["result"]["orca_session"], session, "{seen}");
    assert_eq!(count(&t, "second", "terminal create"), 0);

    // Without its app nobody knows whether the worker runs, so nothing starts and nothing stops.
    let off = t.home.join("apps/orca/off");
    put(&off, "");
    let restart = [&TOOL[..], &["--redispatch"]].concat();
    put(t.ws.join("handoff.md"), "Done.");
    let handoff = path(&t.ws.join("handoff.md")).to_owned();
    let stop = ["--abandon", "--handoff", &handoff];
    for (answer, words) in [
        ("", "invalid Orca response"),
        (OFF, "Orca is not running. Start it"),
    ] {
        put(&off, answer);
        for args in [&["--confirm"][..], &restart, &stop] {
            let refused = launch(&t, "second", args);
            let error = refused["error"].as_str().unwrap_or_default();
            assert!(error.contains(words), "{refused}");
        }
    }
    assert_eq!(count(&t, "second", "terminal create"), 0);
    assert!(t.state.join("live").exists() && t.ws.exists());
    fs::remove_file(off).unwrap();

    let moved = launch(&t, "second", &restart);
    assert_eq!(moved["result"]["terminal"], "term_second", "{moved}");
    assert_eq!(count(&t, "orca", "terminal close"), 1);
    assert_eq!(opened_by(&t), "Second");
    assert_eq!(number(&t), first);

    // The other way round, also for the program that is switched off.
    let off = t.home.join("apps/second/off");
    put(&off, "");
    let refused = launch(&t, "orca", &restart);
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(error.contains("invalid Second response"), "{refused}");
    put(&off, OFF);
    let refused = launch(&t, "orca", &restart);
    let error = refused["error"].as_str().unwrap_or_default();
    assert!(
        error.contains("Second is not running. Start it"),
        "{refused}"
    );
    fs::remove_file(off).unwrap();
    let stopped = launch(&t, "orca", &stop);
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(count(&t, "second", "terminal close"), 1);
    assert!(!t.state.join("live").exists());
}

/// Both apps use the claim in the shared Git folder of the repository.
#[test]
fn both_apps_share_one_claim() {
    let mut t = apps("slopmeister-claim");
    fs::remove_file(t.tools.join("gh")).unwrap();
    executable(t.tools.join("gh"), super::claims::GH);
    let origin = "https://github.com/example/demo.git";
    t.git(&t.repo, &["remote", "add", "origin", origin]);
    let args = [&TOOL[..], &["--issue-id", "17"]].concat();
    let reply = launch(&t, "orca", &args);
    assert_eq!(reply["ok"], true, "{reply}");
    let first = t.ws.clone();
    for labelled in [true, false] {
        if !labelled {
            // A start has its claim on this computer before the label is there.
            put(t.state.join("unlabelled"), "");
        }
        t.ws = t.repo.join(".worktrees/slopmeister-claim-two");
        t.env.insert("TEST_WS", path(&t.ws).into());
        let refused = launch(&t, "second", &args);
        let error = refused["error"].as_str().unwrap_or_default();
        assert!(error.contains("already claimed"), "{refused}");
        assert_eq!(count(&t, "second", "terminal create"), 0);
    }
    fs::remove_file(t.state.join("unlabelled")).unwrap();
    t.ws = first;
    t.env.insert("TEST_WS", path(&t.ws).into());
    let moved = launch(&t, "second", &[&args[..], &["--redispatch"]].concat());
    assert_eq!(moved["result"]["terminal"], "term_second", "{moved}");
    assert_eq!(read(t.config(&t.ws).join("issue.json"))["phase"], "claimed");
    assert_eq!(text(t.state.join("claimed")), "claimed\n");
}

/// The tab of a start that was cut in one app opens when the other app repeats the start.
#[test]
fn a_late_tab_of_the_other_app_gets_nothing() {
    let t = apps("slopmeister-late-app");
    let agent = t.home.join(".local/bin/codex");
    executable(agent, "#!/bin/sh\necho \"$TEST_TAB\" >>\"$HOME/agent\"\n");
    let before = |app: &str| t.home.join("apps").join(app).join("before");
    put(before("orca"), "kill -9 $PPID; exit");
    let name = t.ws.file_name().unwrap().to_str().unwrap();
    let guest = env::current_exe().unwrap();
    let args = [&["launch", path(&t.repo), "slopmeister", name][..], &TOOL].concat();
    let mut cmd = t.cmd(&t.home, path(&guest));
    cmd.env(
        "ORCA_CLI_BIN_DIR",
        program(&t.home, "orca").parent().unwrap(),
    )
    .env(GUEST, json!(args).to_string())
    .args(["apps::guest", "--exact", "--nocapture"]);
    assert_eq!(run_with_input(&mut cmd, t.kickoff).status.code(), None);
    assert_eq!(opened_by(&t), "Orca");
    put(
        before("second"),
        r#"env ORCA_TERMINAL_HANDLE=term_orca TEST_TAB=term_orca PLOT_SESSION_ORCA="$HOME/apps/orca/bin/orca" \
            ORCA_CLI_BIN_DIR="$HOME/apps/orca/bin" "$PLOT_SESSION_STATE_DIR/slopmeister-late-app.command" >"$HOME/late" 2>&1"#,
    );
    fs::remove_file(before("orca")).unwrap();
    let reply = launch(&t, "second", &[&TOOL[..], &["--redispatch"]].concat());
    assert_eq!(reply["result"]["terminal"], "term_second", "{reply}");
    assert!(text(t.home.join("late")).contains("belongs to another app"));
    assert_eq!(text(t.home.join("agent")), "term_second\n");
    // It gets nothing either when the other app has its tab for a while.
    let late = text(before("second"));
    let out = t
        .cmd(&t.ws, "/bin/sh")
        .args(["-c", &late])
        .output()
        .unwrap();
    assert!(!out.status.success(), "{out:?}");
    assert!(text(t.home.join("late")).contains("belongs to another app"));
    assert_eq!(text(t.home.join("agent")), "term_second\n");
}

/// Nobody can read which app opened the tab, so a restart and a stop that find an agent there name the other app too.
#[test]
fn without_a_readable_record_the_other_app_is_named_as_well() {
    let t = apps("slopmeister-where");
    let reply = launch(&t, "orca", &TOOL);
    assert_eq!(reply["ok"], true, "{reply}");
    let pending = t.config(&t.ws).join("pending.json");
    put(t.ws.join("handoff.md"), "Done.");
    let handoff = path(&t.ws.join("handoff.md")).to_owned();
    let restart = [&TOOL[..], &["--redispatch"]].concat();
    let stop = ["--abandon", "--handoff", &handoff];
    for record in [Some("{"), Some(""), None] {
        match record {
            Some(text) => put(&pending, text),
            None => fs::remove_file(&pending).unwrap(),
        }
        for args in [&restart[..], &stop] {
            let refused = launch(&t, "second", args);
            let error = refused["error"].as_str().unwrap_or_default();
            assert!(
                error.contains("its tab can also be in Orca"),
                "{record:?} {refused}"
            );
        }
    }
    assert_eq!(count(&t, "second", "terminal create"), 0);
}
