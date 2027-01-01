//! Which planet asks, and which fields beside its own are open.
use serde_json::{Value, json};
use slop_core::{
    app, hex,
    paths::{self, Paths},
    release::Digest,
    state,
    validate::is_slug,
};
use std::{collections::BTreeSet, fs, os::unix::fs::MetadataExt, path::Path};

/// Who asks, by the folder of the question. Anybody can go to another folder, so this is a rule and no lock.
#[derive(Default)]
pub(super) struct Asker {
    pub planets: Vec<String>,
    /// Whether the list of bots opens every planet to it, one for each question.
    pub all: bool,
}

/// The bot or the workspace around `cwd`. In the home of a bot only the record of the bot counts, and a folder below
/// it belongs to nobody. The error says what is wrong with the record, or nothing when this folder has no planet.
pub(super) fn asking(paths: &Paths, home: &Path, cwd: &Path) -> Result<Asker, Option<String>> {
    let bots = app::orca().bots(&home.canonicalize().unwrap_or_default());
    let Ok(name) = cwd.strip_prefix(&bots) else {
        let planets = vec![workspace(cwd).ok_or(None)?];
        return Ok(Asker {
            planets,
            all: false,
        });
    };
    if name.components().count() != 1 {
        return Err(None);
    }
    let dir = app::orca().bots(home).join(name);
    let file = dir.join(".slop/bot.json");
    let bytes = private(&dir.join(".slop")).then(|| paths::read_mode(&file, 65536, 0o077).ok());
    let bytes = bytes.flatten().ok_or(None)?;
    // A bot has to notice both faults, or it works on with half an answer.
    let old = "because the record of this bot is out of date, run ikarus install if the list of bots still names it \
               for this computer";
    let sum = receipt(paths, &file).ok_or_else(|| Some(old.to_owned()))?;
    if sum != hex::sha256(&bytes) {
        return Err(Some(edited(&name.to_string_lossy())));
    }
    let record: Value = serde_json::from_slice(&bytes).map_err(|_| None)?;
    // An install leaves the record of a bot that has left the list, so only the checksum of the list tells.
    if list(paths).is_none_or(|sum| record["manifest"] != sum) || !lives(&dir, &record) {
        return Err(Some(old.to_owned()));
    }
    bot(&record).ok_or(None)
}

fn edited(bot: &str) -> String {
    let bot = bot.replace(char::is_control, "?").replace('\'', "'\\''");
    let bots = &app::orca().bots;
    format!(
        "because the record of this bot does not match its install, put it back with \
         ikarus install --reset '{bots}/{bot}/.slop/bot.json'"
    )
}

/// The checksum of the record as the install wrote it. `op` asks the same, in its own words for each fault.
fn receipt(paths: &Paths, file: &Path) -> Option<String> {
    let ledger: Value = state::load(&paths.state().join("install.json")).ok()?;
    let sum: Vec<u8> = serde_json::from_value(ledger["files"][file.to_str()?].clone()).ok()?;
    Some(hex::encode(&sum))
}

/// The checksum of the present list of bots, which a linked checkout keeps one folder deeper.
fn list(paths: &Paths) -> Option<String> {
    let root = paths.overlay_root().ok()?;
    let names = ["slop/bots.toml", "bots.toml"].map(|name| root.join(name));
    let sum = names.iter().find_map(|file| Digest::of(file).ok())?;
    Some(sum.as_str().to_owned())
}

/// Whether the bot of this record still lives here.
fn lives(dir: &Path, record: &Value) -> bool {
    let app = crate::drive::read(&dir.join("bot.json"), 65536).ok();
    let app: Option<Value> = app.and_then(|text| serde_json::from_str(&text).ok());
    let id = record["id"].as_str().filter(|id| !id.is_empty());
    id.is_some_and(|id| app.is_some_and(|app| app["id"] == id))
}

/// What the list of bots gives this one. A record of an older release names no planets.
fn bot(record: &Value) -> Option<Asker> {
    let planet = |p: &Value| p.as_str().filter(|p| is_slug(p, 64)).map(str::to_owned);
    let planets = record["plots"].as_array()?.iter().map(planet);
    Some(Asker {
        planets: planets.collect::<Option<_>>()?,
        all: record["search_all_planets"] == true,
    })
}

/// Whether this name is a planet of this computer with notes. A field without a planet stays closed.
pub(super) fn exists(paths: &Paths, root: &Path, name: &str) -> bool {
    let file = Path::new("plots").join(name).join("plot.toml");
    let notes = root.join("fields").join(name).symlink_metadata();
    is_slug(name, 64)
        && paths.overlay_root().is_ok_and(|p| p.join(file).is_file())
        && notes.is_ok_and(|m| m.is_dir())
}

