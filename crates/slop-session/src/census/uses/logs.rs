//! The uses in the rows of one log. Only listed names leave, and the words of unknown ones go no further than the count.

use super::{
    lists::{Lists, Name},
    shell::{self, Found},
};
use crate::{census::prompts::pattern, usage::Source};
use regex::Regex;
use serde_json::Value;
use slop_transcripts::reader;
use std::{collections::HashMap, ops::Range, sync::LazyLock};

/// A delivered skill that an agent opens as a file. The source of a skill in a repository is none.
static OPENED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"/?\.(?:claude|agents|codex|gemini|orca/bots/[^/\s]+|slopmeister)(?:/[\w.-]+)?/skills/([\w.-]+)/SKILL\.md",
    )
});
/// A skill that somebody typed. Without the slash the row belongs to a call of the tool.
static TYPED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"^\s*(?:<command-message>[^<]*</command-message>\s*)?<command-name>/([^<\s]+)</command-name>",
    )
});
/// Codex puts a skill that somebody asked for into the chat.
static HANDED: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\s*<skill>\s*<name>([^<\s]+)</name>"));
/// A command in a script of Codex, in any quotes.
static SCRIPTED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?s)\b(?:cmd|command)["']?\s*:\s*(?:("(?:[^"\\]|\\.)*")|'((?:[^'\\]|\\.)*)'|`((?:[^`\\]|\\.)*)`|[\w$])"#,
    )
});
/// A tool that runs an action of Ikarus, which no shell may run.
static TOOL: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bmcp_{1,2}([a-z_]+?)_{1,2}run\b"));
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?:Process exited with code |Exit code:? |\\?"exit_code\\?"\s*:\s*|exit_code=)(-?\d+)"#,
    )
});

/// A known end comes before none in the copies of a call.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum End {
    Unknown,
    Good,
    Failed,
}

pub(super) struct Use {
    /// A copy of the row in another log has the same number.
    pub(super) id: String,
    pub(super) at: i128,
    pub(super) found: Vec<Found>,
    pub(super) end: End,
}

/// What one log adds.
#[derive(Default)]
pub(super) struct Log {
    pub(super) uses: Vec<Use>,
    pending: HashMap<String, usize>,
    pub(super) skipped_rows: usize,
    /// Commands whose text the log does not show.
    pub(super) hidden: usize,
    pub(super) undated: usize,
    /// The path of the log, which only tells its rows apart.
    name: String,
    helper: bool,
    spoke: bool,
    answered: bool,
}

impl Log {
    /// The session of an agent program, and whether it ended without any answer.
    pub(super) fn session(&self) -> Option<bool> {
        (self.spoke && !self.helper).then_some(!self.answered)
    }
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// Reads one log and keeps nothing but uses.
pub(super) fn read(source: &Source, lists: &Lists, span: &Range<i128>) -> Option<Log> {
    let mut log = Log {
        name: source.path.display().to_string(),
        helper: source.helper(),
        ..Log::default()
    };
    let skipped = reader::rows(&source.path, &mut |row| {
        let stamp = row.get("timestamp").unwrap_or(&row["created_at"]);
        let at = stamp.as_str().and_then(|t| crate::census::stamp(t, false));
        let mut rows = Rows {
            log: &mut log,
            lists,
            row,
            at,
            inside: at.is_some_and(|at| span.contains(&at)),
        };
        match source.tool {
            "claude" => rows.claude(),
            "codex" => rows.codex(),
            _ => rows.agy(),
        }
    });
    log.skipped_rows = skipped.ok()?;
    Some(log)
}

struct Rows<'a> {
    log: &'a mut Log,
    lists: &'a Lists,
    row: &'a Value,
    /// Also outside the span, so that a later copy of an older call does not count.
    at: Option<i128>,
    inside: bool,
}

