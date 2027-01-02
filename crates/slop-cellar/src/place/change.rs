//! Makes, takes or moves the notes of this computer. Nothing of a person is ever deleted, and a run
//! that stops anywhere is finished by the next one.

use super::copy;
use crate::repo::{Repo, Result, date, fail, resolved, usage};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use serde_json::{Value, json};
use slop_core::{lock::Lock, names::NAMES, paths::Paths};
use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, MetadataExt, symlink},
    path::{Path, PathBuf},
    time::SystemTime,
};

const AGAIN: &str = "then run this command again";
const RUNNING: &str = "Agents that run now keep the old folder. Let them save their notes and end them, or start new ones after the move.";

const FIRST: [(&str, &[u8]); 4] = [
    ("README.md", include_bytes!("first/README.md")),
    ("fields/_INDEX.md", include_bytes!("first/_INDEX.md")),
    (
        "_system/guidelines/README.md",
        include_bytes!("../../../../examples/vault/_system/guidelines/README.md"),
    ),
    (
        "_system/guidelines/retrieval.md",
        include_bytes!("../../../../examples/vault/_system/guidelines/retrieval.md"),
    ),
];

/// Whether a folder has something in it. One that cannot be read is an error and never an empty one.
fn holds(folder: &Path) -> Result<bool> {
    match folder.read_dir() {
        Ok(mut entries) => Ok(entries.next().is_some()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(fail(&format!("cannot read {}: {e}", folder.display()))),
    }
}

/// What an unfinished run left: the copy that it made and, once that is complete, its checksum.
struct Pending(PathBuf);
impl Pending {
    fn read(&self) -> Value {
        let bytes = fs::read(&self.0).unwrap_or_default();
        serde_json::from_slice(&bytes).unwrap_or_default()
    }
    fn write(&self, value: &Value) -> Result<()> {
        self.write_at(value, None)
    }
    /// The time of the file says when the copy was complete, so a later line in it keeps that time.
    fn write_at(&self, value: &Value, time: Option<SystemTime>) -> Result<()> {
        let dir = self.0.parent().ok_or_else(usage)?;
        let tmp = tempfile::NamedTempFile::new_in(dir)?;
        fs::write(tmp.path(), value.to_string())?;
        if let Some(time) = time {
            tmp.as_file().set_modified(time)?;
        }
        tmp.as_file().sync_all()?;
        tmp.persist(&self.0).map_err(|e| e.error)?;
        Ok(())
    }
}

fn sum(tree: &copy::Tree) -> String {
    slop_core::hex::sha256(format!("{tree:?}"))
}

/// Something else keeps this folder the same elsewhere and would take a move for deleted notes.
fn synced(home: &Path, r: &Repo, folder: &Path) -> bool {
    let units = home.join(".config/systemd/user");
    let unit = |ext| units.join(format!("drive-sync-vault.{ext}")).exists();
    let feature = r
        .config
        .get("features.drive_sync")
        .and_then(|v| v.as_bool());
    r.mode == "drive"
        || feature == Some(true)
        || unit("timer")
        || unit("service")
        || folder.join(".stfolder").exists()
}

/// Whether the history belongs to these notes, also when a person moved them by hand.
fn known(r: &Repo) -> Result<bool> {
    let names = r.git(&["ls-tree", "-rz", "--name-only", "HEAD"])?;
    let all = names.split_terminator('\0').count();
    let gone = names
        .split_terminator('\0')
        .filter(|name| r.root.join(name).symlink_metadata().is_err());
    Ok(gone.count() * 100 <= all * 5)
}

/// Puts the link of the agents in place. A real folder there gets another name in the same step.
fn aim(link: &Path, place: &Path, pending: &Pending) -> Result<()> {
    if resolved(link)? == resolved(place)? {
        return Ok(());
    }
    let parent = link.parent().ok_or_else(usage)?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)?;
    let new = parent.join(".vault.ikarus-move");
    if new.is_symlink() {
        fs::remove_file(&new)?;
    }
    symlink(place, &new)?;
    let real = link.symlink_metadata().is_ok_and(|meta| meta.is_dir());
    if !real || !holds(link)? {
        if real {
            fs::remove_dir(link)?;
        }
        fs::rename(new, link)?;
        return Ok(());
    }
    let day = date("+%F")?;
    let old = (1..)
        .map(|n| match n {
            1 => parent.join(format!("vault.before-{day}")),
            _ => parent.join(format!("vault.before-{day}-{n}")),
        })
        // A run that stopped just before the exchange left this link.
        .find(|old| {
            old.symlink_metadata().is_err() || old.read_link().is_ok_and(|aim| aim == place)
        })
        .ok_or_else(usage)?;
    let mut left = pending.read();
    left["renamed"] = json!(old);
    let time = pending.0.metadata().and_then(|meta| meta.modified()).ok();
    pending.write_at(&left, time)?;
    fs::rename(new, &old)?;
    renameat_with(CWD, &old, CWD, link, RenameFlags::EXCHANGE).map_err(std::io::Error::from)?;
    Ok(())
}

