//! One row of a data file: how to ask a command and what it answers today.

use crate::{
    answer::{fixed, same},
    home::{Kind, Place, SLOP, Tools},
};
use std::{collections::BTreeMap, fmt::Write, os::unix::fs::symlink};
use toml::{Table, Value};

type Texts = BTreeMap<String, String>;

/// In every text `<home>` stands for the private home of the call.
pub struct Row {
    /// The program starts under this name instead of `ikarus`.
    program: Option<String>,
    /// The words of the command when the name of the row is no command.
    words: Option<Vec<String>>,
    args: Vec<String>,
    home: Kind,
    /// Folder of the call. Without it the home, and for a session its workspace.
    cwd: Option<String>,
    env: Texts,
    input: String,
    /// More files in the home.
    files: Texts,
    /// What a stand-in prints for a call that starts with these words.
    answers: Texts,
    /// The command works in one place only, `terminal` or `plain`.
    only: Option<Place>,
    /// The command works on this system only.
    system: Option<String>,
    /// Why the call stops before the work of the command.
    shallow: Option<String>,
    /// Why the answer on a Mac can differ. Nobody has seen it there.
    mac: Option<String>,
    answer: Answer,
    /// The answer in a plain terminal when it is another one.
    plain: Option<Answer>,
}

struct Answer {
    exit: i64,
    out: String,
    err: String,
    /// The calls of other programs in any order. `[...]` allows more.
    calls: Vec<String>,
}

/// Takes the fields of a row one by one. What is left at the end is a spelling mistake.
struct Fields<'a>(&'a str, Table);

impl Fields<'_> {
    fn take<T>(&mut self, key: &str, read: impl Fn(&Value) -> Option<T>) -> Option<T> {
        let value = self.1.remove(key)?;
        Some(read(&value).unwrap_or_else(|| panic!("{}: wrong {key}", self.0)))
    }

    fn text(&mut self, key: &str) -> Option<String> {
        self.take(key, |v| v.as_str().map(str::to_owned))
    }

    fn list(&mut self, key: &str) -> Option<Vec<String>> {
        let text = |v: &Value| v.as_str().map(str::to_owned);
        self.take(key, |v| v.as_array()?.iter().map(text).collect())
    }

    fn texts(&mut self, key: &str) -> Texts {
        let pair = |(k, v): (&String, &Value)| Some((k.clone(), v.as_str()?.to_owned()));
        let read = |v: &Value| v.as_table()?.iter().map(pair).collect();
        self.take(key, read).unwrap_or_default()
    }

    fn answer(&mut self) -> Answer {
        let exit = self.take("exit", Value::as_integer);
        Answer {
            exit: exit.unwrap_or_else(|| panic!("{}: no exit code", self.0)),
            out: self.text("out").unwrap_or_default(),
            err: self.text("err").unwrap_or_default(),
            calls: self.list("calls").unwrap_or_default(),
        }
    }

    fn end(self) {
        assert!(self.1.is_empty(), "{}: unknown {:?}", self.0, self.1);
    }
}

fn called(recorded: &[String], actual: &[String]) -> bool {
    let mut left: Vec<_> = actual.iter().collect();
    let open = recorded.iter().any(|r| r == "[...]");
    let known = recorded.iter().filter(|r| *r != "[...]");
    let all = known.into_iter().all(|r| {
        let at = left.iter().position(|a| same(r, a));
        at.map(|at| left.remove(at)).is_some()
    });
    all && (open || left.is_empty())
}

fn show(title: &str, exit: &str, [out, err, calls]: [&str; 3]) -> String {
    let mut text = format!("  {title}: exit {exit}");
    for (name, part) in [("output", out), ("error", err), ("calls", calls)] {
        if !part.is_empty() {
            write!(text, "\n  {title} {name}:\n{part}").unwrap();
        }
    }
    text
}

