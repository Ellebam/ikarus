//! The list of all commands. Everything here comes from the tables and settings that the program runs and delivers.
use crate::{api, table};
use clap::Command;
use serde_json::{Value, json};
use slop_core::api::{GOING, OLD, On};
use std::{
    fmt::Write,
    io::{ErrorKind, Write as _},
    process::ExitCode,
};

pub const COMMANDS: &[&[slop_core::api::Command]] = &[&[slop_core::api::Command {
    path: &["commands"],
    help: "Print this list of all commands, options and hooks.",
    on: On::Any,
    flags: &[(
        "table",
        0,
        "Print one table with these and the commands of the app instead",
    )],
}]];

/// Names that this program can be started by, the next word and the command that both stand for.
/// An empty word is any other word, which then follows the command.
pub const PROGRAMS: &[(&str, &str, &[&str])] = &[
    ("op", "", &["op"]),
    ("slop-cellar", "", &["cellar"]),
    ("slopmeister-vault", "", &["cellar"]),
    ("slop-prompt", "show", &["prompt", "show"]),
    ("slop-prompt", "answer", &["prompt", "answer"]),
    ("slop-prompt", "", &["hook"]),
    ("slopmeister-prompt", "show", &["prompt", "show"]),
    ("slopmeister-prompt", "answer", &["prompt", "answer"]),
    ("slopmeister-prompt", "", &["hook"]),
    ("decision-board", "request", &["serve", "board-request"]),
    ("decision-board", "serve", &["serve", "board"]),
    (
        "decision-board",
        "serve-local",
        &["serve", "board", "--local"],
    ),
    ("decision-board", "notify", &["serve", "board-notify"]),
    ("decision-board", "sender", &["serve", "board-notify"]),
    ("grove", "receive", &["hologram", "receive"]),
    ("grove", "cleanup", &["hologram", "cleanup"]),
];

/// Words that the program says to itself. A person has no use for them.
pub const INNER: &[(&str, &str)] = &[
    ("remote-stdio", "Read one JSON request from standard input"),
    ("__inbox", "Confirm the first mail of a new session"),
    (
        "action --provider",
        "Serve the sign-in of an approved write",
    ),
];

/// The words that now stand for the program name and the first word after it. `None` when the name needs another word.
pub fn program(name: &str, word: &str) -> Option<(&'static [&'static str], bool)> {
    let of = |w: &str| {
        PROGRAMS
            .iter()
            .find(|(n, known, _)| *n == name && *known == w)
    };
    of(word)
        .filter(|_| !word.is_empty())
        .map(|row| (row.2, true))
        .or_else(|| of("").map(|row| (row.2, false)))
}

pub fn tables() -> impl Iterator<Item = &'static slop_core::api::Command> {
    api::MODULES.iter().flat_map(|m| m.0).copied().flatten()
}

fn hooks() -> Result<Value, String> {
    let mut files = slop_setup::api::hooks().map_err(|e| e.to_string())?;
    let claude = files
        .iter()
        .find(|(_, file, _)| *file == "~/.claude/settings.json")
        .ok_or("missing Claude hooks")?;
    files.extend(slop_session::api::hooks(claude.2.clone())?);
    let mut rows = Vec::new();
    for (tool, file, events) in &files {
        for (event, groups) in events.as_object().ok_or("invalid hooks")? {
            for group in groups.as_array().ok_or("invalid hooks")? {
                // A stop hook of agy has no group around it.
                let alone = std::slice::from_ref(group);
                for hook in group["hooks"].as_array().map_or(alone, Vec::as_slice) {
                    let command = hook["command"].as_str().ok_or("invalid hook")?;
                    rows.push(
                        json!({"tool":tool,"file":file,"event":event,"matcher":group["matcher"],
                        "command":command,"calls":calls(command)}),
                    );
                }
            }
        }
    }
    Ok(rows.into())
}

/// The programs in a shell text with the plain words and options that follow each.
fn calls(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut words = text
        .split([' ', '\n'])
        .map(|w| w.trim_start_matches("reply=$("))
        .peekable();
    while let Some(word) = words.next() {
        let word = word.replace("$HOME/", "~/").replace('"', "");
        if !word.starts_with("~/") {
            continue;
        }
        let mut call = word;
        let plain = |w: &&str| {
            let name = w.trim_start_matches('-');
            name.starts_with(|c: char| c.is_ascii_lowercase())
                && name.chars().all(|c| c.is_ascii_lowercase() || c == '-')
        };
        while let Some(next) = words.next_if(plain) {
            call = format!("{call} {next}");
        }
        found.push(call);
    }
    found
}

