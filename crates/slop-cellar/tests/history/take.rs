//! The set-up takes the folder of notes that a person already has, and changes nothing in it.

use super::*;
use std::{collections::BTreeMap, os::unix::fs::symlink};

/// Every entry of a folder with its kind, rights, time and bytes.
pub(super) fn everything(dir: &Path) -> BTreeMap<PathBuf, String> {
    let mut all = BTreeMap::new();
    let mut open = vec![dir.to_owned()];
    while let Some(dir) = open.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let meta = path.symlink_metadata().unwrap();
            let what = if meta.is_symlink() {
                format!("-> {}", fs::read_link(&path).unwrap().display())
            } else if meta.is_dir() {
                open.push(path.clone());
                String::new()
            } else {
                format!("{:?}", fs::read(&path).unwrap())
            };
            let time = meta.modified().unwrap();
            let row = format!("{:o} {time:?} {what}", meta.permissions().mode());
            all.insert(path, row);
        }
    }
    all
}

impl Home {
    /// A repository of the person, with or without a commit.
    fn repository(&self, name: &str, committed: bool) {
        let dir = self.root().join(name);
        fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            checked(
                self.tool("git")
                    .current_dir(&dir)
                    .args(args)
                    .output()
                    .unwrap(),
            );
        };
        git(&["init", "-q"]);
        fs::write(dir.join("own.md"), "mine").unwrap();
        if committed {
            git(&["add", "own.md"]);
            git(&["commit", "-qm", "Mine"]);
        }
    }
    fn saved(&self) -> String {
        self.git(&["ls-tree", "-r", "--name-only", "HEAD"])
    }
}

#[test]
fn a_folder_that_is_there_is_taken_without_a_change() {
    type Make = fn(&Home);
    let kinds: [(&str, Make, &str, &[&str]); 5] = [
        ("plain", |_| {}, "a.md\ndeep/b.md", &[]),
        (
            "links",
            |a| {
                symlink("a.md", a.root().join("link.md")).unwrap();
                symlink("/nowhere", a.root().join("deep/gone")).unwrap();
            },
            "a.md\ndeep/b.md",
            &["link.md", "deep/gone"],
        ),
        (
            "hidden",
            |a| a.note(".hidden.md", "hidden"),
            ".hidden.md\na.md\ndeep/b.md",
            &[],
        ),
        (
            "obsidian",
            |a| {
                fs::create_dir_all(a.root().join(".obsidian/plugins")).unwrap();
                a.note(".obsidian/app.json", "{}");
                a.note(".obsidian/workspace.json", "{}");
            },
            ".obsidian/app.json\na.md\ndeep/b.md",
            &[],
        ),
        (
            "repositories",
            |a| {
                a.repository("", true);
                a.repository("inner", true);
                a.repository("empty", false);
                a.note(".gitmodules", "");
            },
            "a.md\ndeep/b.md\nown.md",
            &["inner", "empty", ".gitmodules"],
        ),
    ];
    for (kind, make, saved, left) in kinds {
        let a = Home::new();
        fs::create_dir_all(a.root().join("deep")).unwrap();
        a.note("a.md", "one");
        a.note("deep/b.md", "two");
        make(&a);
        let before = everything(&a.root());
        let text = a.run(&["init"]);
        assert_eq!(a.saved(), saved, "{kind}");
        for name in left {
            assert!(text.contains(name), "{kind}: {name} is not named in {text}");
        }
        assert_eq!(
            text.contains("not saved"),
            !left.is_empty(),
            "{kind}: {text}"
        );
        // The timer saves the next change too and still touches nothing else.
        a.run(&["sweep", "--kind", "scheduled"]);
        assert!(
            before == everything(&a.root()),
            "{kind}: the folder changed"
        );
        a.note("later.md", "three");
        let text = a.run(&["sweep", "--kind", "scheduled"]);
        assert!(text.contains("committed"), "{kind}: {text}");
        assert!(a.saved().contains("later.md"), "{kind}");
    }
}

#[test]
fn a_saved_note_that_becomes_a_link_stops_the_history() {
    let a = Home::new();
    fs::create_dir_all(a.root()).unwrap();
    for name in ["a.md", "b.md"] {
        a.note(name, name);
    }
    a.run(&["init"]);
    let head = a.git(&["rev-parse", "HEAD"]);
    fs::remove_file(a.root().join("a.md")).unwrap();
    symlink("b.md", a.root().join("a.md")).unwrap();
    a.expect(&["sweep", "--kind", "scheduled"], 1);
    assert_eq!(a.git(&["rev-parse", "HEAD"]), head);
}

#[test]
fn a_history_needs_no_name_in_git() {
    let a = Home::new();
    fs::create_dir_all(a.root()).unwrap();
    a.note("a.md", "one");
    // Without this Git guesses a name from the login, which an empty computer does not have.
    fs::write(
        a.path().join(".gitconfig"),
        "[user]\n\tuseConfigOnly = true\n",
    )
    .unwrap();
    let mut call = a.call(&["init"], 0);
    for who in ["AUTHOR", "COMMITTER"] {
        call.env_remove(format!("GIT_{who}_NAME"));
        call.env_remove(format!("GIT_{who}_EMAIL"));
    }
    checked(call.output().unwrap());
    assert_eq!(a.git(&["log", "--format=%an"]), "Ikarus");
}

#[test]
fn a_folder_that_went_empty_is_not_taken_for_deleted_notes() {
    let a = Home::new();
    fs::create_dir_all(a.root()).unwrap();
    a.note("a.md", "one");
    a.run(&["init"]);
    fs::remove_file(a.root().join("a.md")).unwrap();
    let text = a.run(&["sweep", "--kind", "scheduled"]);
    assert!(text.contains("skipped: no access"), "{text}");
    assert_eq!(a.saved(), "a.md");
}
