use super::*;
use std::{collections::BTreeMap, process::Stdio};

fn bytes(dir: &Path, all: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for e in dir.read_dir().unwrap() {
        let path = e.unwrap().path();
        if path.is_symlink() {
            all.insert(path, b"link".to_vec());
        } else if path.is_dir() {
            bytes(&path, all);
        } else {
            let text = fs::read(&path).unwrap();
            all.insert(path, text);
        }
    }
}

#[test]
fn a_question_writes_nothing() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("fields/garden/a.md", "a red barrow");
    h.note("knowledge/b.md", "a blue barrow");
    let mut before = BTreeMap::new();
    bytes(&h.path, &mut before);
    assert_eq!(h.ask(&ws, &["barrow"]).notes().len(), 2);
    let mut after = BTreeMap::new();
    bytes(&h.path, &mut after);
    // The test itself writes the exit code.
    after.remove(&h.path.join("code"));
    assert_eq!(before, after);
    assert!(!h.state().parent().unwrap().exists());
}

#[test]
fn a_changed_moved_or_removed_note_is_right_at_the_next_question() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("fields/garden/a.md", "a red barrow");
    h.note("fields/garden/b.md", "a green ladder");
    assert_eq!(h.ask(&ws, &["barrow"]).notes(), ["fields/garden/a"]);
    // The same length and the old time, as a sync tool can leave it.
    let file = h.root().join("fields/garden/a.md");
    let time = file.metadata().unwrap().modified().unwrap();
    h.note("fields/garden/a.md", "a red basket");
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(time)
        .unwrap();
    assert_eq!(h.ask(&ws, &["barrow"]).notes(), [""; 0]);
    assert_eq!(h.ask(&ws, &["basket"]).notes(), ["fields/garden/a"]);
    fs::rename(&file, h.root().join("fields/garden/c.md")).unwrap();
    assert_eq!(h.ask(&ws, &["basket"]).notes(), ["fields/garden/c"]);
    fs::remove_file(h.root().join("fields/garden/c.md")).unwrap();
    assert_eq!(h.ask(&ws, &["basket"]).notes(), [""; 0]);
    assert_eq!(h.ask(&ws, &["ladder"]).notes(), ["fields/garden/b"]);
    h.note("fields/garden/new/d.md", "a basket again");
    assert_eq!(h.ask(&ws, &["basket"]).notes(), ["fields/garden/new/d"]);
}