/// The words of a command as its help shows them, where a table still has an old one.
pub fn shown<'a>(cli: &'a Command, path: &[&str]) -> Result<Vec<&'a str>, &'static str> {
    let mut node = cli;
    let mut words = Vec::new();
    for word in path {
        node = node.find_subcommand(word).ok_or("missing command")?;
        words.push(node.get_name());
    }
    Ok(words)
}

fn list(cli: &Command) -> Result<Value, String> {
    let commands: Vec<_> = tables()
        .map(|entry| {
            let words = shown(cli, entry.path)?;
            let node = words
                .iter()
                .try_fold(cli, |node, word| node.find_subcommand(word));
            let node = node.ok_or("missing command")?;
            let options: Vec<_> = node
                .get_arguments()
                // The page names these two once for all commands.
                .filter(|arg| !matches!(arg.get_long(), Some("json" | "help")))
                .filter_map(|arg| {
                    let values = arg.get_num_args().map_or(1, |n| n.max_values());
                    Some(
                        json!({"name":format!("--{}", arg.get_long()?),"values":values,
                        "help":arg.get_help().map(ToString::to_string)}),
                    )
                })
                .collect();
            let on = match entry.on {
                On::Any => &["mac", "linux"][..],
                On::Linux => &["linux"],
            };
            Ok(
                json!({"words":words,"help":entry.help,"on":on,"options":options,
                "more":node.get_after_help().map(ToString::to_string)}),
            )
        })
        .collect::<Result<_, &str>>()?;
    let old: Vec<_> = OLD
        .iter()
        .map(|(at, old, new)| {
            let full = |word: &str| [at, &[word][..]].concat().join(" ");
            let goes = GOING.iter().find(|row| at.is_empty() && row.0 == *old);
            json!({"old":full(old),"now":full(new),"after":goes.map(|row| row.1)})
        })
        .collect();
    let programs: Vec<_> = PROGRAMS
        .iter()
        .map(|(name, word, now)| json!({"program":name,"word":word,"now":now.join(" ")}))
        .collect();
    let inner: Vec<_> = INNER
        .iter()
        .map(|(word, help)| json!({"words":word,"help":help}))
        .collect();
    // A command of its own has only these two beside the table.
    let node = cli.find_subcommand("commands").ok_or("missing command")?;
    let everywhere: Vec<_> = node
        .get_arguments()
        .filter(|arg| arg.get_id() != "table")
        .filter_map(|arg| {
            Some(json!({"name":format!("--{}", arg.get_long()?),
                "help":arg.get_help().map(ToString::to_string)}))
        })
        .collect();
    Ok(
        json!({"everywhere":everywhere,"commands":commands,"old":old,"programs":programs,"inner":inner,"hooks":hooks()?}),
    )
}

