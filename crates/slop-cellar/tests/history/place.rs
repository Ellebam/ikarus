//! `mainframe place <folder>` makes, takes or moves the notes of a computer.

use super::{take::everything, *};
use std::os::unix::fs::symlink;

fn link(a: &Home) -> PathBuf {
    a.path().join(".slopmeister/vault")
}

fn settings(a: &Home) -> String {
    let files = ["slop", "ikarus"].map(|name| a.path().join(".config").join(name));
    let file = files.into_iter().find(|dir| dir.is_dir()).unwrap();
    fs::read_to_string(file.join("config.toml")).unwrap()
}

/// The place that both the agents and the commands use now.
fn settled(a: &Home, new: &Path) {
    assert_eq!(link(a).canonicalize().unwrap(), new.canonicalize().unwrap());
    let wanted = format!("cellar = \"{}\"", new.display());
    assert!(settings(a).contains(&wanted), "{}", settings(a));
    fs::write(new.join("after.md"), "after").unwrap();
    a.run(&["commit", "Save after the move", "--", "after.md"]);
}

/// What a move says before it begins, because the rights of a running agent name the old folder.
const RUNNING: &str = "Agents that run now keep the old folder";

fn place(a: &Home, new: &Path, code: u8) -> String {
    let mut call = a.call(&["place", new.to_str().unwrap()], code);
    let out = call.output().unwrap();
    let told = String::from_utf8_lossy(&out.stderr).into_owned();
    format!("{}{told}", checked(out))
}

fn notes(dir: &Path) {
    fs::create_dir_all(dir.join("deep/.git")).unwrap();
    fs::write(dir.join("a.md"), "one").unwrap();
    fs::write(dir.join(".hidden"), "two").unwrap();
    fs::write(dir.join("deep/.git/HEAD"), "three").unwrap();
    fs::write(dir.join("run.sh"), "four").unwrap();
    fs::set_permissions(dir.join("run.sh"), fs::Permissions::from_mode(0o750)).unwrap();
    symlink("a.md", dir.join("link")).unwrap();
}

/// The same entries, rights, times of the files and bytes, each below its own folder.
fn same(one: &Path, two: &Path) {
    let list = |dir: &Path| {
        let rows = everything(dir).into_iter().map(|(path, row)| {
            let time_matters = path.symlink_metadata().unwrap().is_file();
            let row = match time_matters {
                true => row,
                false => row.split(" SystemTime").next().unwrap().to_owned(),
            };
            (path.strip_prefix(dir).unwrap().to_owned(), row)
        });
        rows.collect::<Vec<_>>()
    };
    assert_eq!(list(one), list(two));
}

#[test]
fn a_new_place_gets_first_notes_and_a_history_outside() {
    let a = Home::new();
    a.config("# mine\n[computer]\nname = \"demo\"\n");
    let new = a.path().join("Mainframe");
    assert!(!place(&a, &new, 0).contains(RUNNING));
    for name in [
        "README.md",
        "fields/_INDEX.md",
        "_system/guidelines/README.md",
        "_system/guidelines/retrieval.md",
    ] {
        assert!(new.join(name).is_file(), "{name}");
    }
    assert!(a.dir().join("HEAD").is_file() && !new.join(".git").exists());
    assert!(settings(&a).starts_with("# mine\n[computer]\nname = \"demo\"\n"));
    let first = everything(a.path());
    place(&a, &new, 0);
    assert!(
        first == everything(a.path()),
        "the second run changed something"
    );
    settled(&a, &new);
}

#[test]
fn notes_that_are_there_are_taken() {
    let a = Home::new();
    let new = a.path().join("Mine");
    notes(&new);
    let before = everything(&new);
    place(&a, &new, 0);
    assert!(before == everything(&new), "the folder changed");
    settled(&a, &new);
    // The folder that the agents use already, while the settings name nothing.
    let b = Home::new();
    notes(&link(&b));
    let before = everything(&link(&b));
    place(&b, &link(&b), 0);
    assert!(before == everything(&link(&b)), "the folder changed");
    settled(&b, &link(&b));
}

