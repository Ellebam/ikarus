//! The answers of today for every command that agents and people really used. A changed answer turns a test red and
//! names the command. The rows are data in the folder beside this file, and `row.rs` says what each field means.

#[path = "used_commands/answer.rs"]
mod answer;
#[path = "used_commands/home.rs"]
mod home;
#[path = "used_commands/row.rs"]
mod row;

use home::{Place, Tools};
use row::Row;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

type Rows = BTreeMap<String, Row>;

const OURS: [(&str, &str); 5] = [
    ("start", include_str!("used_commands/start.toml")),
    ("work", include_str!("used_commands/work.toml")),
    ("notes", include_str!("used_commands/notes.toml")),
    ("computer", include_str!("used_commands/computer.toml")),
    ("services", include_str!("used_commands/services.toml")),
];
const OLD: &str = include_str!("used_commands/old.toml");
const SHARED: &str = include_str!("used_commands/shared.toml");
const APP: &str = include_str!("used_commands/app.toml");
const NAMES: &str = include_str!("used_commands/names.toml");

fn read(name: &str, text: &str) -> Rows {
    let tables: BTreeMap<String, toml::Table> =
        toml::from_str(text).unwrap_or_else(|e| panic!("{name}.toml: {e}"));
    let row = |(command, table): (String, _)| {
        let row = Row::new(&command, table);
        (command, row)
    };
    tables.into_iter().map(row).collect()
}

/// The exit code and the first lines of each command of Orca.
fn app() -> BTreeMap<String, (i32, String)> {
    toml::from_str(APP).unwrap()
}

fn ours() -> Rows {
    let mut all = Rows::new();
    for (name, text) in OURS {
        for (command, row) in read(name, text) {
            let twice = all.insert(command.clone(), row);
            assert!(twice.is_none(), "{command} has two rows");
        }
    }
    all
}

/// The used names of one kind, each once.
fn names(kind: &str) -> BTreeSet<String> {
    let lists: BTreeMap<String, Vec<String>> = toml::from_str(NAMES).unwrap();
    let names: BTreeSet<_> = lists[kind].iter().cloned().collect();
    assert_eq!(names.len(), lists[kind].len(), "a name stands twice");
    names
}

/// Runs the cases side by side and shows every wrong answer at once.
fn side_by_side<T: Sync>(cases: &[T], check: impl Fn(&T) -> Result<(), String> + Sync) {
    let next = AtomicUsize::new(0);
    let wrong = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(case) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(text) = check(case) {
                        wrong.lock().unwrap().push(text);
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(
        wrong.is_empty(),
        "{} of {} answers changed\n\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n\n")
    );
}

/// Asks each row in a terminal of Orca and in a plain one.
fn ask(rows: &Rows) {
    let tools = Tools::new();
    let cases: Vec<_> = rows
        .iter()
        .flat_map(|(name, row)| row.places().map(move |place| (name, row, place)))
        .collect();
    side_by_side(&cases, |(name, row, place)| row.check(name, *place, &tools));
}

#[test]
fn every_used_command_has_its_row() {
    let same = |rows: BTreeSet<String>, kind| {
        let used = names(kind);
        let lost: Vec<_> = used.difference(&rows).collect();
        let unknown: Vec<_> = rows.difference(&used).collect();
        assert!(
            lost.is_empty() && unknown.is_empty(),
            "{kind}: no row for {lost:?}, no used command for {unknown:?}"
        );
        rows.len()
    };
    assert_eq!(same(ours().into_keys().collect(), "ours"), 132);
    assert_eq!(same(read("old", OLD).into_keys().collect(), "old"), 11);
    assert_eq!(same(app().into_keys().collect(), "app"), 183);
}

#[test]
fn a_used_command_answers_as_today() {
    ask(&ours());
}

#[test]
fn an_old_name_answers_as_today() {
    ask(&read("old", OLD));
}

#[test]
fn a_shared_first_word_answers_as_today() {
    ask(&read("shared", SHARED));
}

#[test]
fn a_command_of_orca_is_refused_and_never_handed_on() {
    let app = app();
    let tools = Tools::new();
    let cases: Vec<_> = app
        .iter()
        .flat_map(|row| [Place::Terminal, Place::Plain].map(|place| (row, place)))
        .collect();
    side_by_side(&cases, |((name, (exit, first)), place)| {
        let words: Vec<_> = name.split(' ').collect();
        let home = tools.home(home::Kind::Empty);
        let seen = home.run(home.command(&tools.ikarus, *place).args(words), "");
        let lines = first.lines().count();
        let start: Vec<_> = seen.err.lines().take(lines).collect();
        let (start, calls) = (start.join("\n"), seen.calls.join("\n"));
        if seen.exit == Some(*exit) && start == *first && calls.is_empty() {
            return Ok(());
        }
        Err(format!(
            "ikarus {name} ({place:?})\n  expected: exit {exit}, no call of another program\n{first}\n  \
             actual: exit {:?}, calls [{calls}]\n{start}",
            seen.exit
        ))
    });
}
