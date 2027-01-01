//! The documents sync of `assets/home/drive/drive-sync.sh` with the real rclone. Both sides are
//! invented folders, and the other side carries the name `drive:` as on a real computer.
use super::*;
use std::{
    collections::BTreeMap,
    os::unix::process::CommandExt,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, SystemTime},
};

const SCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/home/drive/drive-sync.sh"
);
/// Enough files that the few deletions of a test stay below the deletion limit.
pub(super) const NOTES: usize = 160;

/// Stands before rclone. `CUT` names a command of rclone and where to cut it off. `start` and `end`
/// are around the command, a number is a line of its log and any other word is text in that line.
/// The signal goes to the whole run, as at the stop of a service or the loss of power.
const WRAPPER: &str = r#"#!/bin/bash
trap '' TERM
# rclone holds this too, so the test goes on only when a killed rclone is really gone.
exec 4>&1
printf '%s\n' "$*" >> "$HOME/calls"
IFS=: read -r command place signal <<< "${CUT-}"
cut() { : > "$HOME/cut"; kill -s "$signal" 0; }
if [ "$1" != "$command" ]; then trap - TERM; exec REAL "$@"; fi
# A comparison that breaks off early, with empty lists and no sum.
if [ "$place" = silent ]; then
    while [ $# -gt 0 ]; do case "$1" in --differ | --missing-on-src) : > "$2" ;; esac; shift; done
    exit 1
fi
[ "$place" != start ] || cut
if [ "$1" != bisync ]; then REAL "$@"; code=$?; cut; exit "$code"; fi
line=0
(trap - TERM; exec REAL "$@" --log-level INFO --stats 0 --bwlimit 400K) 2>&1 | while IFS= read -r text; do
    line=$((line + 1))
    printf '%s\n' "$text" >&2
    if [ "$place" = "$line" ] || [[ $text == *"$place"* && $place != [0-9]* ]]; then cut; fi
done
code=${PIPESTATUS[0]}
[ "$place" != end ] || cut
exit "$code"
"#;

/// With `true` the two sides are the notes, so `drive` means the notes folder there.
pub(super) struct World(Home, bool);

pub(super) fn age(path: &Path, seconds: u64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(seconds))
        .unwrap();
}

pub(super) fn tree(dir: &Path) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut queue = vec![dir.to_owned()];
    while let Some(folder) = queue.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                queue.push(path);
            } else {
                let name = path.strip_prefix(dir).unwrap().to_str().unwrap().into();
                found.insert(name, fs::read_to_string(&path).unwrap());
            }
        }
    }
    found
}

