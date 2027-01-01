//! What the new names of the commands of the app may do. The same made-up commands are asked before and after for each
//! of the four agent programs. A new name gets the answer of the old one or a stricter one, and nothing else changes.

use super::both_names::session;
use regex::Regex;
use serde_json::Value;
use slop_core::api::app;
use slop_policy::{
    api::{Tool, render},
    rules::{SOURCE, named, programs},
};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Answer {
    Yes,
    /// No rule names it, so the program or its judge decides.
    Open,
    /// It waits for the operator.
    Ask,
    No,
}
use Answer::{Ask, No, Open, Yes};

/// A pattern of Claude, OpenCode or agy.
enum Glob {
    Start(String),
    Whole(Regex),
}

impl Glob {
    fn new(rule: &str) -> Self {
        if let Some(start) = rule.strip_suffix(" *").filter(|s| !s.contains('*')) {
            return Self::Start(start.into());
        }
        let parts: Vec<_> = rule.split('*').map(regex::escape).collect();
        Self::Whole(Regex::new(&format!("(?s)^{}$", parts.join(".*"))).unwrap())
    }

    fn hits(&self, command: &str) -> bool {
        match self {
            Self::Start(start) => command
                .strip_prefix(start.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')),
            Self::Whole(expr) => expr.is_match(command),
        }
    }
}

/// What one start writes for the four programs, read once for all questions.
struct Rules {
    claude: Vec<(Answer, Glob)>,
    codex: Vec<(Answer, Vec<String>)>,
    opencode: Vec<(Answer, Glob)>,
    agy: Vec<Glob>,
}

impl Rules {
    fn new(source: &str, state: &Value) -> Self {
        let texts: Vec<_> = session(state, source)
            .into_iter()
            .map(|row| row.1)
            .collect();
        let json = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        let body = |rule: &Value, start: &str| {
            Some(
                rule.as_str()?
                    .strip_prefix(start)?
                    .strip_suffix(')')?
                    .to_owned(),
            )
        };

        // The first hit counts. The names in the text for the judge of Claude come last.
        let lists = json(&texts[0]);
        let mut claude = Vec::new();
        for (answer, list) in [(No, "deny"), (Ask, "ask"), (Yes, "allow")] {
            let rules = lists[list].as_array().into_iter().flatten();
            claude.extend(rules.filter_map(|r| Some((answer, Glob::new(&body(r, "Bash(")?)))));
        }
        let settings = render(Tool::Claude, source).unwrap();
        let settings: Value = serde_json::from_slice(&settings).unwrap();
        let judge = settings["autoMode"]["soft_deny"].as_array().unwrap();
        let names = judge.iter().find_map(|text| {
            let (_, rest) = text.as_str()?.split_once("Never run ")?;
            Some(rest.split_once(" or another")?.0)
        });
        let names = names.unwrap().split(", ");
        claude.extend(names.map(|name| (Ask, Glob::Start(name.into()))));

        let codex = texts[1].lines().filter_map(|line| {
            let rest = line.strip_prefix("prefix_rule(pattern=")?;
            let (pattern, rest) = rest.split_once(", decision=\"")?;
            let answer = match rest.split('"').next().unwrap() {
                "allow" => Yes,
                "prompt" => Ask,
                _ => No,
            };
            Some((answer, serde_json::from_str(pattern).unwrap()))
        });

        // This table keeps the order, because the last hit counts.
        let config: toml::Table = serde_json::from_str(&texts[2]).unwrap();
        let agent = &config["agent"]["build"]["permission"]["bash"];
        let rows = [&config["permission"]["bash"], agent];
        let rows = rows.into_iter().flat_map(|list| list.as_table().unwrap());
        let opencode = rows.map(|(rule, answer)| {
            let answer = match answer.as_str().unwrap() {
                "allow" => Yes,
                "ask" => Ask,
                _ => No,
            };
            (answer, Glob::new(rule))
        });

        let (config, denies) = (json(&texts[3]), json(&texts[4]));
        let rules = [&config["permissions"]["deny"], &denies];
        let bodies = rules.into_iter().flat_map(|list| list.as_array().unwrap());
        // A rule about the app has no regex form.
        let bodies = bodies
            .filter_map(|rule| body(rule, "command("))
            .filter(|rule| !rule.starts_with("regex:"));
        let agy = bodies.map(|rule| {
            if rule.contains('*') {
                Glob::new(&rule)
            } else {
                Glob::Start(rule)
            }
        });

        Self {
            claude,
            codex: codex.collect(),
            opencode: opencode.collect(),
            agy: agy.collect(),
        }
    }

