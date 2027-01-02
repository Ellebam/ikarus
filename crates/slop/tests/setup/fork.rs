use super::*;

/// After a commit a newer Git packs the repository in the background and takes folders away that the next call
/// is about to write in.
const NO_TIDYING: [(&str, &str); 2] = [("gc.auto", "0"), ("maintenance.auto", "false")];

/// An invented release with everything that a copy can lose: a program, a link, a file that Git ignores and line
/// ends that a rule of the release would change.
pub(super) fn release(t: &Setup) -> PathBuf {
    let dir = t.root.join("release");
    let git = |args: &[&str]| t.git(&[&["-C", dir.to_str().unwrap()], args].concat());
    fs::create_dir(&dir).unwrap();
    git(&["init", "-qb", "main"]);
    for (key, value) in NO_TIDYING {
        git(&["config", key, value]);
    }
    put(dir.join("README.md"), "Invented\n");
    put(dir.join(".gitignore"), "kept.log\n");
    put(dir.join("kept.log"), "tracked all the same\n");
    put(dir.join("lines.txt"), "one\r\ntwo\r\n");
    put(dir.join("bin/start"), "#!/bin/sh\n");
    mode(dir.join("bin/start"), 0o700);
    symlink("../README.md", dir.join("bin/readme")).unwrap();
    git(&["add", "-f", "."]);
    // The rule comes after the file, so the release keeps bytes that a new `git add` would change.
    put(dir.join(".gitattributes"), "*.txt text eol=lf\n");
    git(&["add", ".gitattributes"]);
    git(&["commit", "-qm", "Release"]);
    git(&["tag", "-am", "First", "v1.0.0"]);
    dir
}

fn imported() -> (Setup, PathBuf) {
    let t = ours();
    let from = release(&t);
    t.ok(&["fork", "import", "v1.0.0", "--from", path(&from)]);
    t.git(&["commit", "-qm", "Bring the release in"]);
    (t, from)
}

pub(super) fn ours() -> Setup {
    let mut t = Setup::new();
    t.cwd = t.root.join("ours");
    fs::create_dir(&t.cwd).unwrap();
    t.git(&["init", "-qb", "main"]);
    let person = [("user.name", "Tester"), ("user.email", "test@example.test")];
    for (key, value) in person.into_iter().chain(NO_TIDYING) {
        t.git(&["config", key, value]);
    }
    put(t.cwd.join("own"), "own\n");
    t.git(&["add", "."]);
    t.git(&["commit", "-qm", "Start"]);
    t
}

pub(super) fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn a_release_comes_in_whole_and_alone() {
    let t = ours();
    let from = release(&t);
    // A filter that the rules of a release could name must not start.
    let mark = t.root.join("started");
    let command = format!("sh -c 'touch {}; cat'", mark.display());
    t.git(&["config", "filter.trap.smudge", &command]);
    put(
        from.join(".gitattributes"),
        "*.txt text eol=lf\nREADME.md filter=trap\nkept.log text eol=crlf\n",
    );
    t.git(&[
        "-C",
        path(&from),
        "commit",
        "-qm",
        "Name a filter",
        "--",
        ".gitattributes",
    ]);
    t.git(&["-C", path(&from), "tag", "v1.0.1"]);
    // A setting of the computer must not send the fetch to another address.
    let other = format!("[url \"/nowhere/\"]\ninsteadOf = {}\n", path(&from));
    put(t.home.join(".gitconfig"), other);

    // Others on this computer must not read the files on their way.
    let seen = t.root.join("seen");
    let git = format!(
        "#!/bin/sh\ncase \"$*\" in *'init -q --bare'*) ls -ld . > '{}';; esac\nexec /usr/bin/git \"$@\"\n",
        seen.display()
    );
    write_program(&t.root.join("tools/git"), git, 0o700);
    t.ok(&["fork", "import", "v1.0.1", "--from", path(&from)]);
    assert!(text(&seen).starts_with("drwx------"), "{}", text(&seen));
    t.git(&["commit", "-qm", "Bring the release in"]);
    let tree = t.git(&["-C", path(&from), "rev-parse", "v1.0.1^{tree}"]);
    assert_eq!(t.git(&["rev-parse", "HEAD:orca"]), tree);
    assert_eq!(t.git(&["rev-parse", "orca-releases^{tree}"]), tree);
    assert_eq!(t.git(&["rev-list", "--count", "orca-releases"]), "1");
    assert_eq!(t.git(&["tag"]), "");
    assert_eq!(t.git(&["rev-parse", "--is-shallow-repository"]), "false");
    assert_eq!(
        fs::read(t.cwd.join("orca/lines.txt")).unwrap(),
        b"one\r\ntwo\r\n"
    );
    assert!(!mark.exists());
    let answer = t.ok(&["fork", "verify", "--from", path(&from)]);
    assert!(
        answer.contains("7 files, 1 of them programs, 1 links, 1 that Git would ignore"),
        "{answer}"
    );
}