impl Rows<'_> {
    fn add(&mut self, id: &str, found: Vec<Found>, end: End) {
        if found.is_empty() {
            return;
        }
        let Some(at) = self.at else {
            self.log.undated += 1;
            return;
        };
        let next = self.log.uses.len();
        // A call without a number has no copy that could be known.
        let id = match id {
            "" => format!("{} {next}", self.log.name),
            id => id.to_owned(),
        };
        self.log.pending.insert(id.clone(), next);
        self.log.uses.push(Use { id, at, found, end });
    }

    fn result(&mut self, id: &Value, end: End) {
        if let Some(at) = self.log.pending.remove(text(id)) {
            self.log.uses[at].end = end;
        }
    }

    fn skill(&self, word: &str) -> Found {
        Found {
            name: self.lists.skill(word),
            alone: true,
            shown: true,
        }
    }

    /// A typed word outside the list can be a command of the agent program, so it is no other skill.
    fn typed(&self, word: &str) -> Found {
        let mut found = self.skill(word);
        if let Name::Unknown(_, word, _) = &mut found.name {
            word.clear();
        }
        found
    }

    /// The commands and the opened skills of one script.
    fn script(&self, script: &str) -> Vec<Found> {
        let mut found = shell::uses(script, self.lists);
        // The end of the script tells nothing certain about a file that it reads.
        let opened = self.opened(script).into_iter();
        found.extend(opened.map(|one| Found {
            alone: false,
            ..one
        }));
        found
    }

    fn tools(&self, text: &str) -> Vec<Found> {
        let names = TOOL.captures_iter(text);
        let names = names.map(|name| ["action".into(), name[1].replace('_', "-")]);
        let calls = names.filter_map(|words| self.lists.call("ikarus", &words));
        let calls = calls.filter(|name| matches!(name, Name::Listed(..)));
        calls
            .map(|name| Found {
                name,
                alone: true,
                shown: true,
            })
            .collect()
    }

    fn opened(&self, text: &str) -> Vec<Found> {
        let mut names: Vec<_> = OPENED
            .captures_iter(text)
            .map(|c| c[1].to_owned())
            .collect();
        names.sort();
        names.dedup();
        names.iter().map(|name| self.skill(name)).collect()
    }

    /// These rows have no number. A copy has the same time and the same names.
    fn typed_at(&mut self, time: &Value, names: Vec<Found>) {
        let id = format!("typed {} {names:?}", text(time));
        self.add(&id, names, End::Good);
    }

    fn turn(&mut self, answer: bool) {
        if self.inside {
            self.log.spoke = true;
            self.log.answered |= answer;
        }
    }

    fn claude(&mut self) {
        let row = self.row;
        let content = &row["message"]["content"];
        match text(&row["type"]) {
            "assistant" => {
                self.turn(row["message"]["model"] != "<synthetic>");
                for part in items(content).iter().filter(|p| p["type"] == "tool_use") {
                    let input = &part["input"];
                    let found = match text(&part["name"]) {
                        "Bash" => match input["command"].as_str() {
                            Some(script) => self.script(script),
                            None => {
                                self.log.hidden += usize::from(self.inside);
                                continue;
                            }
                        },
                        "Skill" => match input["skill"].as_str() {
                            Some(word) => vec![self.skill(word)],
                            None => {
                                self.log.hidden += usize::from(self.inside);
                                continue;
                            }
                        },
                        "Read" => self.opened(text(&input["file_path"])),
                        name => self.tools(name),
                    };
                    self.add(text(&part["id"]), found, End::Unknown);
                }
            }
            "user" => {
                self.turn(false);
                for part in items(content).iter().filter(|p| p["type"] == "tool_result") {
                    // A command in the background has no end here.
                    let end = match part["is_error"] == true {
                        true => End::Failed,
                        false if row["toolUseResult"]["backgroundTaskId"].is_string() => {
                            End::Unknown
                        }
                        false => End::Good,
                    };
                    self.result(&part["tool_use_id"], end);
                }
                let texts = items(content)
                    .iter()
                    .filter_map(|part| part["text"].as_str());
                let typed: Vec<_> = content
                    .as_str()
                    .into_iter()
                    .chain(texts)
                    .filter_map(|text| TYPED.captures(text))
                    .map(|found| self.typed(&found[1]))
                    .collect();
                self.typed_at(&row["timestamp"], typed);
            }
            _ => (),
        }
    }

    fn codex(&mut self) {
        let payload = &self.row["payload"];
        if self.row["type"] == "session_meta" {
            self.log.helper |= payload["source"].get("subagent").is_some();
        }
        if self.row["type"] != "response_item" {
            return;
        }
        let kind = text(&payload["type"]);
        let id = &payload["call_id"];
        match kind {
            "message" if payload["role"] == "user" => {
                self.turn(false);
                let parts = items(&payload["content"]).iter();
                let handed: Vec<_> = parts
                    .filter_map(|part| HANDED.captures(text(&part["text"])))
                    .map(|found| self.skill(&found[1]))
                    .collect();
                self.typed_at(&self.row["timestamp"], handed);
            }
            "message" => self.turn(payload["role"] == "assistant"),
            "function_call" | "local_shell_call" => {
                self.turn(true);
                let input = serde_json::from_str::<Value>(text(&payload["arguments"]));
                let input = input.as_ref().unwrap_or(&payload["action"]);
                let command = input.get("cmd").unwrap_or(&input["command"]);
                let words = items(command).iter().map(text);
                let script = match command.as_str() {
                    Some(script) => script.to_owned(),
                    None => shell::quoted(words),
                };
                let found = match &*script {
                    "" => {
                        let name = text(&payload["name"]);
                        let shell = matches!(name, "exec_command" | "shell" | "shell_command");
                        self.log.hidden += usize::from(shell && self.inside);
                        self.tools(&format!("{}__{name}", text(&payload["namespace"])))
                            .into_iter()
                            .chain(self.tools(name))
                            .collect()
                    }
                    script => self.script(script),
                };
                self.add(text(id), found, End::Unknown);
            }
            "custom_tool_call" if payload["name"] != "apply_patch" => {
                self.turn(true);
                let input = text(&payload["input"]);
                let mut found = self.tools(input);
                let mut scripts = found.len();
                for part in SCRIPTED.captures_iter(input) {
                    scripts += 1;
                    let script = part.get(1).map_or_else(
                        || Some(part.get(2).or(part.get(3))?.as_str().replace("\\n", "\n")),
                        |text| serde_json::from_str(text.as_str()).ok(),
                    );
                    match script {
                        Some(script) => found.extend(self.script(&script)),
                        None => self.log.hidden += usize::from(self.inside),
                    }
                }
                // The result of a script does not say which of its commands failed.
                for one in found.iter_mut().filter(|_| scripts > 1) {
                    (one.alone, one.shown) = (false, false);
                }
                self.add(text(id), found, End::Unknown);
            }
            "function_call_output" | "custom_tool_call_output" => {
                let output = &payload["output"];
                let whole;
                let output = match output.as_str() {
                    Some(output) => output,
                    None => {
                        whole = output.to_string();
                        &whole
                    }
                };
                let code = CODE.captures(output);
                let end = match code.as_ref().map(|code| &code[1]) {
                    Some("0") => End::Good,
                    Some(_) => End::Failed,
                    None => End::Unknown,
                };
                self.result(id, end);
            }
            _ => (),
        }
    }

    fn agy(&mut self) {
        let row = self.row;
        match text(&row["type"]) {
            "USER_INPUT" => self.turn(false),
            "PLANNER_RESPONSE" => {
                self.turn(true);
                for (at, call) in items(&row["tool_calls"]).iter().enumerate() {
                    let input = &call["args"];
                    let found = match text(&call["name"]) {
                        "run_command" => match input["CommandLine"].as_str() {
                            Some(script) => self.script(script),
                            None => {
                                self.log.hidden += usize::from(self.inside);
                                continue;
                            }
                        },
                        "view_file" | "read_file" => self.opened(&input.to_string()),
                        name => self.tools(name),
                    };
                    // The log can hold a step twice, and it joins no call with its result.
                    let id = format!("{} {} {at}", self.log.name, row["step_index"]);
                    self.add(&id, found, End::Unknown);
                }
            }
            _ => (),
        }
    }
}
