//! The commands in a shell text. Words in quotes, comments and here documents are no commands.

use super::lists::{Lists, Name};
use std::collections::HashMap;

/// Scripts in scripts, and commands in one text. Real calls stay far below both.
const DEPTH: usize = 8;
const COMMANDS: usize = 4096;

/// Words of the shell that stand before a command.
const BEFORE: [&str; 10] = [
    "if", "then", "else", "elif", "do", "while", "until", "time", "!", "{",
];
/// Programs that start the program or the script in their arguments.
const WRAPPERS: [&str; 18] = [
    "sh",
    "bash",
    "zsh",
    "dash",
    "ssh",
    "env",
    "timeout",
    "gtimeout",
    "nohup",
    "exec",
    "command",
    "xargs",
    "sudo",
    "nice",
    "caffeinate",
    "eval",
    "stdbuf",
    "builtin",
];
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ssh"];
/// Commands that cannot hide which of the others failed.
const NEUTRAL: [&str; 16] = [
    "cd", "echo", "export", "printf", "true", "set", "unset", "sleep", ":", "fi", "}", "esac",
    "exit", "wait", "local", "return",
];

/// One use of a listed or unknown word.
pub(super) struct Found {
    pub(super) name: Name,
    /// No other command can be the reason when the call fails.
    pub(super) alone: bool,
    /// A good end of the call means a good end of this command.
    pub(super) shown: bool,
}

/// How a command ends. Only `&&` hands a failure on.
#[derive(Clone, Copy, PartialEq)]
enum End {
    And,
    Other,
}

struct Here {
    end: String,
    tabs: bool,
    run: bool,
}

struct Run {
    names: Vec<Name>,
    end: End,
    /// It can fail by itself.
    real: bool,
}

struct Reader<'a> {
    lists: &'a Lists,
    vars: HashMap<String, String>,
    /// The commands in order, each with its listed words, if any.
    found: Vec<Run>,
    /// With `set -e` any command can end the script.
    strict: bool,
}

/// The words as one command of a shell.
pub(super) fn quoted<'a>(words: impl Iterator<Item = &'a str>) -> String {
    let words = words.map(|word| format!("'{}'", word.replace('\'', r"'\''")));
    words.collect::<Vec<_>>().join(" ")
}

/// Every use in the text, in order.
pub(super) fn uses(text: &str, lists: &Lists) -> Vec<Found> {
    let mut reader = Reader {
        lists,
        vars: HashMap::new(),
        found: Vec::new(),
        strict: false,
    };
    reader.script(text, 0);
    let real = |rows: &[Run]| rows.iter().filter(|run| run.real).count();
    let rows = &reader.found;
    // The shell ends like its last command, or like the one before it that `&&` stops at.
    let before = rows.len().saturating_sub(1);
    let chain = rows[..before].iter().rposition(|run| run.end != End::And);
    let chain = chain.map_or(0, |at| at + 1);
    let chain = if reader.strict || real(&rows[chain..]) != 1 {
        rows.len()
    } else {
        chain
    };
    let single = real(rows) == 1;
    let mut shown = true;
    let mut uses = Vec::new();
    for (at, run) in reader.found.into_iter().enumerate().rev() {
        shown = at == before || shown && run.end == End::And;
        let alone = single || at >= chain;
        let names = run.names.into_iter().rev();
        uses.extend(names.map(|name| Found { name, alone, shown }));
    }
    uses.reverse();
    uses
}

#[derive(Default)]
struct Line {
    words: Vec<String>,
    word: Option<String>,
    redirect: bool,
    here: Vec<Here>,
}

impl Line {
    fn end(&mut self) {
        if let Some(word) = self.word.take()
            && !std::mem::take(&mut self.redirect)
        {
            self.words.push(word);
        }
    }

    fn push(&mut self, c: char) {
        self.word.get_or_insert_default().push(c);
    }
}

type Chars<'a> = std::iter::Peekable<std::str::Chars<'a>>;