impl Row {
    pub fn new(name: &str, table: Table) -> Self {
        let mut fields = Fields(name, table);
        let plain = fields.take("plain", |v| v.as_table().cloned());
        let home = fields.text("home").unwrap_or_default();
        let only = fields.text("only");
        let row = Self {
            program: fields.text("program"),
            words: fields.list("words"),
            args: fields.list("args").unwrap_or_default(),
            home: Kind::named(&home).unwrap_or_else(|| panic!("{name}: no home {home}")),
            cwd: fields.text("cwd"),
            env: fields.texts("env"),
            input: fields.text("input").unwrap_or_default(),
            files: fields.texts("files"),
            answers: fields.texts("answers"),
            only: only.map(|only| match only.as_str() {
                "terminal" => Place::Terminal,
                "plain" => Place::Plain,
                _ => panic!("{name}: no place {only}"),
            }),
            system: fields.text("system"),
            shallow: fields.text("shallow"),
            mac: fields.text("mac"),
            answer: fields.answer(),
            plain: plain.map(|table| {
                let mut fields = Fields(name, table);
                let answer = fields.answer();
                fields.end();
                answer
            }),
        };
        fields.end();
        row
    }

    pub fn places(&self) -> impl Iterator<Item = Place> {
        let here = self
            .system
            .as_deref()
            .is_none_or(|s| s == std::env::consts::OS);
        [Place::Terminal, Place::Plain]
            .into_iter()
            .filter(move |place| here && self.only.is_none_or(|only| only == *place))
    }

    pub fn check(&self, name: &str, place: Place, tools: &Tools) -> Result<(), String> {
        let home = tools.home(self.home);
        let full = |text: &str| {
            let text = text.replace("<home>", home.path().to_str().unwrap());
            // Each app has the folder of its bots.
            match place {
                Place::Ikarus => text.replace(".orca/bots", ".ikarus/bots"),
                _ => text,
            }
        };
        for (path, text) in &self.files {
            home.put(&full(path), &full(text));
        }
        for (call, text) in &self.answers {
            home.put(&format!("answers/{call}"), text);
        }
        let program = match self.program.as_deref() {
            None => tools.ikarus.clone(),
            Some("slop") => SLOP.into(),
            Some(other) => {
                let link = home.path().join(other);
                symlink(&tools.ikarus, &link).unwrap();
                link
            }
        };
        let words: Vec<_> = match &self.words {
            Some(words) => words.iter().map(String::as_str).collect(),
            None => name.split(' ').collect(),
        };
        let mut command = home.command(program, place);
        command.args(words).args(self.args.iter().map(|a| full(a)));
        command.envs(self.env.iter().map(|(key, value)| (key, full(value))));
        let folder = match &self.cwd {
            Some(cwd) => full(cwd),
            None => full(self.home.folder()),
        };
        command.current_dir(folder);
        let seen = home.run(&mut command, &self.input);

        let plain = self.plain.as_ref().filter(|_| place == Place::Plain);
        let Answer {
            exit,
            out,
            err,
            calls,
        } = plain.unwrap_or(&self.answer);
        let now = [&seen.out, &seen.err].map(|text| fixed(text, home.path()));
        let started: Vec<_> = seen.calls.iter().map(|c| fixed(c, home.path())).collect();
        if seen.exit.map(i64::from) == Some(*exit)
            && same(out, &now[0])
            && same(err, &now[1])
            && called(calls, &started)
        {
            return Ok(());
        }
        let code = seen
            .exit
            .map_or("none, it ran too long".into(), |n| n.to_string());
        let mut text = format!(
            "{name} ({place:?})\n{}\n{}",
            show("expected", &exit.to_string(), [out, err, &calls.join("\n")]),
            show("actual", &code, [&now[0], &now[1], &started.join("\n")])
        );
        let notes = [
            ("stops early", &self.shallow),
            ("not seen on a Mac", &self.mac),
        ];
        for (title, note) in notes {
            if let Some(note) = note {
                write!(text, "\n  {title}: {note}").unwrap();
            }
        }
        Err(text)
    }
}

#[test]
fn a_call_too_much_or_too_little_is_seen() {
    let list = |calls: &[&str]| calls.iter().map(ToString::to_string).collect::<Vec<_>>();
    for (recorded, actual, equal) in [
        (&["a", "b"][..], &["b", "a"][..], true),
        (&["a"], &["a", "a"], false),
        (&["a"], &[], false),
        (&["a", "[...]"], &["b", "a"], true),
        (&["a", "[...]"], &["b"], false),
        (&["a [...]"], &["a 1"], true),
    ] {
        assert_eq!(
            called(&list(recorded), &list(actual)),
            equal,
            "{recorded:?}"
        );
    }
}