fn private(dir: &Path) -> bool {
    dir.symlink_metadata().is_ok_and(|m| {
        m.is_dir() && m.uid() == rustix::process::getuid().as_raw() && m.mode() & 0o077 == 0
    })
}

/// The planet in the record of the workspace around `cwd`.
fn workspace(cwd: &Path) -> Option<String> {
    let record = record(cwd)?;
    let plot = record["plot"].as_str().filter(|p| is_slug(p, 64))?;
    Some(plot.to_owned())
}

/// Whether the worker of the workspace around `cwd` was started without notes.
pub(crate) fn without_notes(cwd: &Path) -> bool {
    record(cwd).is_some_and(|record| record["mainframe"] == false)
}

/// The record of the workspace around `cwd`. Words, options and variables have no say, so nothing here asks Git,
/// whose answer follows its variables.
fn record(cwd: &Path) -> Option<Value> {
    let found = |ws: &&Path| {
        [".git", ".slopmeister-config"]
            .iter()
            .any(|name| ws.join(name).symlink_metadata().is_ok())
    };
    let ws = cwd.ancestors().find(found)?;
    let git = ws.join(".git");
    let dir = match git.symlink_metadata() {
        Err(_) => ws.join(".slopmeister-config"),
        Ok(m) if m.is_dir() => git.join("slopmeister-config"),
        Ok(m) if m.is_file() && m.len() < 4096 => {
            let text = fs::read_to_string(&git).ok()?;
            let dir = ws.join(text.trim_end().strip_prefix("gitdir: ")?);
            dir.canonicalize().ok()?.join("slopmeister-config")
        }
        Ok(_) => return None,
    };
    if !private(&dir) {
        return None;
    }
    let record: Value = state::load(&dir.join("state.json")).ok()?;
    (record["version"] == 3 && record["worktree"] == json!(ws)).then_some(record)
}

/// The headings of the list of own projects.
const OWN: &[&str] = &[
    "## Own projects",
    "## Own projects and the operator's own work",
];

/// The cells of a row. An escaped bar belongs to its cell.
fn cells(row: &str) -> Vec<String> {
    let row = row.replace(r"\|", " ");
    row.split('|').map(|c| c.trim().to_owned()).collect()
}

/// The IDs in the first table directly below the heading of the own projects that no other table names. Only the
/// plain form of the list opens a field, and every other spelling keeps it closed.
pub(super) fn open(root: &Path) -> BTreeSet<String> {
    let text = crate::drive::read(&root.join("fields/_INDEX.md"), 16 * 1024 * 1024);
    let text = text.unwrap_or_default();
    // An example, a remark or HTML could have the look of a list.
    let marked = ["```", "~~~", "<!--", "%%"]
        .iter()
        .any(|m| text.contains(m));
    if marked || text.lines().any(|l| l.trim().starts_with('<')) {
        return BTreeSet::new();
    }
    let (mut rows, mut other) = (Vec::new(), BTreeSet::new());
    // Only blank lines may stand between the heading and its table, and only rows in it.
    let (mut before, mut inside, mut seen) = (false, false, false);
    for line in text.lines() {
        let row = line.starts_with('|');
        inside = row && (before || inside);
        before = before && line.trim().is_empty();
        if !seen && OWN.contains(&line.trim_end()) {
            (before, seen) = (true, true);
        }
        if inside {
            rows.push(line);
        } else if line.contains('|') {
            // Each word, because an ID can be formatted or part of a link.
            let line = line.replace('\\', "");
            let words = line.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            other.extend(words.map(str::to_lowercase));
        }
    }
    let mut rows = rows.into_iter().map(cells);
    let head = rows.next().unwrap_or_default();
    let below = rows.next().unwrap_or_default();
    let dashes = |c: &String| c.contains('-') && c.chars().all(|c| "-:".contains(c));
    if head.get(2).is_none_or(|c| c != "ID")
        || head.len() != below.len()
        || !below[1..below.len() - 1].iter().all(dashes)
    {
        return BTreeSet::new();
    }
    // Each line ends with a bar, so its last cell is empty.
    let closed =
        |row: &Vec<String>| row.len() == head.len() && row.last().is_some_and(|c| c.is_empty());
    if !closed(&head) || !closed(&below) {
        return BTreeSet::new();
    }
    rows.filter(closed)
        .map(|mut row| row.swap_remove(2))
        .filter(|id| is_slug(id, 64) && !other.contains(id))
        .collect()
}