/// Notes that an agent wrote into the old folder after the copy. New ones come along, the others are named.
fn late(old: &Path, place: &Path, since: &fs::Metadata) -> Result<String> {
    let (then, now) = (copy::tree(old)?, copy::tree(place)?);
    let (mut taken, mut differ) = (vec![], vec![]);
    for name in copy::only(&then, &now) {
        let meta = old.join(&name).symlink_metadata()?;
        // The copy does not touch the old folder, so only a later change has a later time here.
        if meta.is_dir() || (meta.ctime(), meta.ctime_nsec()) < (since.mtime(), since.mtime_nsec())
        {
            continue;
        }
        if now.contains_key(&name) || !meta.is_file() {
            differ.push(name.display().to_string());
            continue;
        }
        let note = place.join(&name);
        fs::create_dir_all(note.parent().ok_or_else(usage)?)?;
        fs::copy(old.join(&name), note)?;
        taken.push(name.display().to_string());
    }
    let mut told = String::new();
    if !taken.is_empty() {
        told.push_str(&format!(
            "\nWritten during the move and taken along: {}",
            taken.join(", ")
        ));
    }
    if !differ.is_empty() {
        told.push_str(&format!(
            "\nChanged during the move, look at them in the old folder: {}",
            differ.join(", ")
        ));
    }
    Ok(told)
}

/// The commands and the agents both use the new place from here on.
fn switch(r: &mut Repo, paths: &Paths, link: &Path, place: &Path, pending: &Pending) -> Result<()> {
    let set = r.config.get("paths.cellar").and_then(|v| v.as_str());
    let named = set.is_some_and(|set| Path::new(set) == place);
    r.root = place.to_owned();
    let bound = if r.dir.is_dir() {
        let bound = r.output(&["config", "--local", "--get", "core.worktree"])?;
        let text = String::from_utf8_lossy(&bound.stdout);
        bound.code == 0 && resolved(Path::new(text.trim_end()))? != resolved(place)?
    } else {
        false
    };
    // Between these steps the history names no folder, so a stop leaves no command without its notes.
    if bound {
        r.git(&["config", "--local", "--unset", "core.worktree"])?;
    }
    let name = place.to_str().filter(|s| !s.contains(char::is_control));
    let name = name.ok_or_else(|| fail("the name of this folder cannot be kept"))?;
    // A place that the settings give already needs no line in the file of a person.
    if !named {
        slop_core::config::set(paths, "paths", "cellar", name.into())?;
    }
    if r.dir.is_dir()
        && (bound
            || r.output(&["config", "--local", "--get", "core.worktree"])?
                .code
                != 0)
    {
        r.git(&["config", "--local", "core.worktree", name])?;
    }
    aim(link, place, pending)
}