impl World {
    fn new(notes: bool) -> Self {
        let world = Self(Home::new(), notes);
        for dir in ["bin", "docs", "drive", "empty"] {
            fs::create_dir_all(world.path(dir)).unwrap();
        }
        let real = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|dir| dir.join("rclone"))
            .find(|file| file.is_file())
            .expect("these tests need rclone 1.74.2 or newer in PATH, see CONTRIBUTING.md");
        slop_testkit::api::write_program(
            &world.path("bin/rclone"),
            WRAPPER.replace("REAL", real.to_str().unwrap()),
            0o700,
        );
        world.write("rclone.conf", "");
        for n in 0..NOTES {
            world.write(&format!("drive/n{n}.md"), &format!("note {n}\n"));
            age(&world.path(&format!("drive/n{n}.md")), 9000);
        }
        world
    }
    pub(super) fn synced(notes: bool) -> Self {
        let world = Self::new(notes);
        for args in [&[world.kind(), "--resync"][..], &[world.kind()]] {
            world.good(args);
        }
        world
    }
    pub(super) fn kind(&self) -> &'static str {
        if self.1 { "vault" } else { "documents" }
    }
    pub(super) fn path(&self, name: &str) -> PathBuf {
        match name.strip_prefix("drive") {
            Some(rest) if self.1 => self.0.path().join(format!("drive/obsidian{rest}")),
            _ => self.0.path().join(name),
        }
    }
    pub(super) fn write(&self, name: &str, text: &str) {
        fs::create_dir_all(self.path(name).parent().unwrap()).unwrap();
        fs::write(self.path(name), text).unwrap();
    }
    pub(super) fn text(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap()
    }
    fn rclone(&self, program: &str) -> Command {
        let mut cmd = self.0.tool(program);
        let paths = std::env::var("PATH").unwrap();
        cmd.env("PATH", format!("{}:{paths}", self.path("bin").display()))
            .env("RCLONE_CONFIG", self.path("rclone.conf"))
            .env("RCLONE_CONFIG_DRIVE_TYPE", "union")
            // A union wants two folders, so the second one is empty and never written.
            .env(
                "RCLONE_CONFIG_DRIVE_UPSTREAMS",
                format!(
                    "{} {}:ro",
                    self.0.path().join("drive").display(),
                    self.path("empty").display()
                ),
            )
            .env("DRIVE_SYNC_DOCUMENTS", self.path("docs"))
            .env(
                "SLOPMEISTER_VAULT",
                self.path(if self.1 { "docs" } else { "vault" }),
            )
            .env("DRIVE_SYNC_STATE", self.path("state"))
            .process_group(0);
        cmd
    }
    pub(super) fn sync(&self, args: &[&str], cut: &str) -> Output {
        let _ = fs::remove_file(self.path("calls"));
        let mut cmd = self.rclone("/bin/bash");
        cmd.arg(SCRIPT).args(args).env("CUT", cut).output().unwrap()
    }
    fn good(&self, args: &[&str]) {
        checked(self.sync(args, ""));
    }
    /// Cuts a run off and tells whether it came that far.
    pub(super) fn cut(&self, place: &str) -> bool {
        let _ = fs::remove_file(self.path("cut"));
        self.sync(&[self.kind()], place);
        self.path("cut").exists()
    }
    /// Whether the next run is told that this one was stopped.
    pub(super) fn marked(&self) -> bool {
        self.state()
            .keys()
            .any(|name| name.ends_with(".recovering"))
    }
    pub(super) fn state(&self) -> BTreeMap<String, String> {
        tree(&self.path("state"))
    }
    /// The private copies, with the folder of the repair as the first part of each name.
    fn copies(&self) -> BTreeMap<String, String> {
        let dir = self.path("state/recovery-backup");
        if dir.exists() {
            tree(&dir)
        } else {
            BTreeMap::new()
        }
    }
    fn copied(&self, name: &str, text: &str) -> bool {
        self.copies()
            .iter()
            .any(|(file, kept)| file.ends_with(&format!("/{name}")) && kept == text)
    }

    /// Work on both sides that the next run has to carry over.
    pub(super) fn edit(&self) {
        let long = |letter: &str| letter.repeat(60_000);
        for (name, text, old) in [
            ("docs/local.md", &*long("l"), 0),
            ("drive/remote.md", &*long("r"), 0),
            ("docs/n1.md", "changed here\n", 0),
            ("drive/n2.md", "changed there\n", 0),
            ("docs/n3.md", "both, here\n", 60),
            ("drive/n3.md", "both, there, newer\n", 30),
            ("docs/new.md", "new, here\n", 60),
            ("drive/new.md", "new, there, newer\n", 30),
        ] {
            self.write(name, text);
            age(&self.path(name), old);
        }
        fs::remove_file(self.path("docs/n4.md")).unwrap();
        fs::remove_file(self.path("drive/n5.md")).unwrap();
    }
    /// Leaves the listings as rclone was seen to do after an orderly stop. Files that still exist
    /// are missing in both.
    pub(super) fn spoil(&self) {
        for (name, text) in self.state() {
            let Some(pair) = name.strip_suffix(".lst-start") else {
                continue;
            };
            let gone = |line: &&str| !line.ends_with("n4.md\"") && !line.ends_with("n5.md\"");
            let wrong: String = text
                .lines()
                .filter(gone)
                .map(|l| format!("{l}\n"))
                .collect();
            assert!(wrong.len() < text.len());
            self.write(&format!("state/{pair}.lst"), &wrong);
        }
    }
    pub(super) fn settled(&self, place: &str) {
        let out = self.sync(&[self.kind()], "");
        let told = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{place}: {told}");
        let (docs, mut drive) = (tree(&self.path("docs")), tree(&self.path("drive")));
        // Drive itself shows no half upload, only a folder as the other side does.
        drive.retain(|name, _| !name.ends_with(".sync-unfinished"));
        let names = |side: &BTreeMap<String, String>| side.keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&docs), names(&drive), "{place}");
        assert!(docs == drive, "{place}");
        for text in [
            "changed here\n",
            "changed there\n",
            "both, here\n",
            "both, there, newer\n",
            "new, here\n",
            "new, there, newer\n",
        ] {
            let times = docs.values().filter(|kept| *kept == text).count();
            assert_eq!(times, 1, "{place}: {text}");
        }
        assert_eq!(docs["local.md"].len() + docs["remote.md"].len(), 120_000);
        assert!(!docs.contains_key("n4.md") && !docs.contains_key("n5.md"));
        // Two conflicts give two more names, and two files are gone.
        assert_eq!(docs.len(), NOTES + 3, "{place}: {:?}", names(&docs));
        assert!(
            !self.state().keys().any(|name| name.ends_with("recovering")),
            "{place}"
        );
        self.good(&[self.kind()]);
        assert!(tree(&self.path("docs")) == docs, "{place}");
    }
}

