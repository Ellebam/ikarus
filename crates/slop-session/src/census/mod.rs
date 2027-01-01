use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[Command {
    path: &["meter", "census"],
    help: "Count requests, prompts, usage limits and vault calls from --since to --until (exclusive). The stops field counts refused actions by cause and covers Claude only. The failures field counts known errors of agents by their text. The old_words field counts calls with an old word that goes. With --used it lists instead how often each command of Ikarus and Orca, each skill and each agent program was used, and which never. Status 1 with counts means that a named source, or with --used any log or row, could not be read.",
    on: On::Any,
    flags: &[
        ("since", 1, "Start of the period"),
        ("until", 1, "End of the period, not included"),
        ("plots", 1, "Planets to count, separated by commas"),
        ("host", 1, "Name of this computer in the answer"),
        ("home", 1, "Home folder with the session logs"),
        (
            "thresholds",
            1,
            "Limits for the advice, as JSON or a JSON file",
        ),
        (
            "notes-root",
            1,
            "Folder with task notes whose sizes are counted",
        ),
        (
            "used",
            0,
            "List what was used and what was not, only names from our lists and numbers. Commands that Orca hides from its own list are known as of release 1.4.329",
        ),
        (
            "add",
            1,
            "With --used, file with the result of the other computer for the same days",
        ),
    ],
}];

mod failures;
mod policy;
mod prompts;
mod stops;
#[cfg(test)]
mod tests;
mod uses;
mod vault;
use crate::usage;
use clap::ArgMatches;
use serde::Serialize;
use serde_json::{Value, json};
use slop_core::api::planets::{self, Names};
use slop_transcripts::reader::{Details, Event, Kind};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The roles of a session that is no helper, reviewer or one-shot run.
const MAIN: [&str; 4] = ["dispatcher", "worker", "direct", "launched"];

pub(crate) fn stamp(text: &str, bound: bool) -> Option<i128> {
    let d = text.parse::<toml::value::Datetime>().ok()?;
    let date = d.date?;
    let offset = match d.offset {
        Some(toml::value::Offset::Custom { minutes }) => minutes,
        None if !bound => return None,
        _ => 0,
    };
    let day =
        time::Date::from_calendar_date(i32::from(date.year), date.month.try_into().ok()?, date.day)
            .ok()?;
    let instant = if let Some(t) = d.time {
        day.with_hms_nano(t.hour, t.minute, t.second, t.nanosecond)
            .ok()?
    } else {
        day.midnight()
    };
    Some(instant.assume_utc().unix_timestamp_nanos() - i128::from(offset) * 60_000_000_000)
}

fn time(event: &Event) -> Option<i128> {
    stamp(event.timestamp.as_deref()?, false)
}

struct Interval {
    since: i128,
    until: i128,
}

impl Interval {
    fn week(&self, time: Option<i128>) -> Option<String> {
        let time = time.filter(|n| (self.since..self.until).contains(n))?;
        Some(format!(
            "W{}",
            (time - self.since) / 604_800_000_000_000 + 1
        ))
    }
}

#[derive(Default)]
struct Cell {
    sessions: BTreeSet<usize>,
    requests: usize,
    input: u128,
    output: u128,
    missing_input: bool,
    missing_output: bool,
    unknown_id: bool,
    peak: Option<u64>,
    compactions: usize,
    limit_hits: usize,
}

fn workspace(d: &Details) -> &str {
    d.cwd
        .as_ref()
        .and_then(|p| p.file_name()?.to_str())
        .unwrap_or("")
}

/// The logs outlive the workspace and its saved state, so only the worker name is left to name the planet.
fn classify<'a>(d: &Details, plots: &[&'a str], names: &Names) -> (&'a str, &'static str) {
    let name = workspace(d);
    let plot = plots
        .iter()
        .copied()
        .filter_map(|key| {
            let display = names.get(key).map(String::as_str);
            let start = planets::spelling(key, display);
            let long = |start: &str| {
                let rest = name.strip_prefix(start)?;
                (rest.is_empty() && start == key || rest.starts_with('-')).then_some(start.len())
            };
            Some((long(&start).max(long(key))?, key))
        })
        .max()
        .map_or("unknown", |(_, key)| key);
    let role = d.role.unwrap_or(if plot == "unknown" {
        "unknown"
    } else if name != plot {
        "launched"
    } else if plot == "slopmeister" {
        "dispatcher"
    } else {
        "direct"
    });
    (plot, role)
}

