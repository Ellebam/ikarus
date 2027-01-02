//! Whole stretches of work as the watch sees them every two minutes, each with what was true.
use super::command::{PR_CHECKS, REVIEW};
use super::progress::{Member, Progress};
use super::*;

const MIDNIGHT: u64 = 20_833 * 24 * 60 * MINUTE;
const SESSION: &str = "00000000-0000-0000-0000-000000000001";

fn at(minute: u64) -> u64 {
    MIDNIGHT + minute * MINUTE
}

/// The app shows this state since that minute, and the last file is from the other one.
fn seen(now: u64, state: &str, since: u64, file: u64) -> Value {
    let agent = json!({"agentType":"codex","orcaSessionId":SESSION,"hasLivePty":true,"state":state,"agentWait":null,
        "lastAssistantMessage":format!("answer {since}"),"stateStartedAt":at(since),"updatedAt":at(since)});
    let mut row = row("/work", "", &agent, at(now));
    for (key, value) in [
        ("activityRead", json!(true)),
        ("compactions", json!(0)),
        ("waiting", json!(false)),
        ("workAt", json!(at(file))),
        ("runningCommand", Value::Null),
    ] {
        row[key] = value;
    }
    row
}
fn busy(now: u64, file: u64) -> Value {
    seen(now, "working", 0, file)
}
/// A file every five minutes.
fn steady(now: u64) -> Value {
    busy(now, now / 5 * 5)
}
fn with(mut row: Value, key: &str, value: Value) -> Value {
    row[key] = value;
    row
}
fn command(row: Value, name: &str, minutes: u64, cpu: u64) -> Value {
    let command = json!({"name":name,"ageSeconds":minutes * 60,"cpuMs":cpu});
    with(row, "runningCommand", running_command(&command))
}
fn waits(now: u64, since: u64, line: &str) -> Value {
    let row = with(seen(now, "done", since, since), "waiting", json!(true));
    with(
        with(row, "notesAt", json!(at(since))),
        "waitingOn",
        json!(line),
    )
}
/// The app lists no agent there. `ended` says that its program is known to be gone.
fn gone(file: u64, ended: bool) -> Value {
    let row = with(busy(file, file), "state", json!(ORPHAN));
    with(row, "ended", json!(ended))
}

/// Its app is closed or does not answer, so the watch has no row for it.
fn closed() -> Value {
    json!({"state":"unknown"})
}

struct History {
    name: &'static str,
    /// Since when nothing goes on, and how many minutes later somebody has to know it.
    stuck: Option<(u64, u64)>,
    seen: fn(u64) -> Value,
}

