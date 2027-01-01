use super::*;
use std::{collections::BTreeMap, time::Instant};

fn bytes(dir: &Path, all: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for e in dir.read_dir().unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            bytes(&path, all);
        } else {
            let text = fs::read(&path).unwrap();
            all.insert(path, text);
        }
    }
}

#[test]
fn the_index_is_private_outside_the_notes_and_can_be_thrown_away() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("fields/garden/a.md", "a red barrow");
    h.note("knowledge/b.md", "a blue barrow");
    let mut before = BTreeMap::new();
    bytes(&h.root(), &mut before);
    let first = h.ask(&ws, &["barrow"]);
    assert_eq!(first.notes().len(), 2);
    let mode = |p: &Path| p.metadata().unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&h.state()), 0o700);
    let files = ["field-garden.json", "shared.json"];
    let listed = || {
        let mut names: Vec<_> = h
            .state()
            .read_dir()
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        names
    };
    assert_eq!(listed(), files);
    for name in files {
        assert_eq!(mode(&h.state().join(name)), 0o600, "{name}");
    }
    fs::remove_dir_all(h.state()).unwrap();
    assert_eq!(h.ask(&ws, &["barrow"]).out, first.out);
    for name in files {
        // Damaged, readable by others or a link to somewhere else. Each is built again.
        let file = h.state().join(name);
        fs::write(&file, "{\"v\":1").unwrap();
        assert_eq!(h.ask(&ws, &["barrow"]).out, first.out);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(h.ask(&ws, &["barrow"]).out, first.out);
        let outside = h.path.join("outside");
        fs::write(&outside, "keep").unwrap();
        fs::remove_file(&file).unwrap();
        symlink(&outside, &file).unwrap();
        assert_eq!(h.ask(&ws, &["barrow"]).out, first.out);
        assert_eq!(fs::read_to_string(&outside).unwrap(), "keep");
        assert_eq!((mode(&file), file.is_symlink()), (0o600, false));
    }
    let mut after = BTreeMap::new();
    bytes(&h.root(), &mut after);
    assert_eq!(before, after);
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

#[test]
fn an_old_note_comes_from_the_index_and_another_place_gets_a_new_one() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("knowledge/a.md", "a red barrow");
    // A note that has just been written is read again at the next question.
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(h.ask(&ws, &["barrow"]).notes(), ["knowledge/a"]);
    let file = h.state().join("shared.json");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("a red barrow", "from the index")).unwrap();
    assert_eq!(h.ask(&ws, &["index"]).notes(), ["knowledge/a"]);
    // The text of a removed note leaves the index too.
    h.note("knowledge/b.md", "a blue ladder");
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(h.ask(&ws, &["ladder"]).notes(), ["knowledge/b"]);
    fs::remove_file(h.root().join("knowledge/b.md")).unwrap();
    assert_eq!(h.ask(&ws, &["ladder"]).notes(), [""; 0]);
    assert!(!fs::read_to_string(&file).unwrap().contains("ladder"));
    // The same files at another place.
    let moved = h.path.join("moved");
    fs::rename(h.root(), &moved).unwrap();
    h.config(&format!("[paths]\ncellar = '{}'\n", moved.display()));
    assert_eq!(h.ask(&ws, &["index"]).notes(), [""; 0]);
    assert_eq!(h.ask(&ws, &["barrow"]).notes(), ["knowledge/a"]);
    // A place without notes keeps nothing of the last one.
    let empty = h.path.join("empty");
    fs::create_dir(&empty).unwrap();
    h.config(&format!("[paths]\ncellar = '{}'\n", empty.display()));
    assert_eq!(h.ask(&ws, &["barrow"]).notes(), [""; 0]);
    assert!(!fs::read_to_string(&file).unwrap().contains("barrow"));
}

#[test]
fn the_answer_comes_also_when_the_index_cannot_be_saved() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("knowledge/a.md", "a red barrow");
    fs::create_dir_all(h.state().parent().unwrap()).unwrap();
    fs::write(h.state(), "no folder").unwrap();
    let a = h.ask(&ws, &["barrow"]);
    assert_eq!((a.code, a.notes()), (0, vec!["knowledge/a"]));
    assert!(a.err.contains("the index could not be saved"), "{}", a.err);
    assert_eq!(fs::read_to_string(h.state()).unwrap(), "no folder");
    // Nothing goes into a folder that others can open.
    fs::remove_file(h.state()).unwrap();
    fs::create_dir(h.state()).unwrap();
    fs::set_permissions(h.state(), fs::Permissions::from_mode(0o755)).unwrap();
    let a = h.ask(&ws, &["barrow"]);
    assert_eq!((a.code, a.notes()), (0, vec!["knowledge/a"]));
    assert!(a.err.contains("its folder is not private"), "{}", a.err);
    assert_eq!(h.state().read_dir().unwrap().count(), 0);
}

#[test]
fn a_state_folder_that_leads_into_the_notes_gets_no_index() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("knowledge/a.md", "a red barrow");
    let state = h.state().parent().unwrap().to_owned();
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    symlink(h.root().join("knowledge"), &state).unwrap();
    let a = h.ask(&ws, &["barrow"]);
    assert_eq!((a.code, a.notes()), (0, vec!["knowledge/a"]));
    assert!(a.err.contains("lies among the notes"), "{}", a.err);
    assert_eq!(h.root().join("knowledge").read_dir().unwrap().count(), 1);
}

/// Prints the times that the pull request names. Run it in a release build on a quiet computer.
#[test]
#[ignore = "a measurement"]
fn time_for_many_notes() {
    let h = Home::new();
    let ws = h.workspace("garden");
    let words = [
        "ladder",
        "Gewächshaus",
        "compost",
        "Rechnung",
        "barrow",
        "hose",
        "Mai",
        "shed",
    ];
    for i in 0..2500 {
        let lines: Vec<_> = (0..120)
            .map(|l| {
                let word = |k: usize| words[(i * 7 + l * k) % words.len()];
                format!(
                    "{} number{} {} and some more text about {}.",
                    word(3),
                    i * l,
                    word(5),
                    word(11)
                )
            })
            .collect();
        let dir = ["fields/garden", "knowledge"][i % 2];
        h.note(
            &format!("{dir}/{}/n{i}.md", i % 40),
            &format!("# Note {i}\n\n{}\n", lines.join("\n")),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs(3));
    for turn in ["first", "second", "third"] {
        let start = Instant::now();
        let a = h.ask(&ws, &["Rechnung", "number4998"]);
        eprintln!("{turn} question {} ms", start.elapsed().as_millis());
        assert!(!a.notes().is_empty());
    }
}