#[test]
fn notes_and_history_move_and_nothing_is_deleted() {
    // The folder of the settings. It stays where it is.
    let a = Home::new();
    notes(&a.root());
    a.run(&["init"]);
    let head = a.git(&["rev-parse", "HEAD"]);
    a.config("[paths]\n# my place\ncellar = \"~/.slop/cellar\" # here\nsessions = \"~/s\"\n");
    let before = everything(&a.root());
    let new = a.path().join("with space/Mainframe");
    let told = place(&a, &new, 0);
    assert!(told.contains(&a.root().display().to_string()), "{told}");
    assert!(told.contains(RUNNING), "{told}");
    assert!(before == everything(&a.root()), "the old folder changed");
    same(&a.root(), &new);
    assert!(settings(&a).contains("# my place\n") && settings(&a).contains("sessions = \"~/s\""));
    settled(&a, &new);
    let log = a
        .tool("git")
        .arg("--git-dir")
        .arg(a.dir())
        .args(["log", "--format=%H"])
        .output();
    assert!(checked(log.unwrap()).contains(&head));
    // The folder of the agents makes room for the link.
    let b = Home::new();
    notes(&link(&b));
    let new = b.path().join("Mainframe");
    let told = place(&b, &new, 0);
    let old = fs::read_dir(link(&b).parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| *path != link(&b))
        .unwrap();
    assert!(told.contains(&old.display().to_string()), "{told}");
    same(&old, &new);
    settled(&b, &new);
    // A link of the agents gets another aim, and the folder behind it stays.
    let c = Home::new();
    let old = c.path().join("Drive/notes");
    notes(&old);
    fs::create_dir_all(link(&c).parent().unwrap()).unwrap();
    symlink(&old, link(&c)).unwrap();
    let before = everything(&old);
    let new = c.path().join("Mainframe");
    place(&c, &new, 0);
    assert!(before == everything(&old), "the old folder changed");
    same(&old, &new);
    settled(&c, &new);
}

#[test]
fn a_place_that_cannot_work_is_refused_and_nothing_changes() {
    // The lock of the command itself is no change.
    let everything = |dir: &Path| {
        let mut all = everything(dir);
        all.retain(|path, _| !path.starts_with(dir.join(".local")));
        all
    };
    let refused = |a: &Home, new: &Path, word: &str| {
        let before = everything(a.path());
        let told = place(a, new, 1);
        assert!(told.contains(word) && !told.contains(RUNNING), "{told}");
        assert!(before == everything(a.path()), "{word}: something changed");
    };
    let a = Home::new();
    notes(&a.root());
    a.run(&["init"]);
    refused(&a, a.path(), "history");
    refused(&a, &a.dir().join("notes"), "history");
    refused(&a, &a.root().join("deep/new"), "inside");
    let file = a.path().join("file");
    fs::write(&file, "text").unwrap();
    refused(&a, &file, "no folder");
    // Two folders with notes are never mixed.
    let other = a.path().join("other");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("b.md"), "other").unwrap();
    refused(&a, &other, "both hold notes");
    notes(&link(&a));
    fs::write(link(&a).join("b.md"), "agents").unwrap();
    refused(&a, &a.path().join("new"), "both hold notes");
    // The notes are gone and their history is there, as with a disk that is not plugged in.
    let b = Home::new();
    notes(&b.root());
    b.run(&["init"]);
    fs::rename(b.root(), b.path().join("away")).unwrap();
    refused(&b, &b.path().join("new"), "missing");
    fs::create_dir(b.path().join("strange")).unwrap();
    fs::write(b.path().join("strange/b.md"), "strange").unwrap();
    refused(&b, &b.path().join("strange"), "missing");
    // A folder that a person moved by hand is known by its notes.
    place(&b, &b.path().join("away"), 0);
    settled(&b, &b.path().join("away"));
    // The variables win over the settings, so the move would only look done.
    let c = Home::new();
    for name in ["SLOPMEISTER_VAULT", "SLOP_CELLAR"] {
        let mut call = c.call(&["place", c.path().join("new").to_str().unwrap()], 1);
        let out = call.env(name, c.path().join("old")).output().unwrap();
        assert!(String::from_utf8_lossy(&out.stderr).contains(name));
        assert!(!c.path().join("new").exists());
        checked(out);
    }
    // The folders of Ikarus itself, also while there are no notes yet.
    let d = Home::new();
    d.config("");
    for own in [
        ".slopmeister",
        ".slopmeister/sub",
        ".slopmeister/vault/sub",
        ".slopmeister/.vault.ikarus-move",
        ".config/ikarus",
        ".config/slop",
        ".config/slopmeister/op",
        ".local/state/slop",
        ".local/share/slop/sub",
    ] {
        refused(&d, &d.path().join(own), "own files");
    }
    // A link to a folder that is gone, for a first place and for a move.
    for home in [&a, &d] {
        symlink("gone", home.path().join("dead")).unwrap();
        for dead in ["dead", "dead/", "dead/sub"] {
            refused(home, &home.path().join(dead), "not there");
        }
    }
    // A sync would take the empty or other folder for deleted notes.
    let units = c.path().join(".config/systemd/user");
    fs::create_dir_all(&units).unwrap();
    fs::write(units.join("drive-sync-vault.timer"), "").unwrap();
    notes(&link(&c));
    refused(&c, &c.path().join("new"), "Drive");
}

