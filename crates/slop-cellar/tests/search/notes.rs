use super::*;
use std::collections::BTreeMap;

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
