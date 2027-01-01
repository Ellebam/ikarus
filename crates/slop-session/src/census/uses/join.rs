//! The result as it is printed, and the same result read back from the other computer.

use super::{
    Count, Coverage, Part,
    lists::{AGENTS, KINDS, Kind, Lists},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    ops::Range,
    path::Path,
};

const LARGEST: u64 = 16 * 1024 * 1024;
const COMPUTERS: [&str; 2] = ["mac", "linux"];
const STATES: [&str; 3] = ["present", "missing", "unreadable"];
const SOURCES: [&str; 5] = ["claude", "codex", "orca", "agy", "opencode"];

const NOTES: [&str; 8] = [
    "not_used means that no agent used it in a session log that could be read, and that no hook and no service that we can see starts it.",
    "Calls by hand, by timers and by scripts are in no session log and not in these numbers. The same is true for what Ikarus and Orca call themselves.",
    "not_seen names commands without a count that something outside the logs starts or that cannot run on the counted computers.",
    "failed is a failed or refused call that only this command can have ended. unclear is a call whose own end the log does not show, such as in the middle of a script, so failed is the least number.",
    "A call in a loop counts once. A call that only asks for help does not count.",
    "unknown counts words that are in no list. For skills it has the typed words that start with a slash, too. other_skills is the number of different skills outside our list.",
    "Orca leaves some commands out of its own list. Those of version 1.4.329 are known here, a newer one counts as unknown.",
    "The sessions of OpenCode are counted, the commands in them are not.",
];

/// A number for each computer and the sum.
type Row = BTreeMap<String, Count>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    schema: u8,
    list: String,
    span: [String; 2],
    computers: Vec<String>,
    /// Without it a name in not_used can stand in a log that nobody could read.
    complete: bool,
    notes: Vec<String>,
    /// With the unknown words.
    totals: BTreeMap<String, Row>,
    used: BTreeMap<String, BTreeMap<String, Row>>,
    unknown: BTreeMap<String, Row>,
    not_used: BTreeMap<String, Vec<String>>,
    not_seen: BTreeMap<String, String>,
    other_skills: BTreeMap<String, u64>,
    coverage: BTreeMap<String, Coverage>,
}

const LIST: &str = "real use";
const STARTED: &str = "a hook or a service starts it";

fn row<'a>(counts: impl Iterator<Item = (&'a str, Count)>) -> Row {
    let mut row = Row::new();
    for (computer, count) in counts {
        row.insert(computer.into(), count);
        row.entry("sum".into()).or_default().add(count);
    }
    row
}

pub(super) fn report(span: [&str; 2], parts: &BTreeMap<&str, Part>, lists: &Lists) -> Value {
    let mut report = Report {
        schema: 1,
        list: LIST.into(),
        span: span.map(String::from),
        computers: parts.keys().map(|name| (*name).into()).collect(),
        complete: !parts.values().any(|part| part.coverage.incomplete()),
        notes: NOTES.map(String::from).into(),
        totals: BTreeMap::new(),
        used: BTreeMap::new(),
        unknown: BTreeMap::new(),
        not_used: BTreeMap::new(),
        not_seen: BTreeMap::new(),
        other_skills: BTreeMap::new(),
        coverage: BTreeMap::new(),
    };
    for (computer, part) in parts {
        let computer = (*computer).to_owned();
        report
            .other_skills
            .insert(computer.clone(), part.other_skills);
        report.coverage.insert(computer, part.coverage.clone());
    }
    for (kind, label) in KINDS {
        let of = |part: &Part, name: &str| {
            let names = part.used.get(&kind);
            names
                .and_then(|names| names.get(name))
                .copied()
                .unwrap_or_default()
        };
        let mut used = BTreeMap::new();
        let mut not_used = Vec::new();
        for name in &lists.names[&kind] {
            let row = row(parts
                .iter()
                .map(|(computer, part)| (*computer, of(part, name))));
            if row["sum"].used > 0 {
                used.insert(name.clone(), row);
            } else if let Some(reason) = reason(kind, name, parts, lists) {
                report
                    .not_seen
                    .insert(format!("{label} {name}"), reason.into());
            } else {
                not_used.push(name.clone());
            }
        }
        let unknown = |part: &Part| part.unknown.get(&kind).copied().unwrap_or_default();
        let totals = row(parts.iter().map(|(computer, part)| {
            let mut total = unknown(part);
            for count in part.used.get(&kind).into_iter().flat_map(BTreeMap::values) {
                total.add(*count);
            }
            (*computer, total)
        }));
        let unknown = row(parts
            .iter()
            .map(|(computer, part)| (*computer, unknown(part))));
        report.used.insert(label.into(), used);
        report.not_used.insert(label.into(), not_used);
        report.totals.insert(label.into(), totals);
        report.unknown.insert(label.into(), unknown);
    }
    json!(report)
}