/// Runs the cases 1, 2, 3 and so on side by side until one says that there is nothing left to cut.
pub(super) fn sweep(case: impl Fn(usize) -> bool + Sync) -> usize {
    let next = AtomicUsize::new(1);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| while case(next.fetch_add(1, Ordering::Relaxed)) {});
        }
    });
    next.into_inner()
}

#[test]
fn a_documents_run_cut_off_at_any_step_is_repaired_by_the_next() {
    let steps = sweep(|step| {
        let world = World::synced(false);
        world.edit();
        let cut = world.cut(&format!("bisync:{step}:KILL"));
        world.settled(&format!("line {step}"));
        cut
    });
    assert!(steps > 30, "{steps}");
}

#[test]
fn a_documents_repair_cut_off_at_any_step_starts_again() {
    let around = ["check:start", "check:end", "copy:start", "copy:end"];
    let steps = sweep(|step| {
        let world = World::synced(false);
        world.edit();
        // A half copy lies there, both conflicts are open and one side has all its files.
        assert!(world.cut("bisync:Do queued copies to:KILL"));
        let place = around.get(step - 1).map_or_else(
            || format!("bisync:{}", step - around.len()),
            |s| (*s).into(),
        );
        let cut = world.cut(&format!("{place}:KILL"));
        world.settled(&format!("repair {place}"));
        cut
    });
    assert!(steps > 30, "{steps}");
}

/// An orderly stop often leaves listings that do not fit the files, and rclone calls it a success.
#[test]
fn a_stopped_documents_service_is_repaired_too() {
    let places = [
        "end",
        "Path2 checking",
        "Queue delete",
        "Do queued copies to",
        "Updating listings",
    ];
    sweep(|step| {
        let Some(place) = places.get((step - 1) / 2) else {
            return false;
        };
        let world = World::synced(false);
        world.edit();
        assert!(world.cut(&format!("bisync:{place}:TERM")), "{place}");
        // rclone often calls its run good, so only the mark tells the next one.
        assert!(world.marked(), "{place}");
        world.spoil();
        world.settled(place);
        true
    });
}