/// A file of the copy that older versions kept, with the notes below `dir`.
fn old(dir: &str) -> String {
    format!(r#"{{"notes":{{"{dir}/a.md":["1-2.3-4.5-6",2,"a red barrow"]}},"root":"/n","v":1}}"#)
}

/// Writes a file that only its owner can read, as the older versions did.
fn put(path: PathBuf, text: impl AsRef<[u8]>) {
    fs::write(&path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}

/// The copy that older versions kept, as they wrote it.
pub(super) fn old_copy(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    for (name, text) in [
        ("shared.json", old("knowledge")),
        ("field-garden.json", old("fields/garden")),
        (
            "field-empty.json",
            r#"{"notes":{},"root":"/n","v":1}"#.into(),
        ),
        // Its writer was stopped in the middle.
        (".tmpA1b2C3", old("_system")[..50].into()),
        (".tmpA1b2C4", old("fields/garden")),
        // Stopped in the second note, and the name of the first has a quote in it.
        (
            ".tmpA1b2C5",
            r#"{"notes":{"knowledge/a \"b\".md":["",2,"a"],"knowledge/c.md":["#.into(),
        ),
    ] {
        put(dir.join(name), text);
    }
}

#[test]
fn the_copy_of_an_older_version_goes_and_nothing_else() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("knowledge/a.md", "a red barrow");
    let state = h.state().parent().unwrap().to_owned();
    fs::create_dir_all(state.join("sessions")).unwrap();
    fs::write(state.join("shared.json"), "keep").unwrap();
    fs::write(state.join("sessions/field-garden.json"), "keep").unwrap();
    let mut before = BTreeMap::new();
    bytes(&state, &mut before);
    old_copy(&h.state());
    let a = h.ask(&ws, &["barrow"]);
    assert_eq!((a.notes(), a.err.as_str()), (vec!["knowledge/a"], ""));
    assert!(!h.state().exists());
    let mut after = BTreeMap::new();
    bytes(&state, &mut after);
    assert_eq!(before, after);

    // What the old version did not write stays, and so does its folder.
    old_copy(&h.state());
    let outside = h.path.join("outside");
    put(outside.clone(), old("fields/pond"));
    let mine = [
        "notes.json",
        "field-.json",
        "field-Garden.json",
        "field-garden.json.bak",
        ".tmpA1b2C",
        ".tmpA1b2C34",
        ".tmpA1b2-3",
    ];
    for name in mine {
        // The text fits the name, so only the name says that it is not theirs.
        let field = name
            .strip_prefix("field-")
            .and_then(|n| n.split('.').next());
        let text = field.map_or(old("knowledge"), |f| old(&format!("fields/{f}")));
        put(h.state().join(name), text);
    }
    // A name of the old version with the text of somebody else, also with a similar one.
    let like = |from, to| old("fields/like").replace(from, to);
    let others = [
        ("field-sketches.json", "{\"sketches\":{}}".into()),
        (".tmpAb12Cd", "{\"sketches\":{}}".into()),
        (".tmpAb12Ce", "{\"notes\":{\"knowledge/a".into()),
        (".tmpAb12Cf", "{\"notes\":{\"knowledge/a.md\":7,".into()),
        (".tmpAb12Ci", old("plans")[..40].into()),
        // Wrong parts, and a whole file with something behind it.
        (
            ".tmpAb12Cg",
            "{\"notes\":{\"knowledge/a.md\":[\"a\",\"b\",".into(),
        ),
        (".tmpAb12Ch", old("knowledge") + "x"),
        ("field-plans.json", old("plans")),
        ("field-up.json", old("fields/up/../pond")),
        (
            "field-twice.json",
            old("fields/twice").replace("\"v\":1", "\"v\":1,\"v\":1"),
        ),
        ("field-space.json", old("fields/space") + "\n"),
        // Only a file with another name can be half a copy.
        ("field-half.json", old("fields/half")[..50].into()),
        (
            "field-empty2.json",
            "{\"notes\":{},\"root\":\"mine\"}".into(),
        ),
        (
            "field-like.json",
            like("[\"1-2.3-4.5-6\",2,\"a red barrow\"]", "\"mine\""),
        ),
        (
            "field-more.json",
            old("fields/more").replace("]}", "],\"b\":[\"\",1,\"\"]}"),
        ),
        (
            "field-new.json",
            old("fields/new").replace("\"v\":1", "\"v\":2"),
        ),
        ("field-note.json", old("fields/note").replace("\"/n\"", "7")),
        (
            "field-added.json",
            old("fields/added").replace("\"v\":1", "\"v\":1,\"w\":1"),
        ),
    ];
    for (name, text) in &others {
        put(h.state().join(name), text);
    }
    // Others can read it, so the old version did not write it.
    fs::write(h.state().join("field-open.json"), old("fields/open")).unwrap();
    let wide = fs::Permissions::from_mode(0o644);
    fs::set_permissions(h.state().join("field-open.json"), wide).unwrap();
    symlink(&outside, h.state().join("field-pond.json")).unwrap();
    fs::create_dir(h.state().join("field-kitchen.json")).unwrap();
    assert_eq!(h.ask(&ws, &["barrow"]).out, a.out);
    let mut left: Vec<_> = h
        .state()
        .read_dir()
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    let mut kept = [
        &mine[..],
        &others.each_ref().map(|o| o.0),
        &["field-pond.json", "field-kitchen.json", "field-open.json"],
    ]
    .concat();
    kept.sort();
    assert_eq!(left, kept);
    assert_eq!(fs::read_to_string(&outside).unwrap(), old("fields/pond"));
}

#[test]
fn sessions_that_remove_the_old_copy_together_say_nothing() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("knowledge/a.md", "a red barrow");
    for _ in 0..5 {
        old_copy(&h.state());
        for i in 0..200 {
            let text = old(&format!("fields/f{i}"));
            put(h.state().join(format!("field-f{i}.json")), text);
        }
        let asked: Vec<_> = (0..8)
            .map(|_| {
                let mut c = h.call(&ws, &["barrow"]);
                c.stdout(Stdio::null()).stderr(Stdio::piped());
                c.spawn().unwrap()
            })
            .collect();
        for child in asked {
            let out = child.wait_with_output().unwrap();
            assert_eq!(String::from_utf8(out.stderr).unwrap(), "");
        }
        assert!(!h.state().exists());
    }
}