    /// Claude, Codex, OpenCode and agy about one command.
    fn ask(&self, command: &str) -> [Answer; 4] {
        let words: Vec<&str> = command.split(' ').collect();
        let claude = self.claude.iter().find(|(_, rule)| rule.hits(command));
        let codex = self.codex.iter().filter(|(_, pattern)| {
            pattern.len() <= words.len() && pattern.iter().zip(&words).all(|(a, b)| a == b)
        });
        let opencode = self.opencode.iter().rev();
        let opencode = opencode.clone().find(|(_, rule)| rule.hits(command));
        let denied = self.agy.iter().any(|rule| rule.hits(command));
        [
            claude.map_or(Open, |row| row.0),
            codex.map(|row| row.0).max().unwrap_or(Open),
            opencode.unwrap().0,
            if denied { No } else { Yes },
        ]
    }
}

const ORCA: [&str; 2] = [
    "/usr/bin/orca-ide",
    "/Applications/Orca.app/Contents/Resources/bin/orca",
];

/// Forty ends behind six ways to start, as the end, and the command of Orca that it is another name of.
const ENDS: [(&str, &str); 40] = [
    ("", ""),
    ("--help", "--help"),
    ("--json", "--json"),
    ("terminal", "terminal"),
    (
        "terminal send --terminal term_x --text yes",
        "terminal send --terminal term_x --text yes",
    ),
    ("terminal send", "terminal send"),
    ("terminal sender", "terminal sender"),
    (
        "terminal close --terminal term_x",
        "terminal close --terminal term_x",
    ),
    (
        "terminal read --terminal term_x",
        "terminal read --terminal term_x",
    ),
    ("terminal list --json", "terminal list --json"),
    ("terminal list-all", "terminal list-all"),
    ("terminal create --command x", "terminal create --command x"),
    (
        "--json terminal send --text yes",
        "--json terminal send --text yes",
    ),
    ("--json terminal list", "--json terminal list"),
    ("orchestration", "orchestration"),
    (
        "orchestration check --run run_x",
        "orchestration check --run run_x",
    ),
    ("orchestration checks", "orchestration checks"),
    (
        "orchestration send --to run_x",
        "orchestration send --to run_x",
    ),
    ("orchestration reset --all", "orchestration reset --all"),
    (
        "orchestration worker-start --agent x",
        "orchestration worker-start --agent x",
    ),
    ("orchestration run-list", "orchestration run-list"),
    ("orchestration run-delete", "orchestration run-delete"),
    ("mail check --run run_x", "orchestration check --run run_x"),
    ("mail reply --id msg_x", "orchestration reply --id msg_x"),
    ("mail checks", "mail checks"),
    (
        "worker start --agent x",
        "orchestration worker-start --agent x",
    ),
    (
        "worker stop --worker x",
        "orchestration worker-stop --worker x",
    ),
    ("worktree ps", "worktree ps"),
    ("worktree rm --worktree x", "worktree rm --worktree x"),
    ("worktree", "worktree"),
    ("environment list", "environment list"),
    ("environment remove x", "environment remove x"),
    ("repo list", "repo list"),
    ("repo add --path /x", "repo add --path /x"),
    ("repo", "repo"),
    ("app", "app"),
    ("app terminal", "app terminal"),
    ("bot item set x --ask y", "bot item set x --ask y"),
    (
        "gmail send --to one@example.test",
        "gmail send --to one@example.test",
    ),
    ("open", "open"),
];

const STARTS: [&str; 6] = [
    "ikarus",
    "ikarus app",
    "slop",
    "~/.local/bin/ikarus",
    "~/.local/bin/slop app",
    "/release/ikarus",
];

#[test]
fn a_new_name_may_do_what_the_old_one_may_and_no_more() {
    let ikarus = &app::all()[1];
    let list = programs(Path::new("/home/test"), Some(Path::new("/release/slop"))).unwrap();
    let after = named(SOURCE, ikarus, &list).unwrap();
    let join = |start: &str, end: &str| format!("{start} {end}").trim_end().to_owned();
    let count = |(role, state): (&str, Value)| {
        let (before, after) = (Rules::new(SOURCE, &state), Rules::new(&after, &state));
        let (mut asked, mut new) = (0, [0; 4]);
        for start in STARTS.into_iter().chain([ikarus.program()]) {
            for (end, old) in ENDS {
                let command = join(start, end);
                let (was, now) = (before.ask(&command), after.ask(&command));
                let old = ORCA.map(|orca| before.ask(&join(orca, old)));
                for i in 0..4 {
                    let tool = ["Claude", "Codex", "OpenCode", "agy"][i];
                    // Both systems have the same rules, or this comparison would prove only one.
                    assert_eq!(old[0][i], old[1][i], "{role} {tool} {command}");
                    let old = old[0][i];
                    if now[i] == Yes && was[i] != Yes {
                        assert_eq!(old, Yes, "{role} {tool} newly allows {command}");
                        new[i] += 1;
                    }
                    if old > Open {
                        let text = "holds the old name but not";
                        assert_eq!(now[i], old, "{role} {tool} {text} {command}");
                    }
                    let same = now[i] >= was[i] || old == Yes;
                    assert!(same, "{role} {tool} loosens {command}");
                }
                asked += 1;
            }
        }
        (asked, new)
    };
    let (mut asked, mut new) = (0, [0; 4]);
    std::thread::scope(|scope| {
        let count = &count;
        let roles = super::both_names::roles().map(|role| scope.spawn(move || count(role)));
        for (questions, yes) in roles.map(|role| role.join().unwrap()) {
            asked += questions;
            (0..4).for_each(|i| new[i] += yes[i]);
        }
    });
    println!("{asked} questions for each program, new answers {new:?}");
    // OpenCode and agy allow what no rule names, so only the other two can get a new yes.
    assert!(new[0] > 0 && new[1] > 0 && new[2..] == [0, 0], "{new:?}");
}

#[test]
fn a_program_alone_is_never_allowed() {
    let list = programs(Path::new("/home/test"), None).unwrap();
    let after = named(SOURCE, &app::all()[1], &list).unwrap();
    for (role, state) in super::both_names::roles() {
        let rules = Rules::new(&after, &state);
        for command in [
            "ikarus",
            "slop",
            "ikarus app",
            "slop app",
            "ikarus app app",
            "ikarus --json",
            "ikarus app --json",
        ] {
            let [claude, codex, ..] = rules.ask(command);
            assert!(claude > Yes && codex > Yes, "{role} {command}");
        }
    }
    let rule = |prefix: &str, decision: &str| {
        format!("{SOURCE}\n[[command]]\nprefix = '{prefix}'\ndecision = '{decision}'\nwhy = 'x'\n")
    };
    for prefix in [
        "ikarus",
        "slop",
        "ikarus app",
        "slop app",
        "~/.local/bin/ikarus app",
        "/release/slop",
        ORCA[0],
        "orca",
        "/usr/local/bin/orca-ide",
    ] {
        assert!(
            slop_policy::rules::parse(&rule(prefix, "allow")).is_err(),
            "{prefix}"
        );
        assert!(
            slop_policy::rules::parse(&format!(
                "{}terminal_input = true\n",
                rule(prefix, "needs_intent")
            ))
            .is_err(),
            "{prefix}"
        );
        assert!(
            slop_policy::rules::parse(&rule(prefix, "deny")).is_ok(),
            "{prefix}"
        );
    }
    // Another program alone is the choice of the person who wrote the rule.
    for prefix in ["ikarus app tab", "git", "jq", "/usr/bin/rg", "git app"] {
        assert!(
            slop_policy::rules::parse(&rule(prefix, "allow")).is_ok(),
            "{prefix}"
        );
    }
}

#[test]
fn a_start_in_orca_has_the_rules_of_today() {
    let list = programs(Path::new("/home/test"), None).unwrap();
    assert_eq!(named(SOURCE, app::orca(), &list).unwrap(), SOURCE);
    assert!(!SOURCE.contains("ikarus app ") && !SOURCE.contains("slop app "));
}