impl Reader<'_> {
    fn script(&mut self, text: &str, depth: usize) {
        self.scan(&mut text.chars().peekable(), None, depth);
    }

    /// Reads until `stop` or the end.
    fn scan(&mut self, input: &mut Chars, stop: Option<char>, depth: usize) {
        if depth > DEPTH {
            return;
        }
        let mut line = Line::default();
        let mut double = false;
        while let Some(c) = input.next() {
            if !double && Some(c) == stop {
                break;
            }
            match c {
                '\\' => match input.next() {
                    Some('\n') | None => (),
                    Some(next) => line.push(next),
                },
                '"' => {
                    double = !double;
                    line.word.get_or_insert_default();
                }
                '`' => self.inner(&mut line, input, '`', depth),
                '$' if input.peek() == Some(&'(') => {
                    input.next();
                    self.inner(&mut line, input, ')', depth);
                }
                _ if double => line.push(c),
                '\'' => {
                    line.word.get_or_insert_default();
                    for c in input.by_ref().take_while(|c| *c != '\'') {
                        line.push(c);
                    }
                }
                '#' if line.word.is_none() => while input.next_if(|c| *c != '\n').is_some() {},
                ' ' | '\t' | '\r' => line.end(),
                '<' | '>' => redirect(&mut line, input, c),
                '&' if input.peek() == Some(&'>') => redirect(&mut line, input, c),
                '&' | '|' | ';' | '\n' | '(' | ')' => {
                    let and = c == '&' && input.next_if_eq(&'&').is_some();
                    let end = if and { End::And } else { End::Other };
                    self.finish(&mut line, end, depth);
                    if c == '\n' {
                        self.bodies(&mut line, input, depth);
                    }
                }
                _ => line.push(c),
            }
        }
        self.finish(&mut line, End::Other, depth);
    }

    /// A command inside a word. Its result is not known, so the word gets a mark.
    fn inner(&mut self, line: &mut Line, input: &mut Chars, stop: char, depth: usize) {
        line.push('_');
        self.scan(input, Some(stop), depth + 1);
    }

    /// The here documents that start after this line end. Only a shell runs one.
    fn bodies(&mut self, line: &mut Line, input: &mut Chars, depth: usize) {
        for here in std::mem::take(&mut line.here) {
            let mut body = String::new();
            while input.peek().is_some() {
                let row: String = input.by_ref().take_while(|c| *c != '\n').collect();
                let text = if here.tabs {
                    row.trim_start_matches('\t')
                } else {
                    &row
                };
                if text == here.end {
                    break;
                }
                body.push_str(text);
                body.push('\n');
            }
            if here.run {
                self.script(&body, depth + 1);
            }
        }
    }

    fn finish(&mut self, line: &mut Line, end: End, depth: usize) {
        line.end();
        line.redirect = false;
        let words = std::mem::take(&mut line.words);
        let mut words = words.as_slice();
        while let Some((head, tail)) = words.split_first() {
            let set = head.split_once('=').filter(|(key, _)| {
                !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            });
            if let Some((key, value)) = set {
                self.vars.insert(key.to_owned(), value.to_owned());
            } else if !BEFORE.contains(&&**head) {
                break;
            }
            words = tail;
        }
        let Some(program) = words.first().map(|word| self.program(word)) else {
            return;
        };
        for here in &mut line.here {
            here.run |= SHELLS.contains(&&*program);
        }
        if self.found.len() >= COMMANDS {
            return;
        }
        self.strict |=
            program == "set" && words.iter().any(|w| w.starts_with('-') && w.contains('e'));
        let at = self.found.len();
        self.found.push(Run {
            names: Vec::new(),
            end,
            real: !NEUTRAL.contains(&&*program),
        });
        let names = self.command(words, depth);
        self.found[at].names = names;
    }

    /// The file name of the program, also behind a variable of this text.
    fn program(&self, word: &str) -> String {
        let base = |word: &str| word.rsplit('/').next().unwrap_or_default().to_owned();
        let name = base(word);
        match name.strip_prefix('$') {
            Some(_) => {
                let value = self.value(&name).map(base);
                value
                    .filter(|value| self.lists.knows(value))
                    .unwrap_or(name)
            }
            None => name,
        }
    }

    /// The text of a variable that this script sets.
    fn value(&self, word: &str) -> Option<&str> {
        let var = word.strip_prefix('$')?.trim_matches(['{', '}']);
        self.vars.get(var).map(String::as_str)
    }

    fn command(&mut self, words: &[String], depth: usize) -> Vec<Name> {
        let Some((first, rest)) = words.split_first().filter(|_| depth <= DEPTH) else {
            return Vec::new();
        };
        // A variable can hold the program and its first words.
        let value = self.value(first).unwrap_or_default();
        if value.trim().contains(' ') {
            let words = value.split_whitespace().map(String::from);
            let words: Vec<_> = words.chain(rest.iter().cloned()).collect();
            return self.command(&words, depth + 1);
        }
        let program = self.program(first);
        if let Some(name) = self.lists.call(&program, rest) {
            let mut names = vec![name];
            // `op run -- <command>` starts another command.
            if let Some(at) = rest.iter().position(|word| word == "--") {
                names.extend(self.command(&rest[at + 1..], depth + 1));
            }
            return names;
        }
        if WRAPPERS.contains(&&*program) {
            let start = (0..rest.len()).find(|at| {
                let program = self.program(&rest[*at]);
                self.lists.knows(&program) || WRAPPERS.contains(&&*program)
            });
            let text = rest
                .iter()
                .position(|word| word.contains(char::is_whitespace));
            return match (start, text) {
                (Some(start), text) if text.is_none_or(|text| start < text) => {
                    self.command(&rest[start..], depth + 1)
                }
                (_, Some(text)) => {
                    self.script(&rest[text], depth + 1);
                    Vec::new()
                }
                _ => Vec::new(),
            };
        }
        // Some logs keep the whole command in quotes.
        if rest.is_empty() && first.contains(char::is_whitespace) {
            self.script(first, depth + 1);
        }
        Vec::new()
    }
}

fn redirect(line: &mut Line, input: &mut Chars, c: char) {
    // The number before the sign names a channel.
    if line
        .word
        .as_ref()
        .is_some_and(|word| word.bytes().all(|b| b.is_ascii_digit()))
    {
        line.word = None;
    }
    line.end();
    if c == '<' && input.next_if_eq(&'<').is_some() {
        if input.next_if_eq(&'<').is_none() {
            let tabs = input.next_if_eq(&'-').is_some();
            while input.next_if(|c| matches!(c, ' ' | '\t')).is_some() {}
            let mut end = String::new();
            while let Some(c) = input.next_if(|c| !c.is_whitespace() && !";&|)<>".contains(*c)) {
                if !"'\"\\".contains(c) {
                    end.push(c);
                }
            }
            line.here.push(Here {
                end,
                tabs,
                run: false,
            });
            return;
        }
    } else if matches!(input.peek(), Some('(')) {
        // `<(command)` runs a command. The bracket ends this one.
        return;
    }
    while input.next_if(|c| matches!(c, '>' | '&' | '|')).is_some() {}
    line.redirect = true;
}
