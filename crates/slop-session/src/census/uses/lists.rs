//! The names that may stand in the result. Every other word counts as unknown.

use super::{join::label, shell};
use serde_json::Value;
use slop_core::api::app;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    process::Command,
    time::Duration,
};

/// The delivered skills with the older name of each.
const SKILLS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/skills.rs"));

/// Commands of Orca 1.4.329 that it runs and leaves out of its own list on purpose.
const HIDDEN: [&str; 30] = [
    "bot item add",
    "bot item cancel",
    "bot item comment",
    "bot item done",
    "bot item link",
    "bot item list",
    "bot item reassign",
    "bot item set",
    "bot item show",
    "bot look-around set",
    "bot memory forget",
    "bot new-chat",
    "bot suggest",
    "bot work forget",
    "bot work list",
    "chat-app find",
    "chat-app post",
    "mcp connect",
    "mcp env",
    "mcp exec",
    "orchestration approve",
    "orchestration worker-retain",
    "teams find",
    "teams post",
    "teams react",
    "teams read",
    "webhooks calls",
    "webhooks check",
    "webhooks list",
    "webhooks show",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Agents,
    Ikarus,
    Orca,
    Skills,
    OldNames,
}

pub(super) const KINDS: [(Kind, &str); 5] = [
    (Kind::Agents, "agents"),
    (Kind::Ikarus, "ikarus"),
    (Kind::Orca, "orca"),
    (Kind::Skills, "skills"),
    (Kind::OldNames, "old_names"),
];

pub(super) const AGENTS: [&str; 4] = ["claude", "codex", "agy", "opencode"];

/// What one call names.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Name {
    /// A listed command and the old words that stood for it.
    Listed(Kind, String, Vec<String>),
    Skill(String),
    /// A word in no list, and the old names before it. Only the number of different skills needs the word.
    Unknown(Kind, String, Vec<String>),
    /// A question for the help or the version.
    Asked,
}

#[derive(Default)]
pub(super) struct Lists {
    /// All words of a command, also old ones, with the listed command and the old word.
    ikarus: BTreeMap<String, (String, Option<String>)>,
    orca: BTreeMap<String, String>,
    /// Another name of the program, its next word and the words that both stand for.
    programs: Vec<(String, String, String)>,
    /// A command, its old option and the name of both.
    options: Vec<(String, String, String)>,
    pub(super) names: BTreeMap<Kind, BTreeSet<String>>,
    /// Commands that run on some systems only.
    pub(super) only: BTreeMap<String, Vec<String>>,
    /// What the hooks of the agent programs start.
    hooks: Vec<String>,
}

fn rows<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    value[key]
        .as_array()
        .filter(|rows| !rows.is_empty())
        .ok_or_else(|| format!("the list of commands has no {key}"))
}

fn words(value: &Value) -> String {
    let words = value.as_array().into_iter().flatten();
    let words = words.filter_map(Value::as_str).filter(|word| {
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b);
        word.bytes().all(plain)
    });
    words.collect::<Vec<_>>().join(" ")
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

impl Lists {
    /// From the answers of `ikarus commands --json` and `orca agent-context --json`.
    pub(super) fn new(ikarus: &Value, orca: &Value) -> Result<Self, String> {
        let mut lists = Self::default();
        let mut names = BTreeMap::<Kind, BTreeSet<String>>::new();
        for row in rows(ikarus, "commands")? {
            let name = words(&row["words"]);
            let on = row["on"].as_array().into_iter().flatten();
            lists.only.insert(name.clone(), on.map(text).collect());
            lists.ikarus.insert(name.clone(), (name, None));
        }
        names.insert(Kind::Ikarus, lists.ikarus.keys().cloned().collect());
        let old = names.entry(Kind::OldNames).or_default();
        for row in rows(ikarus, "old")? {
            let (word, now) = (text(&row["old"]), text(&row["now"]));
            old.insert(word.clone());
            if let Some((command, option)) = word.split_once(" --") {
                let option = format!("--{option}");
                lists.options.push((command.into(), option, word.clone()));
                continue;
            }
            let same = lists.ikarus.iter().filter_map(|(path, (name, _))| {
                let rest = path.strip_prefix(&now)?;
                let whole = rest.is_empty() || rest.starts_with(' ');
                whole.then(|| (format!("{word}{rest}"), (name.clone(), Some(word.clone()))))
            });
            let same: Vec<_> = same.collect();
            lists.ikarus.extend(same);
        }
        old.insert("slop".into());
        for row in rows(ikarus, "programs")? {
            let (program, word) = (text(&row["program"]), text(&row["word"]));
            // `op` is also the program of 1Password and stands for the same commands.
            old.insert(program.clone());
            lists.programs.push((program, word, text(&row["now"])));
        }
        for row in rows(ikarus, "hooks")? {
            let calls = row["calls"].as_array().into_iter().flatten();
            lists.hooks.extend(calls.map(text));
        }
        let mut commands = BTreeSet::new();
        for row in rows(orca, "commands")? {
            let name = words(&row["path"]);
            let aliases = row["aliases"].as_array().into_iter().flatten().map(words);
            for path in aliases.chain([name.clone()]) {
                lists.orca.insert(path, name.clone());
            }
            commands.insert(name);
        }
        for name in HIDDEN.map(String::from) {
            lists.orca.insert(name.clone(), name.clone());
            commands.insert(name);
        }
        names.insert(Kind::Orca, commands);
        names.insert(
            Kind::Skills,
            SKILLS.iter().map(|row| row.0.into()).collect(),
        );
        names.insert(Kind::Agents, AGENTS.map(String::from).into());
        lists.names = names;
        Ok(lists)
    }

