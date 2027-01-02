//! The answers of today for every command that agents and people really used. A changed answer turns a test red and
//! names the command. The rows are data in the folder beside this file, and `row.rs` says what each field means.

#[path = "used_commands/answer.rs"]
mod answer;
#[path = "used_commands/home.rs"]
mod home;
#[path = "used_commands/row.rs"]
mod row;

use home::{Place, Tools};
use row::Row;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

type Rows = BTreeMap<String, Row>;

const OURS: [(&str, &str); 5] = [
    ("start", include_str!("used_commands/start.toml")),
    ("work", include_str!("used_commands/work.toml")),
    ("notes", include_str!("used_commands/notes.toml")),
    ("computer", include_str!("used_commands/computer.toml")),
    ("services", include_str!("used_commands/services.toml")),
];
const OLD: &str = include_str!("used_commands/old.toml");
const SHARED: &str = include_str!("used_commands/shared.toml");
const APP: &str = include_str!("used_commands/app.toml");
const NAMES: &str = include_str!("used_commands/names.toml");

fn read(name: &str, text: &str) -> Rows {
    let tables: BTreeMap<String, toml::Table> =
        toml::from_str(text).unwrap_or_else(|e| panic!("{name}.toml: {e}"));
    let row = |(command, table): (String, _)| {
        let row = Row::new(&command, table);
        (command, row)
    };
    tables.into_iter().map(row).collect()
}

/// The exit code and the first lines of each command of Orca.
fn app() -> BTreeMap<String, (i32, String)> {
    toml::from_str(APP).unwrap()
}

fn ours() -> Rows {
    let mut all = Rows::new();
    for (name, text) in OURS {
        for (command, row) in read(name, text) {
            let twice = all.insert(command.clone(), row);
            assert!(twice.is_none(), "{command} has two rows");
        }
    }
    all
}

/// The used names of one kind, each once.
fn names(kind: &str) -> BTreeSet<String> {
    let lists: BTreeMap<String, Vec<String>> = toml::from_str(NAMES).unwrap();
    let names: BTreeSet<_> = lists[kind].iter().cloned().collect();
    assert_eq!(names.len(), lists[kind].len(), "a name stands twice");
    names
}

/// Runs the cases side by side and shows every wrong answer at once.
fn side_by_side<T: Sync>(cases: &[T], check: impl Fn(&T) -> Result<(), String> + Sync) {
    // Each group already uses every processor. Six concurrent groups can starve
    // the short login probes before their stand-ins get a chance to answer.
    #[cfg(target_os = "macos")]
    static POOL: Mutex<()> = Mutex::new(());
    #[cfg(target_os = "macos")]
    let pool = POOL.lock().unwrap_or_else(|e| e.into_inner());
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(case) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(text) = check(case) {
                        wrong.lock().unwrap().push(text);
                    }
                }
            });
        }
    });
    #[cfg(target_os = "macos")]
    drop(pool);
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(
        wrong.is_empty(),
        "{} of {} answers changed\n\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n\n")
    );
}

#[cfg(target_os = "macos")]
#[test]
fn simultaneous_groups_share_the_computer() {
    let budget = std::thread::available_parallelism().map_or(4, usize::from);
    let active = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let start = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                start.wait();
                side_by_side(&vec![(); budget], |_| {
                    let n = active.fetch_add(1, Ordering::SeqCst) + 1;
                    peak.fetch_max(n, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(150));
                    active.fetch_sub(1, Ordering::SeqCst);
                    Ok(())
                });
            });
        }
    });
    let peak = peak.into_inner();
    assert!(
        (1..=budget).contains(&peak),
        "{peak} checks on {budget} processors"
    );
}

/// Asks each row in a terminal of Orca and in a plain one.
fn ask(rows: &Rows) {
    let tools = Tools::new();
    let cases: Vec<_> = rows
        .iter()
        .flat_map(|(name, row)| row.places().map(move |place| (name, row, place)))
        .collect();
    side_by_side(&cases, |(name, row, place)| row.check(name, *place, &tools));
}

#[test]
fn every_used_command_has_its_row() {
    let same = |rows: BTreeSet<String>, kind| {
        let used = names(kind);
        let lost: Vec<_> = used.difference(&rows).collect();
        let unknown: Vec<_> = rows.difference(&used).collect();
        assert!(
            lost.is_empty() && unknown.is_empty(),
            "{kind}: no row for {lost:?}, no used command for {unknown:?}"
        );
        rows.len()
    };
    assert_eq!(same(ours().into_keys().collect(), "ours"), 132);
    assert_eq!(same(read("old", OLD).into_keys().collect(), "old"), 11);
    assert_eq!(same(app().into_keys().collect(), "app"), 183);
}

#[test]
fn a_used_command_answers_as_today() {
    ask(&ours());
}

#[test]
fn an_old_name_answers_as_today() {
    ask(&read("old", OLD));
}

#[test]
fn a_shared_first_word_answers_as_today() {
    ask(&read("shared", SHARED));
}