#[test]
fn a_documents_repair_keeps_a_copy_of_all_it_replaces() {
    let world = World::synced(false);
    let changed = |name: &str, text: &str| {
        let path = world.path(name);
        let old = (
            fs::read(&path).unwrap(),
            path.metadata().unwrap().modified(),
        );
        if text.is_empty() {
            fs::remove_file(&path).unwrap();
        } else {
            fs::write(&path, text).unwrap();
        }
        (path, old)
    };
    let before = [
        ("docs/n6.md", changed("drive/n6.md", "second, from there\n")),
        ("drive/n7.md", changed("docs/n7.md", "second, from here\n")),
        ("docs/n8.md", changed("drive/n8.md", "")),
        ("drive/n9.md", changed("docs/n9.md", "")),
    ];
    assert!(world.cut("bisync:Updating listings:KILL"));
    // Somebody brings the old files back on the side that the run has just changed.
    for (name, (_, (bytes, time))) in before {
        fs::write(world.path(name), bytes).unwrap();
        let file = fs::File::options().write(true).open(world.path(name));
        file.unwrap().set_modified(time.unwrap()).unwrap();
    }
    // A repair that fails again and again neither loses a copy nor stores it twice.
    for _ in 0..3 {
        assert!(world.cut("bisync:start:KILL"));
    }
    let stored = world.copies();
    assert_eq!(stored.len(), 3, "{stored:?}");
    world.write("drive/n7.md", "third, from there\n");
    world.good(&["documents"]);

    for side in ["docs", "drive"] {
        assert_eq!(world.text(&format!("{side}/n6.md")), "second, from there\n");
        assert!(!world.path(&format!("{side}/n8.md")).exists());
        assert!(!world.path(&format!("{side}/n9.md")).exists());
    }
    for n in 6..10 {
        assert!(
            world.copied(&format!("n{n}.md"), &format!("note {n}\n")),
            "n{n}"
        );
    }
    let all = tree(&world.path("docs")).into_values().collect::<Vec<_>>();
    for text in ["second, from here\n", "third, from there\n"] {
        assert!(all.iter().any(|kept| kept == text), "{text}");
    }
    let repairs = fs::read_dir(world.path("state/recovery-backup")).unwrap();
    assert_eq!(repairs.count(), 1);
    let mode = world.path("state").metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn a_documents_repair_without_a_sure_copy_changes_nothing() {
    let world = World::synced(false);
    world.edit();
    world.write("drive/locked/a.md", "text\n");
    assert!(world.cut("bisync:Applying changes:KILL"));
    let (docs, lock) = (tree(&world.path("docs")), world.path("drive/locked"));
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o000)).unwrap();
    let out = world.sync(&["documents"], "");
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!out.status.success());
    assert!(!world.text("calls").contains("bisync"), "{out:?}");
    assert!(docs == tree(&world.path("docs")));
    let out = world.sync(&["documents"], "check:silent:");
    assert!(!out.status.success());
    assert!(!world.text("calls").contains("bisync"), "{out:?}");
    assert!(docs == tree(&world.path("docs")));
    world.good(&["documents"]);
    assert_eq!(world.text("docs/locked/a.md"), "text\n");

    // Copies inside the synced folder would reach the other side.
    let _ = fs::remove_file(world.path("calls"));
    let mut inside = world.rclone("/bin/bash");
    inside
        .args([SCRIPT, "documents"])
        .env("DRIVE_SYNC_STATE", world.path("docs/state"));
    let out = inside.output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(!world.text("calls").contains("bisync"));
}

#[test]
fn unfinished_files_stay_on_their_side() {
    let names = [
        "Backups/.backup-a1/part.age",
        "Backups/sub/.backup-a1/deep/part.age",
        "Backups/.history.bundle.tmp",
        "Backups/sub/.history.bundle.tmp",
        "Backups/.a1.part",
        "Backups/sub/.a1.part",
        "Backups/.vault-head-sample.a1b2c3",
        // The mainframe commands write these two before they give a backup its name.
        "Backups/.tmpA1b2C3",
        "Backups/sub/.tmpA1b2C3",
        "Backups/.tmpD4e5F6/history.bundle",
        "Backups/sub/.tmpD4e5F6/history.bundle",
        "large.a1b2c3d4.sync-unfinished",
    ];
    let finished = ["Backups/vault-head-sample.json", "Backups/done.age"];
    let known = "Backups/.backup-old/part.age";
    for (from, to) in [("docs", "drive"), ("drive", "docs")] {
        let world = World::new(false);
        // An earlier version had synced one of them.
        world.write(&format!("drive/{known}"), "half\n");
        let mut first = world.rclone("rclone");
        first.arg("bisync").arg(world.path("docs")).arg("drive:");
        first.arg("--workdir").arg(world.path("state"));
        first.args(["--create-empty-src-dirs", "--resync"]);
        checked(first.output().unwrap());
        assert!(world.path(&format!("docs/{known}")).exists());
        for name in names.iter().chain(&finished) {
            world.write(&format!("{from}/{name}"), "text\n");
        }
        for _ in 0..2 {
            world.good(&["documents"]);
        }
        let (left, reached) = (tree(&world.path(from)), tree(&world.path(to)));
        for name in names {
            assert!(left.contains_key(name), "{from}: {name}");
            assert!(!reached.contains_key(name), "{to}: {name}");
        }
        assert!(finished.iter().all(|name| reached[*name] == "text\n"));
        assert!(left[known] == "half\n" && reached[known] == "half\n");
        assert!(!world.path(&format!("{to}/Backups/.backup-a1")).exists());
        assert!(!world.path(&format!("{to}/Backups/.tmpD4e5F6")).exists());
    }
}