    /// The lists of the programs on this computer.
    pub(super) fn installed() -> Result<Self, String> {
        let ask = |mut command: Command, what: &str| {
            let out = slop_core::api::process::run(&mut command, LIMIT, 16 * 1024 * 1024)
                .ok()
                .filter(|out| out.code == 0)
                .and_then(|out| serde_json::from_slice::<Value>(&out.stdout).ok());
            out.ok_or_else(|| format!("cannot read the commands of {what}"))
        };
        let own = std::env::current_exe().map_err(|_| "cannot find this program")?;
        let mut own = Command::new(own);
        own.args(["commands", "--json"]);
        let mut orca = app::current().start(app::program());
        orca.env_remove("ORCA_ENVIRONMENT")
            .env_remove("ORCA_PAIRING_CODE")
            .args(["agent-context", "--json"]);
        Self::new(&ask(own, "Ikarus")?["result"], &ask(orca, "Orca")?)
    }

    pub(super) fn has(&self, kind: Kind, name: &str) -> bool {
        self.names
            .get(&kind)
            .is_some_and(|names| names.contains(name))
    }

    /// Whether the program belongs to one of the two apps.
    pub(super) fn knows(&self, program: &str) -> bool {
        matches!(program, "ikarus" | "slop")
            || app::called(program)
            || self.programs.iter().any(|row| row.0 == program)
    }

    /// The command that the words name, or nothing for another program.
    pub(super) fn call(&self, program: &str, words: &[String]) -> Option<Name> {
        let words = words.iter().map(String::as_str).take_while(|w| *w != "--");
        let words: Vec<_> = words.collect();
        if app::called(program) {
            return Some(self.orca(&words));
        }
        // A variable without a value in this text, such as the path of Orca's command.
        if program.starts_with('$') {
            let plain = plain(&words, |word| self.leads(&self.orca, word));
            let path = longest(&self.orca, &plain)?;
            return path.contains(' ').then(|| self.orca(&words));
        }
        if matches!(program, "ikarus" | "slop") {
            let old = (program == "slop").then(|| program.to_owned());
            return Some(self.ikarus(&words, old.into_iter().collect(), true));
        }
        if !self.knows(program) {
            return None;
        }
        let next = words.first().copied().unwrap_or_default();
        let of = |next: &str| {
            let mut rows = self.programs.iter();
            rows.find(|row| row.0 == program && row.1 == next)
        };
        let row = of(next).map(|row| (row, 1)).or(of("").map(|row| (row, 0)));
        let Some(((.., now), skip)) = row else {
            let old = vec![program.to_owned()];
            return Some(Name::Unknown(Kind::Ikarus, next.to_owned(), old));
        };
        let words: Vec<_> = now.split(' ').chain(words.into_iter().skip(skip)).collect();
        let name = self.ikarus(&words, vec![program.to_owned()], false);
        // The program of 1Password has this name too, and its own commands are not ours.
        (program != "op" || matches!(name, Name::Listed(..))).then_some(name)
    }

    /// `typed` is false when another program name stands for the first word.
    fn ikarus(&self, words: &[&str], mut old: Vec<String>, typed: bool) -> Name {
        let plain = plain(words, |word| self.leads(&self.ikarus, word));
        if asks(words, &plain) {
            return Name::Asked;
        }
        let Some((name, word)) = longest(&self.ikarus, &plain).map(|path| &self.ikarus[&path])
        else {
            return Name::Unknown(Kind::Ikarus, plain.join(" "), old);
        };
        old.extend(word.clone().filter(|_| typed));
        let given = |option: &str| {
            let mut words = words.iter();
            words.any(|word| word.split('=').next() == Some(option))
        };
        let options = self.options.iter();
        let options = options.filter(|(command, option, _)| command == name && given(option));
        old.extend(options.map(|row| row.2.clone()));
        Name::Listed(Kind::Ikarus, name.clone(), old)
    }