#[test]
fn a_command_of_orca_is_refused_and_never_handed_on() {
    let app = app();
    let tools = Tools::new();
    let cases: Vec<_> = app
        .iter()
        .flat_map(|row| [Place::Terminal, Place::Plain].map(|place| (row, place)))
        .collect();
    side_by_side(&cases, |((name, (exit, first)), place)| {
        let words: Vec<_> = name.split(' ').collect();
        let home = tools.home(home::Kind::Empty);
        let seen = home.run(home.command(&tools.ikarus, *place).args(words), "");
        let lines = first.lines().count();
        let start: Vec<_> = seen.err.lines().take(lines).collect();
        let (start, calls) = (start.join("\n"), seen.calls.join("\n"));
        if seen.exit == Some(*exit) && start == *first && calls.is_empty() {
            return Ok(());
        }
        Err(format!(
            "ikarus {name} ({place:?})\n  expected: exit {exit}, no call of another program\n{first}\n  \
             actual: exit {:?}, calls [{calls}]\n{start}",
            seen.exit
        ))
    });
}

/// The words of a used command of the app and the call that the stand-in saw.
fn handed(words: &str, env: &[(&str, &str)], tools: &Tools) -> (home::Seen, String) {
    let home = tools.home(home::Kind::Empty);
    let mut command = home.command(&tools.ikarus, Place::Ikarus);
    command.args(words.split(' ')).envs(env.iter().copied());
    let seen = home.run(&mut command, "");
    let calls = seen.calls.join("\n");
    (seen, calls)
}

#[test]
fn a_command_of_the_app_reaches_it_from_a_terminal_of_ikarus() {
    let app = app();
    let tools = Tools::new();
    let cases: Vec<_> = app
        .keys()
        .flat_map(|name| ["", "app "].map(|before| (name, before)))
        .collect();
    side_by_side(&cases, |(name, before)| {
        let (seen, calls) = handed(&format!("{before}{name} --json"), &[], &tools);
        if seen.exit == Some(0) && calls == format!("orca-ide {name} --json") {
            return Ok(());
        }
        Err(format!(
            "ikarus {before}{name}: {:?} [{calls}] {}",
            seen.exit, seen.err
        ))
    });
}

#[test]
fn a_command_of_ours_answers_in_ikarus_as_in_orca() {
    let tools = Tools::new();
    let rows = ours();
    let cases: Vec<_> = rows
        .iter()
        .filter(|(_, row)| row.places().any(|place| place == Place::Terminal))
        .collect();
    side_by_side(&cases, |(name, row)| row.check(name, Place::Ikarus, &tools));
}

#[test]
fn a_wrong_word_or_order_gets_the_right_one_and_reaches_no_program() {
    let tools = Tools::new();
    for (words, sentence) in [
        (
            "--json terminal send --text private",
            "The command comes first and its options after it: `ikarus terminal send [options]`.",
        ),
        (
            "app --json terminal send",
            "The command comes first and its options after it: `ikarus app terminal send [options]`.",
        ),
        (
            "app --text private terminal send",
            "The command comes first and its options after it: `ikarus app terminal send [options]`.",
        ),
        (
            "terminal --text private send",
            "The command comes first and its options after it: `ikarus terminal send [options]`.",
        ),
        (
            "mail chek",
            "There is no `ikarus mail chek`. Did you mean `ikarus mail check`?",
        ),
        (
            "delivr",
            "There is no `ikarus delivr`. Did you mean `ikarus deliver`?",
        ),
        (
            "browser start x",
            "`ikarus browser` is the browser of the app here. The sign-in is `ikarus login start`.",
        ),
    ] {
        let (seen, calls) = handed(words, &[], &tools);
        assert_eq!(
            (seen.exit, seen.err.trim(), &*seen.out, &*calls),
            (Some(2), sentence, "", ""),
            "{words}"
        );
    }
}

/// A session that began in Orca holds `ikarus terminal send` back in no rule, so the way itself refuses it.
#[test]
fn a_session_without_rules_for_the_new_names_gets_the_old_one() {
    let tools = Tools::new();
    let app = slop_core::api::app::orca().command();
    for (rules, works) in [
        (
            r#"{"permissions":{"deny":["Bash(slop deliver *)","Bash(ikarus deliver *)"]}}"#,
            false,
        ),
        (
            r#"{"permissions":{"deny":["Bash(ikarus app terminal send *)"]}}"#,
            true,
        ),
    ] {
        let home = tools.home(home::Kind::Empty);
        home.put("work/.claude/access-settings.json", rules);
        for (words, old) in [
            ("terminal send", "terminal send"),
            ("app terminal send", "terminal send"),
            ("mail check", "orchestration check"),
            ("account --help", "account"),
        ] {
            let mut command = home.command(&tools.ikarus, Place::Ikarus);
            command
                .args(words.split(' '))
                .env("SLOPMEISTER_SESSION_WORKSPACE", home.path().join("work"));
            let before = home
                .run(&mut home.command("/usr/bin/true", Place::Plain), "")
                .calls
                .len();
            let seen = home.run(&mut command, "");
            assert_eq!(seen.calls.len() - before, usize::from(works), "{words}");
            assert_eq!(seen.exit, Some(if works { 0 } else { 2 }), "{words}");
            assert!(works || seen.out.is_empty(), "{words}: {}", seen.out);
            assert_eq!(
                seen.err.contains(&format!("Use `{app} {old}`.")),
                !works,
                "{}",
                seen.err
            );
        }
    }
    // A file that is missing allows nothing.
    let gone = [("SLOPMEISTER_SESSION_WORKSPACE", "/nowhere")];
    let (seen, calls) = handed("terminal list", &gone, &tools);
    assert_eq!((seen.exit, &*calls), (Some(2), ""));
}