/// Why a name without a count is not called unused.
fn reason(
    kind: Kind,
    name: &str,
    parts: &BTreeMap<&str, Part>,
    lists: &Lists,
) -> Option<&'static str> {
    let started = format!("{} {name}", label(kind));
    if parts.values().any(|part| part.started.contains(&started)) {
        return Some(STARTED);
    }
    let on = lists.only.get(name).filter(|_| kind == Kind::Ikarus);
    if on.is_some_and(|on| !on.iter().any(|system| parts.contains_key(&**system))) {
        return Some("it does not run on the counted computers");
    }
    let lost = |part: &Part| {
        part.coverage
            .sources
            .get(name)
            .is_some_and(|s| s == "unreadable")
    };
    (kind == Kind::Agents && parts.values().any(lost)).then_some("its logs could not be read")
}

pub(super) fn label(kind: Kind) -> &'static str {
    let mut kinds = KINDS.iter();
    kinds.find(|row| row.0 == kind).map_or("", |row| row.1)
}

/// The result of the other computer. Any difference from what this command writes is refused.
pub(super) fn read(
    path: &Path,
    span: &Range<i128>,
    lists: &Lists,
) -> Result<(&'static str, Part), String> {
    let mut text = String::new();
    if !path.is_file() {
        return Err("cannot read the file of --add".into());
    }
    let file = std::fs::File::open(path).map_err(|_| "cannot read the file of --add")?;
    file.take(LARGEST)
        .read_to_string(&mut text)
        .map_err(|_| "cannot read the file of --add")?;
    let value: Value = serde_json::from_str(&text).map_err(|_| "--add is no result of --used")?;
    // `--json` puts the result in an envelope.
    let value = match value.get("result") {
        Some(result) => result.clone(),
        None => value,
    };
    let report: Report = serde_json::from_value(value)
        .ok()
        .filter(|report: &Report| report.schema == 1 && report.list == LIST)
        .ok_or("--add is no result of --used")?;
    let stamps = report
        .span
        .each_ref()
        .map(|text| crate::census::stamp(text, true));
    if stamps != [Some(span.start), Some(span.end)] {
        return Err("--add has another span of days".into());
    }
    let computer = COMPUTERS
        .into_iter()
        .find(|name| report.computers == [*name])
        .ok_or("--add takes the result of one computer")?;
    let part = part(report, computer, lists).ok_or("the numbers in --add do not add up")?;
    Ok((computer, part))
}

/// No real number is larger, and sums of such numbers fit.
const MOST: u64 = u32::MAX as u64;

fn part(report: Report, computer: &str, lists: &Lists) -> Option<Part> {
    // The row has this computer and the same sum.
    let only = |row: &Row| {
        let count = *row.get(computer)?;
        let fits = count.used <= MOST && count.failed.checked_add(count.unclear)? <= count.used;
        (fits && row.len() == 2 && row.get("sum") == Some(&count)).then_some(count)
    };
    let alone = |mut keys: BTreeSet<&String>| {
        keys.pop_first().is_some_and(|key| key == computer) && keys.is_empty()
    };
    if !alone(report.other_skills.keys().collect()) || !alone(report.coverage.keys().collect()) {
        return None;
    }
    let mut part = Part {
        other_skills: report.other_skills[computer],
        coverage: report.coverage[computer].clone(),
        ..Part::default()
    };
    let coverage = &part.coverage;
    let numbers = [
        part.other_skills,
        coverage.logs_read,
        coverage.unread_files,
        coverage.skipped_rows,
        coverage.calls_without_text,
        coverage.calls_without_time,
        coverage.opencode_sessions,
    ];
    if numbers.iter().any(|number| *number > MOST) {
        return None;
    }
    let states = &coverage.sources;
    if !states
        .iter()
        .all(|(source, state)| SOURCES.contains(&&**source) && STATES.contains(&&**state))
    {
        return None;
    }
    let labels: Vec<_> = KINDS.iter().map(|row| row.1).collect();
    let known = |key: &String| labels.contains(&&**key);
    if !report
        .totals
        .keys()
        .chain(report.used.keys())
        .chain(report.unknown.keys())
        .all(known)
    {
        return None;
    }
    for (kind, label) in KINDS {
        let unknown = only(report.unknown.get(label)?)?;
        let mut total = unknown;
        part.unknown.insert(kind, unknown);
        for (name, row) in report.used.get(label)? {
            let count = only(row).filter(|count| count.used > 0)?;
            total.add(count);
            if lists.has(kind, name) {
                part.count(kind, name, count);
            } else {
                part.unknown.entry(kind).or_default().add(count);
            }
        }
        if only(report.totals.get(label)?)? != total {
            return None;
        }
    }
    let agents = part.used.get(&Kind::Agents);
    let opencode = agents.and_then(|agents| agents.get(AGENTS[3]));
    if opencode.map_or(0, |count| count.used) != part.coverage.opencode_sessions {
        return None;
    }
    let started = report
        .not_seen
        .into_iter()
        .filter(|(_, reason)| reason == STARTED);
    part.started = started.map(|(name, _)| name).collect();
    Some(part)
}