    fn orca(&self, words: &[&str]) -> Name {
        let plain = plain(words, |word| self.leads(&self.orca, word));
        if asks(words, &plain) {
            return Name::Asked;
        }
        match longest(&self.orca, &plain) {
            Some(path) => Name::Listed(Kind::Orca, self.orca[&path].clone(), Vec::new()),
            None => Name::Unknown(Kind::Orca, plain.join(" "), Vec::new()),
        }
    }

    /// The word starts a command.
    fn leads<T>(&self, paths: &BTreeMap<String, T>, word: &str) -> bool {
        let next = paths.range(word.to_owned()..).next();
        next.is_some_and(|(path, _)| path.split(' ').next() == Some(word))
    }

    pub(super) fn skill(&self, word: &str) -> Name {
        let found = SKILLS
            .iter()
            .find(|(name, old)| [*name, *old].contains(&word));
        match found {
            Some((name, _)) => Name::Skill((*name).into()),
            None => Name::Unknown(Kind::Skills, word.into(), Vec::new()),
        }
    }

    /// The commands and old words that the hooks and the installed services start, also through their own scripts.
    pub(super) fn started(&self, home: &Path) -> BTreeSet<String> {
        let mut texts = services(home);
        texts.extend(self.hooks.iter().cloned());
        let scripts = texts.iter().flat_map(|text| scripts(home, text));
        let scripts: Vec<_> = scripts.collect();
        texts.extend(scripts);
        let uses = texts.iter().flat_map(|text| shell::uses(text, self));
        let mut names = BTreeSet::new();
        for found in uses {
            if let Name::Listed(kind, name, old) = found.name {
                names.insert(format!("{} {name}", label(kind)));
                let old = old.iter();
                names.extend(old.map(|word| format!("{} {word}", label(Kind::OldNames))));
            }
        }
        names
    }
}

/// The text of each script in the home folder that a hook or a service names.
fn scripts(home: &Path, text: &str) -> Vec<String> {
    let base = format!("{}/", home.to_string_lossy());
    let text = text.replace("~/", &base).replace("%h/", &base);
    let words = text.split(|c: char| c.is_whitespace() || "'\"".contains(c));
    let mut paths: Vec<_> = words.filter(|word| word.starts_with(&base)).collect();
    // A folder can have a space in its name.
    let ends = text.match_indices(".sh").map(|(at, end)| at + end.len());
    paths.extend(ends.filter_map(|end| Some(&text[text[..end].rfind(&base)?..end])));
    let scripts = paths.iter().filter_map(|path| read(Path::new(path)));
    scripts.filter(|text| text.starts_with("#!")).collect()
}

/// A small text file. A pipe would never end.
fn read(path: &Path) -> Option<String> {
    let file = path.metadata().ok()?;
    (file.is_file() && file.len() <= 1 << 20).then(|| std::fs::read_to_string(path).ok())?
}

const LIMIT: Duration = Duration::from_secs(30);

/// The words without options. Before the command an option can have a value, which is no command.
fn plain<'a>(words: &[&'a str], leads: impl Fn(&str) -> bool) -> Vec<&'a str> {
    let mut option = false;
    let mut found = Vec::new();
    for word in words {
        if word.starts_with('-') {
            option = true;
        } else if !(found.is_empty() && option && !leads(word)) {
            found.push(*word);
        }
    }
    found
}

fn asks(words: &[&str], plain: &[&str]) -> bool {
    plain.first() == Some(&"help")
        || words.iter().all(|word| word.starts_with('-'))
        || words.iter().any(|word| matches!(*word, "--help" | "-h"))
}

/// The longest command at the start of the words.
fn longest<T>(paths: &BTreeMap<String, T>, words: &[&str]) -> Option<String> {
    let most = words.len().min(5);
    let mut paths = (1..=most).rev().map(|n| (words[..n].join(" "), paths));
    paths
        .find(|(path, paths)| paths.contains_key(path))
        .map(|(path, _)| path)
}

/// The texts of the installed services that start a program.
fn services(home: &Path) -> Vec<String> {
    let mut texts = Vec::new();
    for (folder, kind) in [
        ("Library/LaunchAgents", "plist"),
        (".config/systemd/user", "service"),
    ] {
        let files = std::fs::read_dir(home.join(folder)).into_iter().flatten();
        for file in files.flatten().map(|entry| entry.path()) {
            if file.extension().is_none_or(|e| e != kind) {
                continue;
            }
            let Some(text) = read(&file) else {
                continue;
            };
            if kind == "plist" {
                let list = text.split("<key>ProgramArguments</key>").nth(1);
                let list = list.and_then(|list| list.split("</array>").next());
                let words = list.unwrap_or_default().split("<string>").skip(1);
                let words = words.filter_map(|word| word.split("</string>").next());
                texts.push(shell::quoted(words));
            } else {
                let lines = text
                    .lines()
                    .filter_map(|line| line.strip_prefix("ExecStart="));
                texts.extend(lines.map(|line| line.trim_start_matches(['-', '@', ':']).to_owned()));
            }
        }
    }
    texts
}