/// The command that starts the server becomes it and keeps its number. The stand-in takes away what the app takes away.
#[test]
fn a_server_calls_the_app_as_any_other_program() {
    let file = include_str!("../../../fork/own/src/shared/ikarus/typed.ts");
    let taken: Vec<_> = file
        .lines()
        .filter_map(|line| line.strip_prefix("delete process.env."))
        .collect();
    let tools = Tools::new();
    let home = tools.home(home::Kind::Empty);
    let script = format!(
        "#!/bin/sh\nunset none {}\nenv | sed -n 's/^\\(IKARUS_[A-Z_]*\\)=.*/left \\1/p' >>\"$HOME/calls\"\necho \"$*\" >>\"$HOME/calls\"\n[ \"$1\" != serve ] || '{}' terminal list\n",
        taken.join(" "),
        tools.ikarus.display()
    );
    let program = home.path().join("server");
    slop_testkit::api::write_program(&program, &script, 0o700);
    let mut command = home.command(&tools.ikarus, Place::Ikarus);
    command.arg("serve").env("PLOT_SESSION_ORCA", &program);
    let seen = home.run(&mut command, "");
    assert_eq!(seen.calls, ["serve", "terminal list"], "{}", seen.err);
    assert_eq!(seen.exit, Some(0), "{}", seen.err);
}

/// A program of the app that gives the call back, once in the same process and once in a new one. It gives up after a
/// few rounds, so a missing stop is a red test and no endless one.
#[test]
fn a_call_that_comes_back_ends() {
    let tools = Tools::new();
    for back in ["exec ", ""] {
        let home = tools.home(home::Kind::Empty);
        let script = format!(
            "#!/bin/sh\necho pass >>\"$HOME/calls\"\nn=0; while read -r _; do n=$((n+1)); done <\"$HOME/calls\"; [ $n -lt 5 ] || exit 9\n{back}'{}' \"$@\"\n",
            tools.ikarus.display()
        );
        let program = home.path().join("back");
        slop_testkit::api::write_program(&program, &script, 0o700);
        let mut command = home.command(&tools.ikarus, Place::Ikarus);
        command
            .args(["terminal", "list"])
            .env("PLOT_SESSION_ORCA", &program);
        let seen = home.run(&mut command, "");
        assert_eq!((seen.exit, seen.calls), (Some(2), vec!["pass".to_owned()]));
        assert!(seen.err.contains("leads back to `ikarus`"), "{}", seen.err);
    }
    // The program itself as the command of the app, under another name.
    let home = tools.home(home::Kind::Empty);
    let link = home.path().join("orca-ide");
    std::os::unix::fs::symlink(&tools.ikarus, &link).unwrap();
    let mut command = home.command(&tools.ikarus, Place::Ikarus);
    command
        .args(["terminal", "list"])
        .env("PLOT_SESSION_ORCA", &link);
    let seen = home.run(&mut command, "");
    assert!(
        seen.exit == Some(2) && seen.err.contains("leads back"),
        "{}",
        seen.err
    );
}

/// The help in a terminal of Ikarus names the words that come from the app, and the one in Orca stays.
#[test]
fn the_help_names_the_way_to_the_app_only_in_ikarus() {
    let tools = Tools::new();
    let home = tools.home(home::Kind::Empty);
    for (place, way) in [
        (Place::Ikarus, true),
        (Place::Terminal, false),
        (Place::Plain, false),
    ] {
        let seen = home.run(home.command(&tools.ikarus, place).arg("--help"), "");
        for text in [
            "`ikarus app --help` shows them",
            "`ikarus mail check --run <own Run>`",
            "bot-clear-push, and of the app check, inbox, reply",
            "timer, and of the app abandon, keep-open",
        ] {
            assert_eq!(seen.out.contains(text), way, "{place:?} {text}");
        }
        assert_eq!(
            seen.out.contains("orchestration check --run <own Run>"),
            !way,
            "{place:?}"
        );
        let seen = home.run(
            home.command(&tools.ikarus, place)
                .args(["account", "--help"]),
            "",
        );
        let ours = "`ikarus account help` explains status, stop, which are not of the app.\n";
        assert_eq!(seen.out.starts_with(ours), way, "{place:?} {}", seen.out);
    }
    let (seen, _) = handed("terminal --help", &[], &tools);
    assert!(!seen.out.contains("not of the app"), "{}", seen.out);
}
