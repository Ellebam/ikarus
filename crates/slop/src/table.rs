//! One table with each command of this program and of the app. The page `docs/command-table.md` is its print.
use crate::list;
use clap::Command;
use serde_json::{Value, json};
use slop_core::api::{
    On,
    app::{self, words},
};
use slop_policy::api::{Yes, asked};
use std::fmt::Write;

/// The issue after which the app has an own way for these commands of ours. Until then nothing of them goes.
const ENDS: &[(&str, &str)] = &[
    ("account", "#682"),
    ("board", "#686"),
    ("hook", "#682"),
    ("launch", "#683"),
    ("mail", "#682"),
    ("serve board", "#686"),
    ("serve board-notify", "#686"),
    ("serve board-request", "#686"),
    ("worker", "#682"),
    ("workspace", "#683"),
];

/// Commands that ask in a way of their own, which no rule can say.
const ASKS: &[(&str, &str)] = &[
    ("action confluence-write", "you, for each one"),
    ("action jira-write", "you, for each one"),
    ("deliver", "you, by the permission of the session"),
    ("op tier-two", "you, on your phone"),
];

pub fn rows(cli: &Command) -> Result<Value, String> {
    let linux = app::orca().programs()[1];
    let mut rows = Vec::new();
    for command in list::tables() {
        let name = list::shown(cli, command.path)?.join(" ");
        // The rules know the program of 1Password by its own name.
        let rule = if name.starts_with("op ") {
            name.clone()
        } else {
            format!("ikarus {name}")
        };
        let on: &[_] = match command.on {
            On::Any => &["Mac", "Linux"],
            On::Linux => &["Linux"],
        };
        let end = ENDS.iter().find(|(start, _)| {
            name.strip_prefix(start)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        });
        rows.push((vec![name.clone()], "ikarus", name, on, rule, end));
    }
    for command in words::commands() {
        let mut names = words::forms("", command);
        // `ikarus app` reaches all of them, so it is named only where nothing shorter does.
        if names.len() > 1 {
            names.remove(0);
        }
        let names = names.iter().map(|name| name.trim_start().to_owned());
        let on = &["Mac", "Linux"];
        let rule = format!("{linux} {command}");
        rows.push((names.collect(), "orca", command.to_owned(), on, rule, None));
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let rules: Vec<_> = rows.iter().map(|row| row.4.clone()).collect();
    let yes = asked(&rules).map_err(|_| "the rules cannot be read")?;
    Ok(rows
        .into_iter()
        .zip(yes)
        .map(|((names, program, old, on, _, end), yes)| {
            let own = ASKS.iter().find(|row| program == "ikarus" && row.0 == old);
            let yes = own.map_or(
                match yes {
                    Yes::Nobody => "nobody",
                    Yes::Person => "you",
                    Yes::Refused => "refused",
                    Yes::Depends => "depends on the words after it",
                    Yes::Program => "as your agent program is set",
                },
                |row| row.1,
            );
            json!({"names":names,"from":if program == "orca" { "app" } else { "ikarus" },
                "old":format!("{program} {old}"),"on":on,"yes":yes,"ends":end.map(|row| row.1)})
        })
        .collect())
}

/// The page `docs/command-table.md`, word for word.
pub fn page(rows: &Value) -> Result<String, std::fmt::Error> {
    let mut out = String::from(
        "# Each command of Ikarus and of the app in one table\n\n\
         The program prints this page with `ikarus commands --table`. Do not edit it by hand. \
         [All commands](commands.md) explains our own ones, and `ikarus app <words> --help` those of the app.\n\n\
         - **Command** works in a terminal of Ikarus. In a terminal of Orca only the old way of a command of the app works.\n\
         - **From** says whose command it is, ours or the one of the app.\n\
         - **Yes** says who has to agree before an agent runs it, by the delivered rules. A session with full permission is asked less.\n\
         - **Old way goes** names the issue that brings a new way. The old one goes only after the new one has passed the same tests. Without a number it stays.\n\n\
         | Command | From | Old way | Computer | Yes | Old way goes |\n| --- | --- | --- | --- | --- | --- |\n",
    );
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let all = |value: &Value, sign: &str, between: &str| {
        let words = value.as_array().into_iter().flatten();
        let words: Vec<_> = words.map(|word| format!("{sign}{}", text(word))).collect();
        words.join(between)
    };
    for row in rows.as_array().into_iter().flatten() {
        let old = text(&row["old"]);
        let names = all(&row["names"], "`ikarus ", "`, ");
        let old = if names == format!("`{old}") {
            "the same".to_owned()
        } else {
            format!("`{old}`")
        };
        writeln!(
            out,
            "| {names}` | {} | {old} | {} | {} | {} |",
            text(&row["from"]),
            all(&row["on"], "", ", "),
            text(&row["yes"]),
            row["ends"].as_str().unwrap_or("stays")
        )?;
    }
    Ok(out)
}

#[test]
fn each_command_of_both_has_one_row_with_an_owner_and_an_old_way() {
    let rows = rows(&crate::cli()).unwrap();
    let rows = rows.as_array().unwrap();
    let ours = rows.iter().filter(|row| row["from"] == "ikarus").count();
    assert_eq!(ours, list::tables().count());
    assert_eq!(rows.len() - ours, words::commands().count());
    let mut seen = std::collections::HashSet::new();
    for name in rows.iter().flat_map(|row| row["names"].as_array().unwrap()) {
        assert!(seen.insert(name), "{name} stands twice");
    }
    for (start, _) in ENDS {
        let known = rows.iter().any(|row| {
            let old = row["old"].as_str().unwrap();
            old.strip_prefix("ikarus ")
                .is_some_and(|old| old.starts_with(start))
        });
        assert!(known, "no command begins with {start}");
    }
    for (name, _) in ASKS {
        assert!(
            rows.iter()
                .any(|row| row["old"] == format!("ikarus {name}")),
            "{name}"
        );
    }
    let yes = |name: &str| rows.iter().find(|row| row["names"][0] == name).unwrap()["yes"].clone();
    assert_eq!(yes("terminal send"), "you");
    assert_eq!(yes("terminal list"), "nobody");
    assert_eq!(yes("launch"), "as your agent program is set");
}
