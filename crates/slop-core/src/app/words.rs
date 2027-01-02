//! Who owns a word behind `ikarus` in a terminal of Ikarus. The way, the rules, the help and the page of all commands
//! read this table. In a terminal of Orca nobody asks it.

use crate::names;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Ours,
    App,
}

/// The word that always leads to the app.
pub const APP: &str = "app";

/// Our first words. A test of the program holds them against its commands.
pub const OURS: &[&str] = &[
    "action",
    "authenticator",
    "bloom",
    "board",
    "candidate",
    "cellar",
    "check",
    "ci",
    "claims",
    "codex-plugin",
    "collect",
    "commands",
    "config",
    "deliver",
    "dispatch",
    "doctor",
    "flow",
    "fork",
    "help",
    "hologram",
    "hook",
    "improve",
    "install",
    "kickoff",
    "launch",
    "login",
    "mail",
    "mainframe",
    "meter",
    "node",
    "onboard",
    "op",
    "opencode",
    "plots",
    "prompt",
    "quality",
    "receive",
    "redispatch",
    "remote-stdio",
    "render",
    "review",
    "slot",
    "spine",
    "spine-timing",
    "update",
    "worker",
];

/// First words that both have, with the second words that stay ours. Every other second word belongs to the app.
pub const SHARED: &[(&str, &[&str])] = &[
    ("account", &["status", "stop"]),
    (
        "serve",
        &[
            "board",
            "board-notify",
            "board-request",
            "grove",
            "holodeck",
            "ikarus",
        ],
    ),
    (
        "workspace",
        &["check", "forget", "occupants", "remove", "repository"],
    ),
];

/// Short names for commands of the app in groups of ours, as group, start of the long name and its ends.
pub const SHORT: &[(&str, &str, &[&str])] = &[
    ("mail", "orchestration ", &["check", "inbox", "reply"]),
    (
        "worker",
        "orchestration worker-",
        &[
            "abandon",
            "keep-open",
            "list",
            "read",
            "release",
            "retain",
            "show",
            "start",
            "stop",
        ],
    ),
];

/// The owner of a call by its first two words.
pub fn owner(first: &str, second: Option<&str>) -> Owner {
    let has = |list: &[&str]| second.is_some_and(|word| list.contains(&word));
    let ours = if let Some((_, words)) = SHARED.iter().find(|row| row.0 == first) {
        has(words)
    } else if let Some((_, _, words)) = SHORT.iter().find(|row| row.0 == first) {
        !has(words)
    } else {
        first.starts_with('-') || first == "__inbox" || OURS.contains(&first)
    };
    if ours { Owner::Ours } else { Owner::App }
}

/// Each command of the app, one in a line. fork/test/one-command.test.mjs holds the list against the release.
const COMMANDS: &str = include_str!("commands.txt");

/// Every command of the app by its own name.
pub fn commands() -> impl Iterator<Item = &'static str> {
    COMMANDS.lines()
}

/// The names of the app's commands behind our program, without those that need `app` before them.
pub fn of_app() -> impl Iterator<Item = String> {
    commands().flat_map(|command| {
        let mut names = forms("", command);
        names.remove(0);
        names.into_iter().map(|name| name.trim_start().to_owned())
    })
}

/// Whether the app has commands below this first word. The short words of its browser still work alone.
pub fn of_app_first(word: &str) -> bool {
    commands().any(|command| {
        let mut words = command.split(' ');
        let first = words.next();
        first == Some(word) || first == Some("browser") && words.next() == Some(word)
    })
}

/// The name that was probably meant, or nothing when none is close. A long word may hold two mistakes, a short one one.
pub fn meant(word: &str, names: impl Iterator<Item = String>) -> Option<String> {
    let allowed = if word.len() > 5 { 2 } else { 1 };
    names
        .filter(|name| !name.is_empty())
        .map(|name| (distance(word, &name), name))
        .filter(|(far, _)| *far <= allowed)
        .min()
        .map(|(_, name)| name)
}

/// How many letters are wrong, missing, too much or in the wrong order.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<_>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let differs = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (rows[i - 1][j] + 1)
                .min(row[j - 1] + 1)
                .min(rows[i - 1][j - 1] + differs);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            row.push(best);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

/// The long name of a short one, as the app knows it from the start.
pub fn long(group: &str, end: &str) -> Option<String> {
    let (_, long, ends) = SHORT.iter().find(|row| row.0 == group)?;
    ends.contains(&end).then(|| format!("{long}{end}"))
}

/// Every way to write this command of the app behind one of our programs.
pub fn forms(program: &str, command: &str) -> Vec<String> {
    let mut words = command.split(' ');
    let mut forms = vec![format!("{program} {APP} {command}")];
    if owner(words.next().unwrap_or_default(), words.next()) == Owner::App {
        forms.push(format!("{program} {command}"));
    }
    for (group, long, ends) in SHORT {
        if let Some(end) = command.strip_prefix(long)
            && ends.contains(&end)
        {
            forms.push(format!("{program} {group} {end}"));
        }
    }
    forms
}