#[test]
fn each_change_of_the_release_is_named() {
    let (t, from) = imported();
    let verify = ["fork", "verify", "--from", path(&from)];
    let lines = t.cwd.join("orca/lines.txt");
    // Git shows no change here, because its rule for this file hides the line ends.
    fs::write(&lines, "one\ntwo\r\n").unwrap();
    t.check(&verify, "other content on the disk: orca/lines.txt");
    fs::write(&lines, "one\r\ntwo\r\n").unwrap();
    t.ok(&verify);

    let start = t.cwd.join("orca/bin/start");
    mode(&start, 0o600);
    t.check(&verify, "other kind or right: orca/bin/start");
    mode(&start, 0o700);
    let link = t.cwd.join("orca/bin/readme");
    fs::remove_file(&link).unwrap();
    t.check(&verify, "missing on the disk: orca/bin/readme");
    symlink("start", &link).unwrap();
    t.check(&verify, "other target of the link: orca/bin/readme");
    fs::remove_file(&link).unwrap();
    symlink("../README.md", &link).unwrap();
    t.ok(&verify);

    // A hidden file is fine only where the launcher puts its own.
    t.git(&["update-index", "--skip-worktree", "orca/kept.log"]);
    fs::remove_file(t.cwd.join("orca/kept.log")).unwrap();
    t.check(&verify, "missing on the disk: orca/kept.log");
    t.git(&["update-index", "--no-skip-worktree", "orca/kept.log"]);
    t.git(&["rm", "-q", "orca/kept.log"]);
    t.git(&["commit", "-qm", "Lose a file"]);
    t.check(&verify, "missing in the commit: orca/kept.log");
    t.git(&["reset", "-q", "--hard", "HEAD~1"]);
    t.ok(&verify);

    // The commit counts, also when the index and the disk hold the right files.
    fs::write(&lines, "other").unwrap();
    t.git(&["commit", "-qam", "Change a file"]);
    t.git(&["checkout", "-q", "HEAD~1", "--", "orca"]);
    t.check(&verify, "other content in the commit: orca/lines.txt");
    t.git(&["reset", "-q", "--hard", "HEAD~1"]);
    // A folder without files is no file with another content, but another release all the same.
    let good = t.git(&["rev-parse", "HEAD"]);
    let empty = t.git(&["hash-object", "-wt", "tree", "/dev/null"]);
    let tree = |rows: String| {
        let mut cmd = t.cmd("git");
        cmd.arg("mktree");
        t.run(cmd, &rows, "").trim().to_owned()
    };
    let rows = t.git(&["ls-tree", "HEAD:orca"]);
    let folder = tree(format!("{rows}\n040000 tree {empty}\tvoid\n"));
    let root = t.git(&["ls-tree", "HEAD"]);
    let old = t.git(&["rev-parse", "HEAD:orca"]);
    let all = tree(root.replace(&old, &folder) + "\n");
    let bad = t.git(&["commit-tree", "-p", "HEAD", "-m", "Empty", &all]);
    t.git(&["update-ref", "HEAD", &bad]);
    t.check(&verify, "another tree in the commit");
    t.git(&["update-ref", "HEAD", &good]);
    t.ok(&verify);

    let lock = t.cwd.join("orca.lock");
    let kept = text(&lock);
    fs::write(&lock, kept.replace("v1.0.0", "v3.0.0")).unwrap();
    t.check(&verify, "orca.lock has changes without a commit");
    fs::write(&lock, kept).unwrap();
    t.ok(&verify);

    // The branch must hold the release, also when the folder does.
    let wrong = t.git(&["commit-tree", "-m", "Wrong", "HEAD^{tree}"]);
    let right = t.git(&["rev-parse", "orca-releases"]);
    t.git(&["update-ref", "refs/heads/orca-releases", &wrong]);
    t.check(&verify, "missing in orca-releases: README.md");
    t.git(&["update-ref", "refs/heads/orca-releases", &right]);
    t.ok(&verify);
}

