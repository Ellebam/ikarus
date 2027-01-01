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
