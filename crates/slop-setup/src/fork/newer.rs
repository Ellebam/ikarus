//! Puts a newer release in the place of the older one, or leaves everything as it was.
use super::*;

/// Names the release for the programs that build the app. Only `base` in it follows the lock.
const BRAND: &str = "fork/brand.json";

/// Reads a file that the import writes again. A link would lead the write to another place, and a change that Git
/// overlooks would get lost. None when neither Git nor the disk has the file.
fn plain(root: &Path, name: &str) -> io::Result<Option<String>> {
    let (path, row) = (
        root.join(name),
        git(root, &["ls-files", "-sz", "--", name])?,
    );
    if row.is_empty() && path.symlink_metadata().is_err() {
        return Ok(None);
    }
    let real = path.canonicalize().is_ok_and(|real| real == path) && path.is_file();
    let blob = row
        .strip_prefix("100644 ")
        .and_then(|row| row.split(' ').next());
    let kept = blob.and_then(|blob| git(root, &["cat-file", "blob", blob]).ok());
    let kept = kept
        .filter(|kept| real && fs::read(&path).is_ok_and(|disk| disk == kept.as_bytes()))
        .ok_or_else(|| {
            bad(format!(
                "{name} must be a plain file, the same on the disk as in the last commit"
            ))
        })?;
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .map_err(|e| bad(format!("{name} cannot be written: {e}")))?;
    Ok(Some(kept))
}

/// The end of the branch here, or nothing when only the server has it. Anything else than the release of the lock
/// is refused, because the new commit would take the place of one that somebody else made.
fn tip(root: &Path, old: &Lock) -> io::Result<String> {
    let read = |place: &str| {
        let name = format!("refs/{place}/{BRANCH}");
        git(root, &["rev-parse", "-q", "--verify", &name]).unwrap_or_default()
    };
    let other = |tip: &str| !tip.is_empty() && tip != old.import;
    let (here, there) = (read("heads"), read("remotes/origin"));
    if here.is_empty() && there.is_empty() {
        return Err(no_branch());
    }
    let why = format!("ends with another commit than {LOCK} names");
    if other(&here) {
        let import = old.import.escape_debug();
        return Err(bad(format!(
            "the branch {BRANCH} {why}. When another worktree or branch brought a release in, take that branch in first. Otherwise set it back with `git update-ref refs/heads/{BRANCH} {import}`"
        )));
    }
    if other(&there) {
        return Err(bad(format!(
            "the branch {BRANCH} of the server {why}. Deliver the release here, or take the newest main in first"
        )));
    }
    Ok(here)
}

/// The text of the brand file for the new release. Without the file there is nothing to write.
fn brand(root: &Path, old: &Lock, new: &Lock) -> io::Result<Option<String>> {
    let Some(text) = plain(root, BRAND)? else {
        return Ok(None);
    };
    let file: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| bad(format!("{BRAND}: {e}")))?;
    let base = &file["base"];
    let same = base["tag"] == old.release.as_str() && base["commit"] == old.commit.as_str();
    let pairs = [(&old.release, &new.release), (&old.commit, &new.commit)];
    // The rest of the file keeps its form, so each old value must stand in it once.
    let quoted = |value: &str| format!("\"{value}\"");
    let once = |(was, _): &(&String, _)| text.matches(&quoted(was)).count() == 1;
    if !same || !pairs.iter().all(once) {
        return Err(bad(format!("{BRAND} and {LOCK} name different releases")));
    }
    let put = |text: String, (was, is): (&String, &String)| text.replace(&quoted(was), &quoted(is));
    Ok(Some(pairs.into_iter().fold(text, put)))
}

/// Refuses when something that the import changes is not as the old release left it. Git does not name an ignored
/// file in the folder by itself, and the change of the folder would take it away.
fn untouched(root: &Path, old: &Lock) -> io::Result<()> {
    plain(root, LOCK)?;
    brand(root, old, old)?;
    tip(root, old)?;
    let branch = format!("refs/heads/{BRANCH}");
    let stands = ["for-each-ref", "--format=%(worktreepath)", &branch];
    if !git(root, &stands)?.is_empty() {
        return Err(bad(format!(
            "another worktree stands on the branch {BRANCH}, switch it to another one first"
        )));
    }
    let other = git(root, &["ls-files", "-oz", "--", FOLDER])?;
    if let Some(name) = other.split_terminator('\0').next() {
        return Err(bad(format!(
            "{} is not part of the release, move it away first",
            name.escape_debug()
        )));
    }
    let mut wrong = vec![];
    // The branch itself was looked at above, and a move of it since then gets its own sentence later.
    compare(
        root,
        old,
        &old.tree,
        std::slice::from_ref(&old.import),
        &mut wrong,
    )?;
    changed(old, wrong)
}

/// Everything on the disk and in Git that has to go back when a step fails.
struct Back<'a> {
    root: &'a Path,
    /// The old folder waits here.
    aside: PathBuf,
    files: Vec<(&'static str, Vec<u8>)>,
    branch: Option<[String; 3]>,
}