#[test]
fn the_old_copy_goes_also_when_the_notes_are_off() {
    let h = Home::new();
    let ws = h.workspace("garden");
    old_copy(&h.state());
    h.config("[features]\nmainframe = false\n");
    let off = h.ask(&ws, &["barrow"]);
    assert_eq!((off.code, off.all().lines().count()), (0, 1));
    assert!(!h.state().exists());
}

#[test]
fn a_folder_that_is_not_the_old_copy_is_left_alone() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("knowledge/a.md", "a red barrow");
    let all = ["shared.json", "field-garden.json", ".tmpA1b2C3"];
    let whole = |dir: &Path| {
        let a = h.ask(&ws, &["barrow"]);
        assert_eq!((a.code, a.notes()), (0, vec!["knowledge/a"]), "{}", a.err);
        for name in all {
            assert!(dir.join(name).exists(), "{dir:?} {name}");
        }
    };
    // Open to others, so the old version did not use it.
    old_copy(&h.state());
    fs::set_permissions(h.state(), fs::Permissions::from_mode(0o755)).unwrap();
    whole(&h.state());
    // A link to another folder.
    let other = h.path.join("other");
    fs::rename(h.state(), &other).unwrap();
    fs::set_permissions(&other, fs::Permissions::from_mode(0o700)).unwrap();
    symlink(&other, h.state()).unwrap();
    whole(&other);
    // A state folder that leads into the notes, also when the question names another place.
    let state = h.state().parent().unwrap().to_owned();
    fs::remove_dir_all(&state).unwrap();
    symlink(h.root().join("knowledge"), &state).unwrap();
    let inside = h.root().join("knowledge/search");
    old_copy(&inside);
    whole(&inside);
    let elsewhere = h.path.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let mut c = h.call(&ws, &["barrow"]);
    c.env("SLOP_CELLAR", &elsewhere);
    assert_eq!(h.answer(c.output().unwrap()).code, 0);
    whole(&inside);
}

#[test]
fn the_answer_comes_also_when_the_old_copy_cannot_be_removed() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("knowledge/a.md", "a red barrow");
    old_copy(&h.state());
    for i in 0..30 {
        let text = old(&format!("fields/f{i}"));
        put(h.state().join(format!("field-f{i}.json")), text);
    }
    // Its folder is locked, the one around it or a file in it.
    let state = h.state();
    for (path, mode) in [
        (state.clone(), 0o500),
        (state.parent().unwrap().to_owned(), 0o600),
        (state.join("shared.json"), 0o000),
    ] {
        let lock = |mode| fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        let open = path.metadata().unwrap().permissions().mode();
        lock(mode);
        let a = h.ask(&ws, &["barrow"]);
        lock(open);
        assert_eq!((a.code, a.notes()), (0, vec!["knowledge/a"]), "{path:?}");
        assert_eq!(a.err.lines().count(), 1, "{path:?} {}", a.err);
        assert!(a.err.contains("an old copy of the notes"), "{}", a.err);
        assert!(state.join("shared.json").exists());
    }
    // The last of them kept only itself.
    assert_eq!(state.read_dir().unwrap().count(), 1);
}