/// The runs of one week whose only answer was a usage limit.
#[derive(Default, Serialize)]
struct Limited {
    runs: Vec<Value>,
    unnamed: usize,
}

/// A task name leaves the census only when it holds no client ID in any case or with any separator.
fn named(plot: &str, name: &str, client_ids: Option<&BTreeSet<String>>) -> bool {
    let dashed = |text: &str| {
        let text = text.to_lowercase();
        let words = text.split(|c: char| !c.is_alphanumeric());
        let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
        format!("-{}-", words.join("-"))
    };
    let name = dashed(name);
    plot != "unknown"
        && client_ids.is_some_and(|ids| !ids.iter().any(|id| name.contains(&dashed(id))))
}

/// What one log adds beside `Details`, read in the same pass.
#[derive(Default)]
struct Log {
    prompts: prompts::Prompts,
    calls: vault::Calls,
    stops: stops::Stops,
    failures: failures::Failures,
}

/// The counts, and status 1 when a source exists but could not be read.
pub(crate) fn run(m: &ArgMatches) -> Result<(u8, Value), String> {
    if m.get_flag("used") {
        return uses::run(m);
    }
    if m.contains_id("add") {
        return Err("--add needs --used".into());
    }
    let root = std::env::var_os("SLOPMEISTER_VAULT")
        .filter(|p| !p.is_empty())
        .map_or_else(
            || Ok::<_, String>(usage::home(m)?.join(".slopmeister/vault")),
            |p| Ok(PathBuf::from(p)),
        )?;
    let counts = count(m, vault::client_fields(&root))?;
    let roots = counts["coverage"]["source_roots"].as_object();
    let roots = roots.into_iter().flatten();
    let lost = roots.filter(|(_, state)| *state == "unreadable");
    let lost: Vec<_> = lost.map(|(name, _)| name.as_str()).collect();
    if !lost.is_empty() {
        eprintln!("census incomplete, cannot read: {}", lost.join(", "));
    }
    Ok((u8::from(!lost.is_empty()), counts))
}

