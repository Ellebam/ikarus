//! What was really used in a span of days. Only names from our own lists and numbers leave this part.

mod join;
mod lists;
mod logs;
mod shell;
#[cfg(test)]
mod tests;

use crate::usage::{self, Scope, Source};
use clap::ArgMatches;
use lists::{AGENTS, Kind, Lists, Name};
use logs::{End, Log};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use slop_transcripts::reader;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, hash_map::Entry},
    ops::Range,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

/// The reader keeps one row for each thread, and the computer has other work too.
const THREADS: usize = 4;

/// The computers by their system, because a name of one may not stand in the result.
const HERE: &str = if cfg!(target_os = "macos") {
    "mac"
} else {
    "linux"
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Count {
    used: u64,
    failed: u64,
    unclear: u64,
}

impl Count {
    fn add(&mut self, other: Self) {
        self.used += other.used;
        self.failed += other.failed;
        self.unclear += other.unclear;
    }

    fn one(end: End, alone: bool, shown: bool) -> Self {
        let failed = end == End::Failed && alone;
        let good = end == End::Good && shown;
        Self {
            used: 1,
            failed: failed.into(),
            unclear: (!failed && !good).into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Coverage {
    sources: BTreeMap<String, String>,
    logs_read: u64,
    unread_files: u64,
    /// Rows that are too long or broken.
    skipped_rows: u64,
    /// Calls whose command the log does not show.
    calls_without_text: u64,
    calls_without_time: u64,
    /// Only their number is read, no command in them.
    opencode_sessions: u64,
}

impl Coverage {
    fn incomplete(&self) -> bool {
        let lost = self.sources.values().any(|state| state == "unreadable");
        lost || self.unread_files > 0 || self.skipped_rows > 0
    }
}

/// The result of one computer.
#[derive(Default)]
struct Part {
    used: BTreeMap<Kind, BTreeMap<String, Count>>,
    unknown: BTreeMap<Kind, Count>,
    /// Different skills that are in no list.
    other_skills: u64,
    /// Commands that a hook or a service starts.
    started: BTreeSet<String>,
    coverage: Coverage,
}

impl Part {
    fn count(&mut self, kind: Kind, name: &str, count: Count) {
        let names = self.used.entry(kind).or_default();
        names.entry(name.to_owned()).or_default().add(count);
    }

    fn old(&mut self, words: &[String], count: Count) {
        for word in words {
            self.count(Kind::OldNames, word, count);
        }
    }
}

/// The counts, and status 1 when something could not be read.
pub(super) fn run(m: &ArgMatches) -> Result<(u8, Value), String> {
    for other in ["host", "plots", "thresholds", "notes-root"] {
        if m.contains_id(other) {
            return Err(format!("--used takes no --{other}"));
        }
    }
    let arg = |key: &str| m.get_one::<String>(key).map(String::as_str);
    let bound = |key: &str| {
        let text = arg(key)?;
        Some((text, super::stamp(text, true)?))
    };
    let since = bound("since").ok_or("invalid --since")?;
    let until = bound("until")
        .filter(|until| until.1 > since.1)
        .ok_or("invalid --until")?;
    let lists = Lists::installed()?;
    let span = since.1..until.1;
    let mut parts = BTreeMap::new();
    // A wrong file stops the command before the long reading.
    for file in m.get_many::<String>("add").into_iter().flatten() {
        let (computer, part) = join::read(Path::new(file), &span, &lists)?;
        if computer == HERE || parts.contains_key(computer) {
            return Err(format!("--add has a second result of {computer}"));
        }
        parts.insert(computer, part);
    }
    parts.insert(HERE, count(&usage::home(m)?, &lists, &span));
    let incomplete = parts.values().any(|part| part.coverage.incomplete());
    if incomplete {
        eprintln!("census incomplete, see coverage");
    }
    let result = join::report([since.0, until.0], &parts, &lists);
    Ok((incomplete.into(), result))
}

/// Every log of this computer.
fn count(home: &Path, lists: &Lists, span: &Range<i128>) -> Part {
    let mut part = Part {
        started: lists.started(home),
        ..Part::default()
    };
    let (sources, roots, _) = usage::sources(home, Scope::Whole(span.start));
    let states = roots.as_object().into_iter().flatten();
    part.coverage.sources = states
        .map(|(name, state)| (name.clone(), state.as_str().unwrap_or_default().into()))
        .collect();
    let mut calls = HashMap::new();
    for (source, log) in sources.iter().zip(read(&sources, lists, span)) {
        let Some(log) = log else {
            part.coverage.unread_files += 1;
            continue;
        };
        part.coverage.logs_read += 1;
        part.coverage.skipped_rows += log.skipped_rows as u64;
        part.coverage.calls_without_text += log.hidden as u64;
        part.coverage.calls_without_time += log.undated as u64;
        if let Some(failed) = log.session() {
            let end = if failed { End::Failed } else { End::Good };
            part.count(Kind::Agents, source.tool, Count::one(end, true, true));
        }
        for one in log.uses {
            // A resumed session holds the rows of the first one again, maybe without their end.
            let key = (source.tool, one.id.clone());
            match calls.entry(key) {
                Entry::Vacant(slot) => {
                    slot.insert(one);
                }
                Entry::Occupied(mut slot) => {
                    let first = slot.get_mut();
                    first.at = first.at.min(one.at);
                    first.end = first.end.max(one.end);
                }
            }
        }
    }
    let mut others = BTreeSet::new();
    for call in calls.into_values().filter(|call| span.contains(&call.at)) {
        for found in call.found {
            let count = Count::one(call.end, found.alone, found.shown);
            match found.name {
                Name::Asked => (),
                Name::Skill(name) => part.count(Kind::Skills, &name, count),
                Name::Listed(kind, name, old) => {
                    part.count(kind, &name, count);
                    part.old(&old, count);
                }
                Name::Unknown(kind, word, old) => {
                    part.old(&old, count);
                    part.unknown.entry(kind).or_default().add(count);
                    if kind == Kind::Skills && !word.is_empty() {
                        others.insert(word);
                    }
                }
            }
        }
    }
    part.other_skills = others.len() as u64;
    opencode(home, span, &mut part);
    part
}

fn opencode(home: &Path, span: &Range<i128>, part: &mut Part) {
    let db = home.join(".local/share/opencode/opencode.db");
    let milliseconds = |time: i128| i64::try_from(time / 1_000_000).unwrap_or(i64::MAX);
    let state = if usage::missing(&db) {
        "missing"
    } else if let Ok(sessions) =
        reader::opencode_started(&db, milliseconds(span.start), milliseconds(span.end))
    {
        let sessions = sessions as u64;
        part.coverage.opencode_sessions = sessions;
        if sessions > 0 {
            let count = Count {
                used: sessions,
                failed: 0,
                unclear: sessions,
            };
            part.count(Kind::Agents, AGENTS[3], count);
        }
        "present"
    } else {
        "unreadable"
    };
    part.coverage
        .sources
        .insert("opencode".into(), state.into());
}

/// The logs in the order of their sources.
fn read(sources: &[Source], lists: &Lists, span: &Range<i128>) -> Vec<Option<Log>> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(source) = sources.get(at) else {
                return done;
            };
            done.push((at, logs::read(source, lists, span)));
        }
    };
    let mut done: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS).map(|_| scope.spawn(work)).collect();
        let parts = threads.into_iter().map(|thread| thread.join().unwrap());
        parts.flatten().collect()
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, log)| log).collect()
}