#[test]
fn a_moved_tag_is_refused() {
    let (t, from) = imported();
    let source = path(&from);
    let verify = ["fork", "verify", "--from", source];
    t.ok(&verify);
    // A new tag on the same commit is another tag too.
    t.git(&["-C", source, "tag", "-fam", "Again", "v1.0.0"]);
    t.check(&verify, "the tag v1.0.0 moved");
    t.check(
        &["fork", "import", "v1.0.0", "--from", source],
        "the tag v1.0.0 moved",
    );
}

#[test]
fn an_unsafe_release_leaves_nothing_behind() {
    let t = ours();
    let from = release(&t);
    let source = path(&from);
    let blob = t.git(&["-C", source, "rev-parse", "HEAD:README.md"]);
    let commit = t.git(&["-C", source, "rev-parse", "HEAD"]);
    put(from.join("target"), "../../outside");
    let link = t.git(&["-C", source, "hash-object", "-w", "target"]);
    // `bin/readme` could be a link to another folder, so a way up behind it can end anywhere.
    put(from.join("target"), "bin/readme/../README.md");
    let through = t.git(&["-C", source, "hash-object", "-w", "target"]);
    put(from.join("target"), "start\n");
    let line = t.git(&["-C", source, "hash-object", "-w", "target"]);
    for (entry, why) in [
        (format!("160000,{commit},part"), "neither file nor link"),
        (format!("120000,{link},bin/out"), "link leaves the release"),
        (format!("100644,{blob},line\nend"), "unsafe file name"),
        (format!("100644,{blob},readme.MD"), "upper and lower case"),
        (format!("100644,{blob},BIN/other"), "upper and lower case"),
        (format!("120000,{through},over"), "link leaves the release"),
        (format!("120000,{line},bin/line"), "link leaves the release"),
    ] {
        t.git(&["-C", source, "update-index", "--add", "--cacheinfo", &entry]);
        t.git(&["-C", source, "commit", "-qm", "Unsafe"]);
        t.git(&["-C", source, "tag", "-f", "v2.0.0"]);
        t.check(&["fork", "import", "v2.0.0", "--from", source], why);
        assert_eq!(t.git(&["status", "--porcelain"]), "");
        assert_eq!(t.git(&["branch", "--list", "orca-releases"]), "");
        t.git(&["-C", source, "reset", "-q", "--hard", "v1.0.0"]);
    }
    t.check(
        &["fork", "import", "main", "--from", source],
        "such as v1.2.3",
    );
    for address in [
        "https://user:SYNTHETIC_99@example.invalid/a",
        "https://example.invalid/a?token=SYNTHETIC_99",
    ] {
        // `check` also refuses an answer that repeats the invented value.
        t.check(
            &["fork", "import", "v1.0.0", "--from", address],
            "without a login",
        );
    }

    // A file with a change that Git was told to overlook keeps it.
    t.git(&["update-index", "--assume-unchanged", "own"]);
    fs::write(t.cwd.join("own"), "mine\n").unwrap();
    // Git cannot stage the lock here.
    let rules = t.cwd.join(".git/info/attributes");
    put(&rules, "orca.lock filter=broken\n");
    for (key, value) in [("clean", "false"), ("required", "true")] {
        t.git(&["config", &format!("filter.broken.{key}"), value]);
    }
    t.check(
        &["fork", "import", "v1.0.0", "--from", source],
        "git add failed",
    );
    fs::remove_file(rules).unwrap();
    assert_eq!(t.git(&["status", "--porcelain"]), "");
    assert_eq!(t.git(&["branch", "--list", "orca-releases"]), "");
    assert!(!t.cwd.join("orca").exists());
    assert_eq!(text(t.cwd.join("own")), "mine\n");
    put(t.cwd.join(".git/info/exclude"), "orca.lock\n");
    t.ok(&["fork", "import", "v1.0.0", "--from", source]);
    assert!(t.git(&["status", "--porcelain"]).contains("A  orca.lock"));
}