fn count(m: &ArgMatches, client_ids: Option<BTreeSet<String>>) -> Result<Value, String> {
    let arg = |k: &str| m.get_one::<String>(k).map(String::as_str);
    let home = usage::home(m)?;
    let since = arg("since")
        .and_then(|s| stamp(s, true))
        .ok_or("invalid --since")?;
    let until = arg("until")
        .and_then(|s| stamp(s, true))
        .filter(|n| *n > since)
        .ok_or("invalid --until")?;
    let host = arg("host").unwrap_or("local");
    let declared;
    let plots: Vec<_> = if let Some(names) = arg("plots") {
        names.split(',').filter(|s| !s.is_empty()).collect()
    } else {
        declared = crate::plots::load(&crate::plots::root())?;
        declared.keys().map(String::as_str).collect()
    };
    let names = planets::installed().unwrap_or_else(|e| {
        eprintln!("census counts without display names: {e}");
        Names::new()
    });
    let limits = policy::thresholds(arg("thresholds"))?;
    let notes = policy::summary(m.get_many::<String>("notes-root").into_iter().flatten())?;
    let interval = Interval { since, until };
    let mut messages = prompts::Messages::default();
    let mut vault = vault::Vault::new(client_ids.clone());
    let mut stops = BTreeMap::<_, BTreeMap<_, BTreeMap<_, usize>>>::new();
    let mut failures = BTreeMap::<_, BTreeMap<_, BTreeMap<_, BTreeMap<_, usize>>>>::new();
    let mut old_words = failures.clone();
    let mut failed = BTreeSet::new();
    let mut limited = BTreeMap::<_, Limited>::new();
    let mut decisions = policy::Decisions::default();
    let mut groups = BTreeMap::new();
    let mut undated = 0;
    let mut files = 0;
    let mut missing = 0;
    let mut unknown = 0;
    let mut missing_output = 0;
    let each = |log: &mut Log, tool: &str, row: &Value, d: &Details| {
        log.prompts.observe(tool, row, d);
        log.calls.observe(tool, row, d);
        log.stops.observe(tool, row, d);
        log.failures.observe(tool, row);
    };
    let visit = |tool: &str, path: &Path, _, d: Details, log: Log| {
        files += 1;
        let (plot, role) = classify(&d, &plots, &names);
        if MAIN.contains(&role) {
            decisions.record(tool, &d, since, until, &limits)
        }
        messages.add(&log.prompts, &d, &interval);
        vault.add((tool, path), (plot, role), log.calls, &interval);
        for (time, cause) in log.stops.0 {
            if let Some(week) = interval.week(time) {
                let plots = stops.entry(week).or_default();
                *plots.entry(plot).or_default().entry(cause).or_default() += 1;
            }
        }
        for failure in log.failures.0 {
            let (week, kind) = (interval.week(failure.time), failure.kind);
            let counts = match failure.renamed {
                true => &mut old_words,
                false => &mut failures,
            };
            if let Some(week) = week
                && failed.insert((tool.to_owned(), failure))
            {
                let tools = counts.entry(week).or_default();
                let plots = tools.entry(tool.to_owned()).or_default();
                let kinds = plots.entry(plot).or_default();
                *kinds.entry(kind).or_default() += 1;
            }
        }
        let task = workspace(&d).to_owned();
        let mut limit = None;
        let mut answered = false;
        for event in d.events {
            let time = time(&event);
            if time.is_none() {
                undated += usize::from(event.kind == Kind::Request);
            }
            let Some(week) = interval.week(time) else {
                continue;
            };
            match event.kind {
                Kind::Request => answered = true,
                Kind::Limit if limit.is_none() => limit = Some(week.clone()),
                _ => (),
            }
            let key = (
                tool.to_owned(),
                event.model.unwrap_or_else(|| "unknown".into()),
                plot,
                role,
                week,
            );
            let c = groups.entry(key).or_insert_with(Cell::default);
            // A Claude limit is no work, so it adds no session.
            if tool != "claude" || event.kind != Kind::Limit {
                c.sessions.insert(files);
            }
            match event.kind {
                Kind::Compaction => c.compactions += 1,
                Kind::Limit => c.limit_hits += 1,
                Kind::Request => {
                    c.requests += 1;
                    c.unknown_id |= !event.known;
                    unknown += usize::from(!event.known);
                    c.missing_input |= event.input.is_none();
                    missing += usize::from(event.input.is_none());
                    c.missing_output |= event.output.is_none();
                    missing_output += usize::from(event.output.is_none());
                    c.input += u128::from(event.input.unwrap_or(0));
                    c.output += u128::from(event.output.unwrap_or(0));
                    c.peak = c.peak.max(event.input)
                }
            }
        }
        // A helper or an approval reviewer belongs to the run that started it.
        if let Some(week) = limit.filter(|_| !answered && !matches!(role, "subagent" | "review")) {
            let week = limited.entry(week).or_default();
            if named(plot, &task, client_ids.as_ref()) {
                week.runs.push(json!({"host":host,"task":task}));
            } else {
                week.unnamed += 1;
            }
        }
    };
    let mut coverage = usage::scan(&home, Some(since), each, visit);
    coverage["undated_usage_records"] = undated.into();
    coverage["unknown_input_records"] = missing.into();
    coverage["unknown_output_records"] = missing_output.into();
    coverage["unknown_request_identity_records"] = unknown.into();
    let mut cells = Vec::new();
    for ((tool, model, plot, role, week), c) in groups {
        let input = (!c.unknown_id && !c.missing_input)
            .then(|| u64::try_from(c.input).ok())
            .flatten();
        let output = (!c.unknown_id && !c.missing_output)
            .then(|| u64::try_from(c.output).ok())
            .flatten();
        let mean = input
            .filter(|_| c.requests > 0)
            .map(|n| (n as f64 / c.requests as f64).round_ties_even() as u64);
        cells.push(json!({"host":host,"client":tool,"model":model,"plot":plot,"role":role,"week":week,
            "sessions":c.sessions.len(),"usage_records":c.requests,"requests":(!c.unknown_id).then_some(c.requests),
            "input":input,"output":output,"peak_context":input.and(c.peak),"mean_context":mean,
            "compactions":c.compactions,"limit_hits":c.limit_hits}));
    }
    Ok(
        json!({"schema":2,"host":host,"interval":[arg("since"),arg("until")],"cells":cells,"coverage":coverage,"files":files,"decisions":decisions.report(limits),"notes_bytes":notes,
            "stops":stops,"failures":failures,"old_words":old_words,"limit_only_runs":limited,"messages":messages.report(),"vault":vault.report()}),
    )
}