/// Whether these first words name only our program or one of an app and no command, so that a rule for them would cover
/// all its commands. Other programs are not our business.
pub fn bare(command: &str) -> bool {
    let file = |path: &str| path.rsplit('/').next().map(str::to_owned);
    match command.split(' ').collect::<Vec<_>>()[..] {
        [program] => {
            let mut apps = super::all().iter().flat_map(|app| app.programs());
            names::is(program) || apps.any(|app| file(app) == file(program))
        }
        [program, APP] => names::is(program),
        _ => false,
    }
}

#[test]
fn each_word_has_one_owner() {
    use Owner::{App, Ours};
    for (first, second, expected) in [
        ("terminal", Some("send"), App),
        ("orchestration", Some("check"), App),
        ("open", None, App),
        ("browser", Some("check"), App),
        ("check", None, Ours),
        ("account", Some("status"), Ours),
        ("account", Some("list"), App),
        ("account", None, App),
        ("serve", None, App),
        ("serve", Some("--port"), App),
        ("serve", Some("board"), Ours),
        ("workspace", Some("cleanup"), App),
        ("workspace", Some("remove"), Ours),
        ("mail", Some("check"), App),
        ("mail", Some("send"), Ours),
        ("mail", Some("sned"), Ours),
        ("worker", Some("start"), App),
        ("worker", Some("watch"), Ours),
        ("help", None, Ours),
        ("--version", None, Ours),
        ("__inbox", None, Ours),
    ] {
        assert_eq!(owner(first, second), expected, "{first} {second:?}");
    }
}

#[test]
fn a_command_of_the_app_has_each_of_its_names_and_a_word_of_ours_needs_the_app_before_it() {
    for (command, expected) in [
        (
            "terminal send",
            vec!["ikarus app terminal send", "ikarus terminal send"],
        ),
        (
            "orchestration check",
            vec![
                "ikarus app orchestration check",
                "ikarus orchestration check",
                "ikarus mail check",
            ],
        ),
        (
            "orchestration worker-start",
            vec![
                "ikarus app orchestration worker-start",
                "ikarus orchestration worker-start",
                "ikarus worker start",
            ],
        ),
        ("check", vec!["ikarus app check"]),
        ("account status", vec!["ikarus app account status"]),
        (
            "orchestration checks",
            vec![
                "ikarus app orchestration checks",
                "ikarus orchestration checks",
            ],
        ),
    ] {
        assert_eq!(forms("ikarus", command), expected, "{command}");
    }
}

#[test]
fn a_wrong_word_finds_the_one_that_was_meant() {
    let names = || {
        ["deliver", "terminal", "slot", "op"]
            .map(String::from)
            .into_iter()
    };
    for (word, expected) in [
        ("delivr", Some("deliver")),
        ("delvier", Some("deliver")),
        ("temrinal", Some("terminal")),
        ("slto", Some("slot")),
        ("sltoo", None),
        ("opp", Some("op")),
        ("status", None),
        ("", None),
    ] {
        assert_eq!(meant(word, names()).as_deref(), expected, "{word}");
    }
    assert!(of_app().any(|name| name == "mail check") && !of_app().any(|name| name == "check"));
    assert!(of_app_first("terminal") && of_app_first("click") && !of_app_first("deliver"));
    // Only the browser lends its second words. `send` stands below other groups.
    assert!(!of_app_first("send"));
    for (one, other, far) in [
        ("terminal", "terminla", 1),
        ("workspace", "workspcae", 1),
        ("ab", "ba", 1),
        ("abcdef", "abdcfe", 2),
        ("kitten", "sitting", 3),
        ("op", "", 2),
    ] {
        assert_eq!(distance(one, other), far, "{one} {other}");
        assert_eq!(distance(other, one), far, "{other} {one}");
    }
}

#[test]
fn a_program_alone_is_no_command() {
    for command in [
        "ikarus",
        "slop",
        "orca",
        "ikarus app",
        "~/.local/bin/ikarus app",
        "/usr/bin/orca-ide",
        "orca-ide",
        "/opt/Ikarus/resources/bin/orca-ide",
    ] {
        assert!(bare(command), "{command}");
    }
    for command in [
        "ikarus deliver",
        "ikarus app terminal",
        "git app",
        "git",
        "/usr/bin/jq",
    ] {
        assert!(!bare(command), "{command}");
    }
}

#[test]
fn the_app_has_the_same_list() {
    let file = include_str!("../../../../fork/own/src/shared/ikarus/words.ts");
    let (_, list) = file.split_once("WORDS = ").unwrap();
    let pairs = |rows: &[(&str, &[&str])]| {
        rows.iter()
            .map(|(word, words)| ((*word).to_owned(), serde_json::json!(words)))
            .collect::<serde_json::Map<_, _>>()
    };
    let short = SHORT
        .iter()
        .map(|(word, long, ends)| ((*word).to_owned(), serde_json::json!([long, ends])));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(list).unwrap(),
        serde_json::json!({
            "ours": OURS,
            "shared": pairs(SHARED),
            "short": short.collect::<serde_json::Map<_, _>>(),
        })
    );
}