impl Back<'_> {
    fn go(&self) -> io::Result<()> {
        let (old, folder) = (self.aside.join("old"), self.root.join(FOLDER));
        if old.symlink_metadata().is_ok() {
            if folder.symlink_metadata().is_ok() {
                fs::rename(&folder, self.aside.join("failed"))?;
            }
            fs::rename(old, folder)?;
        }
        for (name, bytes) in &self.files {
            fs::write(self.root.join(name), bytes)?;
        }
        match &self.branch {
            Some([name, new, old]) if old.is_empty() => {
                git(self.root, &["update-ref", "-d", name, new])?;
            }
            Some([name, new, old]) => {
                git(self.root, &["update-ref", name, old, new])?;
            }
            None => {}
        }
        Ok(())
    }
}

/// Puts the new index in the place of the one that it was made from. Git itself takes the same lock.
fn install(index: &Path, before: &[u8], after: &Path) -> io::Result<()> {
    let mut lock = index.as_os_str().to_owned();
    lock.push(".lock");
    let lock = PathBuf::from(lock);
    let mut file = fs::File::create_new(&lock)
        .map_err(|e| bad(format!("another Git works in this checkout: {e}")))?;
    let mut put = || {
        if fs::read(index)? != before {
            return Err(bad("the index changed during the import, try again"));
        }
        file.write_all(&fs::read(after)?)?;
        fs::rename(&lock, index)
    };
    put().inspect_err(|_| {
        let _ = fs::remove_file(&lock);
    })
}

pub(super) fn import(root: &Path, source: &str, release: &str, old: &Lock) -> io::Result<String> {
    untouched(root, old)?;
    let (dir, mut lock) = fetch(source, release, true)?;
    let from = dir.path();
    let files = entries(from, &lock.tree)?;
    safe(from, &files)?;
    carry(root, from, &lock)?;
    let text = format!("Orca {release}");
    let commit = ["commit-tree", "-p", &old.import, "-m", &text, &lock.tree];
    lock.import = git(root, &commit)?;

    // All is made ready beside the folder. Until the last steps nothing in its place changes.
    let temp = tempfile::Builder::new().prefix(ASIDE).tempdir_in(root)?;
    let aside = temp.path().to_owned();
    let index = ours(root, "index")?;
    let before = fs::read(&index)?;
    let ready = aside.join("index");
    fs::write(&ready, &before)?;
    let staged = |args: &[&str]| git_with(root, &[("GIT_INDEX_FILE", &ready)], args);
    staged(&["rm", "-rqf", "--sparse", "--cached", "--", FOLDER])?;
    fs::create_dir(aside.join("new"))?;
    write(root, from, &lock, &ready, &aside.join("new"))?;
    let text = toml::to_string(&lock).map_err(|e| bad(e.to_string()))?;
    let mut texts = vec![(LOCK, text)];
    texts.extend(brand(root, old, &lock)?.map(|text| (BRAND, text)));
    for (name, text) in &texts {
        fs::write(aside.join("text"), text)?;
        let path = aside.join("text");
        let path = path.to_str().ok_or_else(|| bad("invalid path"))?;
        let blob = git(root, &["hash-object", "-w", "--no-filters", "--", path])?;
        let entry = format!("100644,{blob},{name}");
        staged(&["update-index", "--cacheinfo", &entry])?;
    }

    // Somebody can have worked in the folder in the meantime.
    untouched(root, old)?;
    let branch = format!("refs/heads/{BRANCH}");
    // A release that came onto the branch since the look above stays there.
    let here = tip(root, old)?;
    let mut back = Back {
        root,
        aside: aside.clone(),
        files: vec![],
        branch: None,
    };
    for (name, _) in &texts {
        let kept = plain(root, name)?.unwrap_or_default();
        back.files.push((name, kept.into_bytes()));
    }
    let mut swap = || {
        fs::rename(root.join(FOLDER), aside.join("old"))?;
        fs::rename(aside.join("new").join(FOLDER), root.join(FOLDER))?;
        for (name, text) in &texts {
            fs::write(root.join(name), text)?;
        }
        advance(root, &branch, &lock.import, &here)?;
        back.branch = Some([branch.clone(), lock.import.clone(), here.clone()]);
        install(&index, &before, &ready)
    };
    if let Err(e) = swap() {
        return Err(match back.go() {
            Ok(()) => e,
            Err(second) => {
                // The old files must not go with the temporary folder.
                let kept = temp.keep();
                bad(format!(
                    "{e}\nthe older release did not come back whole: {second}\nits files are in {}",
                    kept.display()
                ))
            }
        });
    }
    let left = match temp.close() {
        Ok(()) => String::new(),
        Err(_) => format!(
            "\nThe older files in {} could not be removed, delete that folder.",
            aside.display()
        ),
    };
    Ok(format!(
        "{release} takes the place of {} on the branch {BRANCH} and staged as {FOLDER}/, {} files\ncommit {}\ntree {}\nNothing is pushed. Commit, then run `ikarus fork verify`, with the same --from if you gave one.{left}",
        old.release,
        files.len(),
        lock.commit,
        lock.tree
    ))
}