#[test]
fn only_the_documents_sync_repairs_itself() {
    let world = World::synced(false);
    fs::create_dir(world.path("drive/obsidian")).unwrap();
    for n in 0..NOTES {
        world.write(&format!("drive/obsidian/n{n}.md"), "note\n");
    }
    world.good(&["vault", "--resync"]);
    world.good(&["vault"]);
    // An upload that fails is a critical error for rclone.
    let failed = |kind: &str, folder: &str, side: &str| {
        for dir in [folder, side] {
            fs::create_dir_all(world.path(&format!("{dir}/locked"))).unwrap();
        }
        world.write(&format!("{folder}/locked/a.md"), "text\n");
        let locked = world.path(&format!("{side}/locked"));
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
        let code = world.sync(&[kind], "").status.code();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(code, Some(7), "{kind}");
        world.sync(&[kind], "").status.code()
    };
    assert_eq!(failed("vault", "vault", "drive/obsidian"), Some(7));
    assert!(!world.text("calls").contains("--recover"));
    let notes = |world: &World| {
        let mut state = world.state();
        state.retain(|name, _| name.contains("drive_obsidian"));
        state
    };
    let before = notes(&world);
    assert_eq!(failed("documents", "docs", "drive"), Some(0));
    assert_eq!(world.text("drive/locked/a.md"), "text\n");
    assert!(!before.is_empty() && before == notes(&world));
}

#[test]
fn only_one_documents_sync_runs_at_a_time() {
    let world = World::synced(false);
    world.edit();
    let state = world.state();
    // The lock of this script, as a run that is still alive holds it.
    let held = state.keys().find(|name| name.ends_with(".running"));
    let held = fs::File::open(world.path("state").join(held.unwrap())).unwrap();
    held.lock().unwrap();
    let refused = || {
        let out = world.sync(&["documents"], "");
        let told = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(told.contains("another sync of these folders"), "{told}");
        assert_eq!(out.status.code(), Some(1));
        assert!(!world.text("calls").contains("sync"));
    };
    refused();
    assert!(state == world.state());
    drop(held);
    // An older version of the script has only the lock of rclone.
    let listing = state.keys().find(|name| name.ends_with("path1.lst"));
    let lock = listing.unwrap().replace("path1.lst", "lck");
    world.write(&format!("state/{lock}"), "");
    refused();
    age(&world.path("state").join(&lock), 200);
    world.settled("older version");
}

#[test]
fn a_first_documents_sync_forgets_older_listings() {
    // rclone itself protects an empty folder, so some files must have arrived. On a busy computer
    // all of them can arrive before the kill comes, and then the first sync was not cut off.
    let cut_off = (0..5).find_map(|_| {
        let world = World::synced(false);
        world.edit();
        assert!(world.cut("bisync:Do queued copies to:KILL"));
        fs::rename(world.path("docs"), world.path("aside")).unwrap();
        let drive = tree(&world.path("drive"));
        world.sync(&["documents", "--resync"], "bisync:100:KILL");
        let arrived = tree(&world.path("docs")).len();
        assert!(arrived > 0);
        (arrived < NOTES).then_some((world, drive))
    });
    let (world, drive) = cut_off.expect("every file had arrived before each of five kills");
    let lock = world
        .state()
        .into_keys()
        .find(|name| name.ends_with(".lck"));
    age(&world.path("state").join(lock.unwrap()), 200);
    // Older listings would now take each file that is still missing for a deleted one.
    let out = world.sync(&["documents"], "");
    let told = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        !out.status.success() && !told.contains("another sync"),
        "{told}"
    );
    // The deletion limit alone would only ask for this, and then Drive would be empty.
    world.sync(&["documents", "--force"], "");
    assert!(drive == tree(&world.path("drive")));
}
