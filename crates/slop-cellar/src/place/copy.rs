//! Copies a folder of notes with all that is in it and compares two of them.

use crate::repo::{Result, fail};
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

/// Each entry with its kind, its rights and its content.
pub(super) type Tree = BTreeMap<PathBuf, String>;

pub(super) fn tree(root: &Path) -> Result<Tree> {
    let mut all = Tree::new();
    let mut open = vec![root.to_owned()];
    while let Some(dir) = open.pop() {
        for entry in dir.read_dir()? {
            let path = entry?.path();
            let meta = path.symlink_metadata()?;
            let mode = meta.permissions().mode();
            let what = if meta.is_symlink() {
                format!("link {:?}", path.read_link()?)
            } else if meta.is_dir() {
                open.push(path.clone());
                format!("folder {mode:o}")
            } else if meta.is_file() {
                format!("file {mode:o} {}", slop_core::hex::sha256(fs::read(&path)?))
            } else {
                let path = path.display();
                return Err(fail(&format!(
                    "{path} is no file, take it out of the notes"
                )));
            };
            let name = path.strip_prefix(root).unwrap_or(&path).to_owned();
            all.insert(name, what);
        }
    }
    Ok(all)
}

/// The entries of the first folder that the second one lacks or has in another form.
pub(super) fn only(one: &Tree, two: &Tree) -> Vec<PathBuf> {
    let missing = one
        .iter()
        .filter(|(name, what)| two.get(*name) != Some(what));
    missing.map(|(name, _)| name.clone()).collect()
}

/// Lets this run write in every folder of a copy that it or a stopped run made.
pub(super) fn open(copy: &Path) -> Result<()> {
    let meta = copy.symlink_metadata()?;
    if !meta.is_dir() {
        return Ok(());
    }
    let mode = meta.permissions().mode();
    if mode & 0o700 != 0o700 {
        fs::set_permissions(copy, fs::Permissions::from_mode(mode | 0o700))?;
    }
    for entry in copy.read_dir()? {
        open(&entry?.path())?;
    }
    Ok(())
}

/// Makes the copy equal to the notes. It deletes in the copy, so nobody else may use that yet.
fn bring(from: &Path, to: &Path) -> Result<()> {
    open(to)?;
    let (notes, have) = (tree(from)?, tree(to)?);
    // The deepest come first, so a folder is empty when its turn comes.
    for name in only(&have, &notes).iter().rev() {
        let path = to.join(name);
        let folder = path.symlink_metadata()?.is_dir();
        if !folder {
            fs::remove_file(path)?;
        } else if notes
            .get(name)
            .is_none_or(|what| !what.starts_with("folder"))
        {
            fs::remove_dir(path)?;
        }
    }
    for name in only(&notes, &have) {
        let (source, path) = (from.join(&name), to.join(&name));
        if notes[&name].starts_with("link") {
            symlink(source.read_link()?, path)?;
        } else if notes[&name].starts_with("folder") {
            fs::create_dir_all(path)?;
        } else {
            fs::copy(&source, &path)?;
            let time = source.metadata()?.modified()?;
            fs::File::open(&path)?.set_modified(time)?;
        }
    }
    // A folder gets its rights last, because it may forbid new files.
    for name in only(&notes, &tree(to)?).iter().rev() {
        if notes[name].starts_with("folder") {
            fs::set_permissions(to.join(name), from.join(name).metadata()?.permissions())?;
        }
    }
    Ok(())
}

/// Copies until nothing changed while the copy ran.
pub(super) fn settle(from: &Path, to: &Path) -> Result<Tree> {
    for _ in 0..5 {
        bring(from, to)?;
        rustix::fs::sync();
        let copy = tree(to)?;
        if tree(from)? == copy {
            return Ok(copy);
        }
    }
    Err(fail(&format!(
        "the notes in {} change all the time, close what writes there and run this command again",
        from.display()
    )))
}

/// A note in a folder that forbids new files changed after the first round.
#[test]
fn a_later_round_reaches_a_closed_folder() {
    let home = tempfile::tempdir().unwrap();
    let (from, to) = (home.path().join("from"), home.path().join("to"));
    let closed = |dir: &Path, mode| {
        fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(mode)).unwrap();
    };
    fs::create_dir_all(from.join("closed")).unwrap();
    fs::create_dir(&to).unwrap();
    for text in ["one", "two"] {
        fs::write(from.join("closed/a.md"), text).unwrap();
        closed(&from, 0o555);
        let copied = settle(&from, &to).unwrap();
        assert_eq!(copied, tree(&from).unwrap());
        assert_eq!(fs::read_to_string(to.join("closed/a.md")).unwrap(), text);
        closed(&from, 0o755);
    }
    closed(&to, 0o755);
}