/// A person can keep the settings in a folder of their own, with a link to them.
#[test]
fn linked_settings_stay_a_link() {
    let a = Home::new();
    a.config("# mine\n");
    let (file, own) = (
        a.path().join(".config/slop/config.toml"),
        a.path().join("own.toml"),
    );
    fs::rename(&file, &own).unwrap();
    symlink(&own, &file).unwrap();
    notes(&a.root());
    a.run(&["init"]);
    let new = a.path().join("new");
    let told = place(&a, &new, 1);
    let line = format!("cellar = {:?}", new.display().to_string());
    assert!(
        told.contains(&format!("write `{line}` below `[paths]`")),
        "{told}"
    );
    assert_eq!(file.read_link().unwrap(), own);
    assert_eq!(fs::read_to_string(&own).unwrap(), "# mine\n");
    // With the line in place the same command finishes the move.
    fs::write(&own, format!("# mine\n[paths]\n{line}\n")).unwrap();
    place(&a, &new, 0);
    settled(&a, &new);
    assert_eq!(file.read_link().unwrap(), own);
}

/// A folder that forbids new files is in the copy of a run that stopped.
#[test]
fn a_stopped_copy_with_a_closed_folder_is_made_again() {
    let a = Home::new();
    let closed = |dir: &Path, mode| {
        let rights = fs::Permissions::from_mode(mode);
        fs::set_permissions(dir.join("closed"), rights).unwrap();
    };
    let (new, stage) = (a.path().join("new"), a.path().join(".new.ikarus-move"));
    for dir in [&a.root(), &stage] {
        fs::create_dir_all(dir.join("closed")).unwrap();
        fs::write(dir.join("closed/a.md"), "one").unwrap();
        closed(dir, 0o555);
    }
    let state = a.path().join(".local/state/slop");
    fs::create_dir_all(&state).unwrap();
    let left = format!(
        "{{\"from\":{:?},\"to\":{new:?},\"stage\":{stage:?}}}",
        a.root()
    );
    fs::write(state.join("mainframe-place.json"), left).unwrap();
    place(&a, &new, 0);
    assert!(!stage.exists());
    same(&a.root(), &new);
    // So the folder of the test can go.
    closed(&a.root(), 0o755);
    closed(&new, 0o755);
}

#[test]
fn switched_off_moves_nothing() {
    let a = Home::new();
    a.config("[features]\nmainframe = false\n");
    let told = place(&a, &a.path().join("new"), 1);
    assert!(told.contains("the mainframe is off"), "{told}");
    assert!(!a.path().join("new").exists() && !link(&a).exists());
}