const HISTORIES: [History; 20] = [
    History {
        name: "writes a file every five minutes",
        stuck: None,
        seen: steady,
    },
    History {
        name: "writes nothing but its notes",
        stuck: None,
        seen: |m| with(busy(m, 0), "notesAt", json!(at(m / 12 * 12))),
    },
    History {
        name: "runs a test for 50 minutes and thinks for ten more",
        stuck: None,
        seen: |m| match m {
            20..70 => command(busy(m, 20), "cargo", m - 20, (m - 20) * 9000),
            70..80 => busy(m, 20),
            _ => steady(m),
        },
    },
    History {
        name: "waits 30 minutes for a review that uses no processor time",
        stuck: None,
        seen: |m| match m {
            20..50 => command(busy(m, 20), REVIEW, m - 20, 0),
            _ => steady(m),
        },
    },
    History {
        name: "waits 55 minutes for the checks of its pull request",
        stuck: None,
        seen: |m| match m {
            20..75 => command(busy(m, 20), PR_CHECKS, m - 20, 200),
            _ => steady(m),
        },
    },
    History {
        name: "sleeps ten minutes again and again",
        stuck: None,
        seen: |m| match m {
            20..100 => command(busy(m, 20), "sleep", m % 10, 0),
            _ => steady(m),
        },
    },
    History {
        name: "waits with a time in its notes and goes on before it",
        stuck: None,
        seen: |m| match m {
            30..110 => waits(m, 30, "- Waiting on: full test, look again 02:00 UTC"),
            _ => steady(m),
        },
    },
    History {
        name: "waits for an answer of the person",
        stuck: None,
        seen: |m| match m {
            30..170 => with(seen(m, "waiting", 30, 30), "wait", json!("interactive")),
            _ => steady(m),
        },
    },
    History {
        name: "ends its turn and gets the next order after 18 minutes",
        stuck: None,
        seen: |m| match m {
            30..48 => seen(m, "done", 30, 30),
            _ => steady(m),
        },
    },
    History {
        name: "cannot be read for 40 minutes and works all the time",
        stuck: None,
        seen: |m| match m {
            30..70 => with(steady(m), "activityRead", json!(false)),
            _ => steady(m),
        },
    },
    History {
        name: "is restarted and away for four minutes",
        stuck: None,
        seen: |m| match m {
            30..34 => gone(30, true),
            _ => steady(m),
        },
    },
    History {
        name: "works on while its app is closed for 40 minutes",
        stuck: None,
        seen: |m| match m {
            30..70 => closed(),
            _ => steady(m),
        },
    },
    History {
        name: "stops in the middle of a turn",
        stuck: Some((30, 17)),
        seen: |m| busy(m, m.min(30) / 5 * 5),
    },
    History {
        name: "stops while its first looks fail",
        stuck: Some((30, 17)),
        seen: |m| {
            let row = busy(m, m.min(30) / 5 * 5);
            with(row, "activityRead", json!(!(32..40).contains(&m)))
        },
    },
    // Nobody can know it before the app is open again, and then it can get the full time once more.
    History {
        name: "stops while its app is closed",
        stuck: Some((30, 47)),
        seen: |m| match m {
            32..60 => closed(),
            _ => busy(m, m.min(30) / 5 * 5),
        },
    },
    History {
        name: "ends its turn and nobody reads it",
        stuck: Some((30, 22)),
        seen: |m| match m {
            30.. => seen(m, "done", 30, 30),
            _ => steady(m),
        },
    },
    History {
        name: "runs a command that hangs",
        stuck: Some((30, 24)),
        seen: |m| match m {
            30.. => command(busy(m, 30), "cargo", m - 30, 0),
            _ => steady(m),
        },
    },
    History {
        name: "waits for something that does not come",
        stuck: Some((90, 2)),
        seen: |m| match m {
            30.. => waits(m, 30, "- Waiting on: full test, look again 01:30 UTC"),
            _ => steady(m),
        },
    },
    History {
        name: "vanishes from the list of the app",
        stuck: Some((30, 17)),
        seen: |m| match m {
            30.. => gone(30, false),
            _ => steady(m),
        },
    },
    History {
        name: "loses its program",
        stuck: Some((30, 7)),
        seen: |m| match m {
            30.. => gone(30, true),
            _ => steady(m),
        },
    },
];

/// The minutes of three hours in which the watch tells somebody.
fn told(history: &History) -> Vec<u64> {
    let w = Member {
        host: "local".into(),
        workspace: "/work".into(),
        session: SESSION.into(),
        since: at(0),
        nudged: 0,
    };
    let mut p = Progress::default();
    p.since = w.since;
    let mut told = vec![];
    for minute in (0..180).step_by(2) {
        let (row, t) = ((history.seen)(minute), at(minute));
        let wait = p.wait(&w, &row, t).map(|_| "wait-over");
        for review in [wait, p.stall(&w, &row, t)].into_iter().flatten() {
            p.sent(review, t);
            told.push(minute);
        }
        // The next look is another run of the program.
        let saved = p.record(&w);
        p = Progress::load_row(&saved).unwrap();
        p.keep_wait(Some(&saved));
    }
    told
}

#[test]
fn no_history_has_a_missed_or_a_false_alarm() {
    let (mut missed, mut wrong, mut stuck) = (vec![], vec![], 0);
    for history in &HISTORIES {
        let told = told(history);
        println!("{:?} {told:?} {}", history.stuck, history.name);
        let from = history.stuck.map_or(u64::MAX, |(from, _)| from);
        if told.iter().any(|m| *m < from) {
            wrong.push(history.name);
        }
        if let Some((from, time)) = history.stuck {
            stuck += 1;
            if !told.iter().any(|m| (from..=from + time).contains(m)) {
                missed.push(history.name);
            }
        }
    }
    println!(
        "{} histories, {stuck} stuck, {} missed, {} false",
        HISTORIES.len(),
        missed.len(),
        wrong.len()
    );
    assert!(
        missed.is_empty() && wrong.is_empty(),
        "missed {missed:?}, false {wrong:?}"
    );
}