#[test]
fn a_failed_import_takes_back_only_its_own_files() {
    let t = ours();
    let from = release(&t);
    let import = ["fork", "import", "v1.0.0", "--from", path(&from)];
    let tool = t.root.join("tools/git");
    // Runs a line in our repository right before Git writes the files of the release.
    let meanwhile = |line: &str| {
        let git = format!(
            "#!/bin/sh\ncase \"$*\" in *read-tree*) {line};; esac\nexec /usr/bin/git \"$@\"\n"
        );
        write_program(&tool, git, 0o700);
    };
    let alone = || {
        assert_eq!(t.git(&["branch", "--list", "orca-releases"]), "");
        assert_eq!(t.git(&["ls-files", "--", "orca"]), "");
        let names = fs::read_dir(&t.cwd).unwrap();
        let names: Vec<_> = names.map(|e| e.unwrap().file_name()).collect();
        assert!(
            names
                .iter()
                .all(|n| n == ".git" || n == "own" || n == "orca"),
            "{names:?}"
        );
    };

    // A checkout that leaves the folder out gets the whole release too.
    t.git(&["sparse-checkout", "set", "--no-cone", "/*", "!/orca/"]);

    // Somebody works in the same folder while the release is on its way.
    meanwhile("mkdir orca; echo mine > orca/README.md; echo mine > orca/draft");
    t.check(&import, "orca/ came up during the import");
    alone();
    for name in ["orca/README.md", "orca/draft"] {
        assert_eq!(text(t.cwd.join(name)), "mine\n");
    }
    assert_eq!(t.git(&["diff", "--cached", "--name-only"]), "");
    fs::remove_dir_all(t.cwd.join("orca")).unwrap();

    // Git stops in the middle of the files.
    meanwhile(
        "mkdir \"$GIT_WORK_TREE/orca\"; echo half > \"$GIT_WORK_TREE/orca/lines.txt\"; exit 1",
    );
    t.check(&import, "git read-tree failed");
    alone();
    assert!(!t.cwd.join("orca").exists());

    // Another Git holds the index, so nothing can be taken back there.
    meanwhile("touch .git/index.lock");
    t.check(&import, "git rm -rf --sparse --cached orca orca.lock");
    alone();
    assert!(!t.cwd.join("orca").exists());
    fs::remove_file(&tool).unwrap();
    fs::remove_file(t.cwd.join(".git/index.lock")).unwrap();
    t.git(&[
        "rm",
        "-rfq",
        "--sparse",
        "--cached",
        "--ignore-unmatch",
        "orca",
        "orca.lock",
    ]);
    t.ok(&import);
    t.git(&["commit", "-qm", "Bring the release in"]);
    t.ok(&["fork", "verify", "--from", path(&from)]);
}

#[test]
fn a_wrong_call_says_what_is_wrong_with_it() {
    let (mut t, from) = imported();
    let source = path(&from);
    t.check(
        &["fork", "verify", "v1.0.0", "--from", source],
        "`ikarus fork verify` takes no release, it reads the one in orca.lock",
    );
    for other in ["", "missing", "git@example.invalid:a/b.git"] {
        t.check(
            &["fork", "verify", "--from", other],
            "--from is neither a folder on this computer nor an https address without a login",
        );
    }
    // GitHub asks for a name when there is no such repository.
    let git = "#!/bin/sh\ncase \"$*\" in *' fetch '*) echo \"fatal: could not read Username for 'https://example.invalid'\" >&2; exit 128;; esac\nexec /usr/bin/git \"$@\"\n";
    let tool = t.root.join("tools/git");
    write_program(&tool, git, 0o700);
    t.check(
        &["fork", "verify", "--from", "https://example.invalid/a"],
        "the source wants a login, or has no such repository",
    );
    fs::remove_file(&tool).unwrap();

    // From a folder inside, the top is meant. A named root must be the top.
    let inside = t.cwd.join("orca/bin");
    let top = std::mem::replace(&mut t.cwd, inside);
    t.ok(&["fork", "verify", "--from", source]);
    t.ok(&["fork", "verify", "--from", "../../../release"]);
    t.check(
        &["fork", "verify", "--root", ".", "--from", source],
        "--root is not the top of a repository",
    );
    t.cwd = top;

    // A lock with another tag names the same commit as the source, so both are named.
    let lock = t.cwd.join("orca.lock");
    let tag = t.git(&["-C", source, "rev-parse", "v1.0.0"]);
    let commit = t.git(&["-C", source, "rev-parse", "v1.0.0^{commit}"]);
    put(&lock, text(&lock).replace(&tag, &"1".repeat(40)));
    t.git(&["commit", "-qm", "Another tag", "--", "orca.lock"]);
    let was = format!(
        "orca.lock names tag {} with commit {commit}",
        "1".repeat(40)
    );
    for part in [
        "the tag v1.0.0 moved, or somebody changed orca.lock",
        was.as_str(),
        &format!("the source names tag {tag} with commit {commit}"),
    ] {
        t.check(&["fork", "verify", "--from", source], part);
    }
}