/// The guide `docs/commands.md`, word for word.
fn page(list: &Value) -> Result<String, std::fmt::Error> {
    let rows = |name: &str| list[name].as_array().into_iter().flatten();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let mut out = String::from(
        "# All commands\n\nThe program prints this page with `ikarus commands`. Do not edit it by hand. \
         `ikarus commands --json` gives the same list to other programs.\n\n\
         A command works on a Mac and on Linux when nothing else stands there. \
         Every command also takes ",
    );
    let both: Vec<_> = rows("everywhere")
        .map(|o| format!("`{}`", text(&o["name"])))
        .collect();
    write!(out, "{}. ", both.join(" and "))?;
    out.push_str(
        "The commands of `op` hand `--help` on to 1Password, so use `ikarus help op run` there.\n\n## Commands\n",
    );
    for row in rows("commands") {
        let words: Vec<_> = row["words"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect();
        let help = text(&row["help"]);
        write!(out, "\n### `ikarus {}`\n\n{help}", words.join(" "))?;
        if !help.ends_with('.') {
            out.push('.');
        }
        if row["on"] == json!(["linux"]) {
            out.push_str(" Works only on Linux.");
        }
        out.push('\n');
        for (i, option) in row["options"].as_array().into_iter().flatten().enumerate() {
            let values = " VALUE".repeat(option["values"].as_u64().unwrap_or(0) as usize);
            let (name, help) = (text(&option["name"]), text(&option["help"]));
            let start = if i == 0 { "\n" } else { "" };
            writeln!(out, "{start}- `{name}{values}` {help}")?;
        }
        if let Some(more) = row["more"].as_str() {
            write!(out, "\n```text\n{}\n```\n", more.trim_end())?;
        }
    }
    out.push_str("\n## Old words that still work\n\n| Old | Now | Goes |\n| --- | --- | --- |\n");
    for row in rows("old") {
        let (old, now) = (text(&row["old"]), text(&row["now"]));
        let goes = match row["after"].as_str() {
            Some(release) => format!("30 days after the first release that follows {release}"),
            None => "stays".into(),
        };
        writeln!(out, "| `ikarus {old}` | `ikarus {now}` | {goes} |")?;
    }
    out.push_str(
        "\nAn old word that goes names the new one on standard error each time. \
         It goes later than the table says while somebody has used it in the last 14 days. \
         The session logs keep that line, and `ikarus meter census` counts it. \
         Calls by hand, calls by scripts and timers and calls that throw standard error away are in no log, so search our own scripts, services and settings too before an old word goes.\n",
    );
    out.push_str(
        "\n## Other names of the program\n\nInstalled links and services start the program under these names. A name alone stands for all words that no other row names.\n\n\
         | Started as | Same as |\n| --- | --- |\n",
    );
    for row in rows("programs") {
        let (name, word) = (text(&row["program"]), text(&row["word"]));
        let word = format!(" {word}");
        let word = word.trim_end();
        let now = text(&row["now"]);
        writeln!(out, "| `{name}{word}` | `ikarus {now}` |")?;
    }
    out.push_str("\n## Words that the program says to itself\n\n");
    for row in rows("inner") {
        writeln!(out, "- `{}` {}", text(&row["words"]), text(&row["help"]))?;
    }
    out.push_str(
        "\n## Hooks\n\nAn agent tool calls these programs by itself at the named event. \
         A worker calls its own fixed version of the program.\n\n\
         | Tool | File | Event | Only for | Calls |\n| --- | --- | --- | --- | --- |\n",
    );
    for row in rows("hooks") {
        let calls: Vec<_> = row["calls"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| format!("`{}`", text(c)))
            .collect();
        let only = match row["matcher"].as_str() {
            Some(only) => format!("`{}`", only.replace('|', "\\|")),
            None => String::new(),
        };
        writeln!(
            out,
            "| {} | `{}` | {} | {only} | {} |",
            text(&row["tool"]),
            text(&row["file"]),
            text(&row["event"]),
            calls.join(", ")
        )?;
    }
    Ok(out)
}

pub fn run(cli: &Command, as_json: bool, as_table: bool) -> ExitCode {
    type Page = fn(&Value) -> Result<String, std::fmt::Error>;
    let (list, page): (_, Page) = if as_table {
        (table::rows(cli), table::page)
    } else {
        (list(cli), page)
    };
    let result = list.and_then(|list| {
        if as_json {
            Ok(format!(
                "{}\n",
                json!({"v":1,"ok":true,"exit_code":0,"command":"commands","result":list})
            ))
        } else {
            page(&list).map_err(|e| e.to_string())
        }
    });
    match result {
        Ok(text) => {
            // A reader such as `head` can stop early.
            match std::io::stdout().write_all(text.as_bytes()) {
                Err(e) if e.kind() != ErrorKind::BrokenPipe => {
                    eprintln!("the list of commands cannot be written: {e}");
                    ExitCode::FAILURE
                }
                _ => ExitCode::SUCCESS,
            }
        }
        Err(error) => {
            eprintln!("the list of commands cannot be made: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Everything that is wrong with a set of tables: words that stand twice and entries without a sentence.
#[cfg(test)]
fn faults(tables: &[&slop_core::api::Command], old: &[(&[&str], &str, &str)]) -> Vec<String> {
    use std::collections::BTreeSet;
    let mut faults = Vec::new();
    let mut seen = BTreeSet::new();
    for command in tables {
        let name = command.path.join(" ");
        if !seen.insert(name.clone()) {
            faults.push(format!("{name} stands twice"));
        }
        if command.help.trim().is_empty() {
            faults.push(format!("{name} has no sentence"));
        }
        let more: &[slop_core::api::Flag] = match command.path {
            ["slot", "up"] => slop_session::api::LAUNCH_FLAGS,
            _ => &[],
        };
        // Every command has these two.
        let mut options = BTreeSet::from(["json", "help"]);
        for (flag, _, help) in command.flags.iter().chain(more) {
            if !options.insert(flag) {
                faults.push(format!("{name} --{flag} stands twice"));
            }
            if help.trim().is_empty() {
                faults.push(format!("{name} --{flag} has no sentence"));
            }
        }
        // One of the two words of an old name stands in the table. The other must be free.
        for (at, old, new) in old.iter().filter(|(at, ..)| *at == command.path) {
            let has = |word: &str| options.contains(word.trim_start_matches('-'));
            if has(old) == has(new) {
                faults.push(format!(
                    "{} {old} and {new} are not one option",
                    at.join(" ")
                ));
            }
        }
    }
    let groups: BTreeSet<_> = tables.iter().map(|c| c.path[0]).collect();
    let mut words = BTreeSet::new();
    for (at, old, new) in old {
        if !words.insert((at, old)) {
            faults.push(format!("{old} stands twice"));
        }
        if at.is_empty() && groups.contains(old) == groups.contains(new) {
            faults.push(format!("{old} and {new} are not one command"));
        }
        if !at.is_empty() && !tables.iter().any(|c| c.path == *at) {
            faults.push(format!("{} of {old} is unknown", at.join(" ")));
        }
    }
    faults
}

#[test]
fn no_word_stands_twice_or_without_a_sentence() {
    use slop_core::api::Command;
    type Old<'a> = &'a [(&'a [&'a str], &'a str, &'a str)];
    let tables: Vec<_> = tables().collect();
    assert_eq!(faults(&tables, OLD), [""; 0]);
    let made = |path, help, flags| Command {
        path,
        help,
        on: On::Any,
        flags,
    };
    let good = made(&["demo"], "Show a demo.", &[("host", 1, "Computer")]);
    let first = |command: &Command, old: Old| faults(&[&good, command], old).join(", ");
    let other = made(&["other"], "Show more.", &[]);
    assert_eq!(first(&other, &[(&[], "past", "demo")]), "");
    let bad: [(&Command, Old, &str); 10] = [
        (&good, &[], "demo stands twice"),
        (&made(&["other"], " ", &[]), &[], "other has no sentence"),
        (
            &made(&["other"], "Show.", &[("a", 0, "A"), ("a", 1, "A")]),
            &[],
            "other --a stands twice",
        ),
        (
            &made(&["other"], "Show.", &[("json", 0, "A")]),
            &[],
            "other --json stands twice",
        ),
        (
            &made(&["other"], "Show.", &[("a", 0, "")]),
            &[],
            "other --a has no sentence",
        ),
        (
            &made(&["slot", "up"], "Show.", &[("tool", 1, "A")]),
            &[],
            "slot up --tool stands twice",
        ),
        (
            &other,
            &[(&[], "other", "demo")],
            "other and demo are not one command",
        ),
        (
            &other,
            &[(&[], "past", "demo"), (&[], "past", "other")],
            "past stands twice",
        ),
        (
            &other,
            &[(&["demo"], "--host", "--host")],
            "demo --host and --host are not one option",
        ),
        (
            &other,
            &[(&["gone"], "--a", "--b")],
            "gone of --a is unknown",
        ),
    ];
    for (command, old, fault) in bad {
        assert_eq!(first(command, old), fault);
    }
}

#[test]
fn each_name_of_the_program_leads_to_one_known_command() {
    let root = crate::cli();
    for (i, (name, word, now)) in PROGRAMS.iter().enumerate() {
        assert!(
            !PROGRAMS[..i].iter().any(|(n, w, _)| n == name && w == word),
            "{name} {word} stands twice"
        );
        let mut node = &root;
        for word in now.iter().filter(|w| !w.starts_with("--")) {
            node = node.find_subcommand(word).expect(word);
        }
        for option in now.iter().filter_map(|w| w.strip_prefix("--")) {
            assert!(node.get_arguments().any(|a| a.get_long() == Some(option)));
        }
    }
    assert_eq!(program("op", "run"), Some((&["op"][..], false)));
    assert_eq!(program("op", ""), Some((&["op"][..], false)));
    assert_eq!(
        program("slop-prompt", "show"),
        Some((&["prompt", "show"][..], true))
    );
    assert_eq!(
        program("slop-prompt", "guard"),
        Some((&["hook"][..], false))
    );
    assert_eq!(program("grove", "other"), None);
}

#[test]
fn a_hook_shows_each_program_that_it_calls() {
    for (text, expected) in [
        (
            "exec ~/.local/bin/ikarus hook state >/dev/null 2>&1; exit 0",
            &["~/.local/bin/ikarus hook state"][..],
        ),
        (
            "reply=$(\"$HOME/.local/bin/ikarus\" hook guard 2>/dev/null) || exit 2",
            &["~/.local/bin/ikarus hook guard"],
        ),
        (
            "~/a.sh watch\n~/.local/bin/ikarus workspace check --verify-only '/x y' >/dev/null",
            &[
                "~/a.sh watch",
                "~/.local/bin/ikarus workspace check --verify-only",
            ],
        ),
        ("~/a.sh watch a/b", &["~/a.sh watch"]),
        ("other hook state", &[]),
    ] {
        assert_eq!(calls(text), expected);
    }
}