pub(super) fn run(home: &Path, paths: &Paths, folder: &str) -> Result<String> {
    let new = std::path::absolute(folder)?;
    let link = home.join(".slopmeister/vault");
    let shown = new.display();
    for name in ["SLOPMEISTER_VAULT", "SLOP_CELLAR"] {
        let Some(value) = env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
        else {
            continue;
        };
        if value != link && resolved(&value)? != resolved(&new)? {
            return Err(fail(&format!(
                "{name} names {} and wins over the settings. Take it out of your shell, {AGAIN}",
                value.display()
            )));
        }
    }
    let mut r = Repo::load(paths)?;
    let (target, dir) = (resolved(&new)?, resolved(&r.dir)?);
    if dir.starts_with(&target) || target.starts_with(&dir) {
        return Err(fail(&format!(
            "the history of the notes in {} has to lie outside them, so choose another folder than {shown}",
            dir.display()
        )));
    }
    // What belongs to Ikarus is no place for notes, and notes around it would take it into their history.
    let agents = resolved(link.parent().ok_or_else(usage)?)?;
    let mut own = vec![agents.clone()];
    for dir in [".config", ".local/state", ".local/share"] {
        for name in NAMES.into_iter().chain(["slopmeister"]) {
            own.push(resolved(&home.join(dir).join(name))?);
        }
    }
    let inside = |dir: &PathBuf| dir.starts_with(&target) || target.starts_with(dir);
    if target != agents.join("vault") && own.iter().any(inside) {
        return Err(fail(&format!(
            "Ikarus keeps its own files in {shown}, so choose another folder"
        )));
    }
    // Every link that leads somewhere is resolved by now.
    if target.ancestors().any(Path::is_symlink) {
        return Err(fail(&format!(
            "{shown} needs a link to a folder that is not there"
        )));
    }
    if target.exists() && !target.is_dir() {
        return Err(fail(&format!("{shown} is no folder")));
    }
    let mut sources = vec![];
    for folder in [&r.root, &link] {
        if holds(folder)? {
            sources.push(folder.canonicalize()?);
        }
    }
    sources.sort();
    sources.dedup();
    sources.retain(|folder| *folder != target);
    if let Some(around) = sources
        .iter()
        .find(|old| target.starts_with(old) || old.starts_with(&target))
    {
        return Err(fail(&format!(
            "one folder of notes cannot lie inside another, and your notes are in {}",
            around.display()
        )));
    }
    let history = r.dir.is_dir();
    let state = paths.state();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&state)?;
    let _only = Lock::acquire(&state.join("mainframe-place.lock"))?;
    // No command of the notes may save while they move.
    let _lease = match history {
        true => Some(crate::lease::lock(&r.dir)?),
        false => None,
    };
    let pending = Pending(state.join("mainframe-place.json"));
    let left = pending.read();
    if let Some(stage) = left["stage"].as_str().map(Path::new)
        && stage.symlink_metadata().is_ok()
    {
        copy::open(stage)?;
        fs::remove_dir_all(stage)?;
    }
    let ours = left["to"] == json!(target);
    let settled = resolved(&r.root)? == target;
    let both = |one: &Path| {
        fail(&format!(
            "{} and {shown} both hold notes and are never mixed. Move the one that you do not want to another place, {AGAIN}",
            one.display()
        ))
    };
    let missing = |place: &Path| {
        fail(&format!(
            "your notes are missing in {}, but their history is there. Bring the folder back, for example plug in its disk, {AGAIN}",
            place.display()
        ))
    };
    let name = target.file_name().ok_or_else(usage)?.to_string_lossy();
    let parent = target.parent().ok_or_else(usage)?;
    let stage = parent.join(format!(".{name}.ikarus-move"));
    let mut told;
    match (sources.as_slice(), holds(&target)?) {
        ([], true) => {
            let lost = r.root.clone();
            r.root = target.clone();
            if history && !settled && !known(&r)? {
                return Err(missing(&lost));
            }
            // Until the history is there too, the next run has something to finish.
            if !ours && !(settled && history) {
                pending.write(&json!({"to": target}))?;
            }
            told = format!("The notes are in {shown}, as they were.");
        }
        ([], false) => {
            if history {
                return Err(missing(&r.root));
            }
            if link.is_symlink() && !link.exists() {
                return Err(missing(&link.read_link()?));
            }
            if stage.symlink_metadata().is_ok() {
                return Err(fail(&format!("{} is in the way", stage.display())));
            }
            fs::create_dir_all(parent)?;
            pending.write(&json!({"to": target, "stage": stage}))?;
            for (name, text) in FIRST {
                let note = stage.join(name);
                fs::create_dir_all(note.parent().ok_or_else(usage)?)?;
                fs::write(note, text)?;
            }
            fs::rename(&stage, &target)?;
            told = format!("The notes are in {shown}, with a few first ones.");
        }
        ([old], there) => {
            told = format!("The notes moved to {shown}.");
            // Once the settings name the new place, its notes may already be newer.
            if !(ours && settled) {
                let now = if there {
                    copy::tree(&target)?
                } else {
                    copy::Tree::new()
                };
                if there && copy::tree(old)? != now && !(ours && left["sum"] == json!(sum(&now))) {
                    return Err(both(old));
                }
                if synced(home, &r, old) {
                    return Err(fail(&format!(
                        "a sync keeps {} the same with Drive or another computer and would take a move for deleted notes. Switch that sync off, {AGAIN}",
                        old.display()
                    )));
                }
                if stage.symlink_metadata().is_ok() {
                    return Err(fail(&format!("{} is in the way", stage.display())));
                }
                eprintln!("{RUNNING}");
                fs::create_dir_all(parent)?;
                pending.write(&json!({"from": old, "to": target, "stage": stage}))?;
                if there {
                    // Only our own full copy or equal notes come here, and nobody uses them yet.
                    pending.write(
                        &json!({"from": old, "to": target, "stage": stage, "sum": sum(&now)}),
                    )?;
                    fs::rename(&target, &stage)?;
                } else {
                    fs::create_dir(&stage)?;
                }
                let mut rounds = 0;
                loop {
                    let copied = copy::settle(old, &stage)?;
                    pending.write(
                        &json!({"from": old, "to": target, "stage": stage, "sum": sum(&copied)}),
                    )?;
                    fs::rename(&stage, &target)?;
                    // A note that came while the folder got its name.
                    if copy::tree(old)? == copied {
                        break;
                    }
                    fs::rename(&target, &stage)?;
                    rounds += 1;
                    if rounds == 5 {
                        return Err(fail(&format!(
                            "the notes change all the time, close what writes there, {AGAIN}"
                        )));
                    }
                }
            }
        }
        ([one, two, ..], _) => {
            return Err(fail(&format!(
                "{} and {} both hold notes and are never mixed. Move the one that you do not want to another place, {AGAIN}",
                one.display(),
                two.display()
            )));
        }
    }
    switch(&mut r, paths, &link, &new, &pending)?;
    // Also what an earlier run that stopped has moved.
    let left = pending.read();
    let old = ["renamed", "from"]
        .into_iter()
        .filter_map(|key| left[key].as_str().map(PathBuf::from))
        .find(|old| old.symlink_metadata().is_ok_and(|meta| meta.is_dir()));
    if let Some(old) = old.filter(|_| left["to"] == json!(target)) {
        told.push_str(&format!(
            " The old ones stay in {}, delete them when you miss nothing.",
            old.display()
        ));
        told.push_str(&late(&old, &target, &pending.0.metadata()?)?);
    }
    told.push('\n');
    if !history {
        if std::process::Command::new("git")
            .arg("--version")
            .output()
            .is_err()
        {
            return Ok(format!(
                "{told}Their history waits for Git. Install it, {AGAIN}\n"
            ));
        }
        told.push_str(&r.init(None)?);
    }
    if pending.0.exists() {
        fs::remove_file(&pending.0)?;
    }
    Ok(told)
}
