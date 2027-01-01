use super::fork::*;
use super::*;

const BRAND: &str = "{\n  \"name\": \"Ikarus\",\n  \"base\": {\n    \"tag\": \"TAG\",\n    \"commit\": \"COMMIT\"\n  }\n}\n";

fn source(t: &Setup, from: &Path, args: &[&str]) -> String {
    t.git(&[&["-C", path(from)], args].concat())
}

/// The first release is in and committed, and the source has a newer one. It changes, adds and removes a file,
/// takes a right away and turns a folder into a file.
fn two() -> (Setup, PathBuf) {
    let t = ours();
    let from = release(&t);
    let commit = source(&t, &from, &["rev-parse", "v1.0.0^{commit}"]);
    let brand = BRAND.replace("TAG", "v1.0.0").replace("COMMIT", &commit);
    fs::create_dir(t.cwd.join("fork")).unwrap();
    put(t.cwd.join("fork/brand.json"), brand);
    t.git(&["add", "."]);
    t.git(&["commit", "-qm", "Name the release"]);
    t.ok(&["fork", "import", "v1.0.0", "--from", path(&from)]);
    t.git(&["commit", "-qm", "Bring the release in"]);

    put(from.join("README.md"), "Newer\n");
    put(from.join("new.txt"), "new\n");
    fs::remove_dir_all(from.join("bin")).unwrap();
    put(from.join("bin"), "a file now\n");
    fs::remove_file(from.join("kept.log")).unwrap();
    source(&t, &from, &["add", "-A"]);
    source(&t, &from, &["commit", "-qm", "Newer"]);
    source(&t, &from, &["tag", "v1.0.10"]);
    (t, from)
}

/// Everything that a stopped import must leave as it was: index with its flags, branches, files and their rights.
fn state(t: &Setup) -> String {
    let mut all = vec![
        t.git(&["ls-files", "-vs"]),
        t.git(&["for-each-ref"]),
        t.git(&["status", "--porcelain", "--ignored"]),
    ];
    let mut files = vec![t.cwd.clone()];
    while let Some(next) = files.pop() {
        let meta = next.symlink_metadata().unwrap();
        let what = if meta.is_symlink() {
            format!("{:?}", fs::read_link(&next).unwrap())
        } else if meta.is_dir() {
            for entry in fs::read_dir(&next).unwrap() {
                let entry = entry.unwrap().path();
                if entry != t.cwd.join(".git") {
                    files.push(entry);
                }
            }
            files.sort();
            String::new()
        } else {
            format!("{:?}", fs::read(&next).unwrap())
        };
        all.push(format!(
            "{} {:o} {what}",
            next.display(),
            meta.permissions().mode()
        ));
    }
    all.sort();
    all.join("\n")
}

#[test]
fn a_newer_release_takes_the_place_of_the_older() {
    let (t, from) = two();
    let old = t.git(&["rev-parse", "orca-releases"]);
    let answer = t.ok(&["fork", "import", "v1.0.10", "--from", path(&from)]);
    assert!(
        answer.contains("v1.0.10 takes the place of v1.0.0"),
        "{answer}"
    );
    assert_eq!(
        t.git(&["diff", "--name-only", "--", "fork", "orca.lock"]),
        ""
    );
    assert_eq!(t.git(&["ls-files", "-o"]), "");
    t.git(&["commit", "-qm", "Bring the newer release in"]);

    let tree = source(&t, &from, &["rev-parse", "v1.0.10^{tree}"]);
    assert_eq!(t.git(&["rev-parse", "HEAD:orca"]), tree);
    assert_eq!(t.git(&["rev-parse", "orca-releases^{tree}"]), tree);
    assert_eq!(t.git(&["rev-list", "--count", "orca-releases"]), "2");
    assert_eq!(t.git(&["rev-parse", "orca-releases^"]), old);
    assert_eq!(text(t.cwd.join("orca/bin")), "a file now\n");
    assert!(!t.cwd.join("orca/kept.log").exists());
    assert_eq!(
        text(t.cwd.join("orca/new.txt")),
        "new
"
    );

    let commit = source(&t, &from, &["rev-parse", "v1.0.10"]);
    let brand = BRAND.replace("TAG", "v1.0.10").replace("COMMIT", &commit);
    assert_eq!(text(t.cwd.join("fork/brand.json")), brand);
    let names = t.git(&["show", "--format=", "--name-only", "HEAD", "--", ":!orca"]);
    assert_eq!(names, "fork/brand.json\norca.lock");
    t.ok(&["fork", "verify", "--from", path(&from)]);

    // As text, nine would come after ten.
    source(&t, &from, &["tag", "v1.0.9", "v1.0.0^{commit}"]);
    t.check(
        &["fork", "import", "v1.0.9", "--from", path(&from)],
        "v1.0.9 is older than v1.0.10",
    );
}

#[test]
fn the_branch_goes_on_from_the_one_on_the_server() {
    let (t, from) = two();
    let old = t.git(&["rev-parse", "orca-releases"]);
    // A fresh checkout knows the branch only from the server.
    t.git(&["update-ref", "refs/remotes/origin/orca-releases", &old]);
    t.git(&["update-ref", "-d", "refs/heads/orca-releases"]);
    t.ok(&["fork", "import", "v1.0.10", "--from", path(&from)]);
    assert_eq!(t.git(&["rev-parse", "refs/heads/orca-releases^"]), old);
    assert_eq!(t.git(&["rev-parse", "origin/orca-releases"]), old);
}

#[test]
fn a_release_that_cannot_replace_the_older_changes_nothing() {
    let (t, from) = two();
    source(&t, &from, &["tag", "v0.9.0"]);
    let refuse = |release: &str, why: &str| {
        let before = state(&t);
        t.check(&["fork", "import", release, "--from", path(&from)], why);
        assert!(before == state(&t), "changed by the refusal: {why}");
    };
    refuse("v1.0.0", "orca/ holds v1.0.0 already");
    refuse("v0.9.0", "v0.9.0 is older than v1.0.0");

    put(t.cwd.join("open"), "open\n");
    refuse("v1.0.10", "commit or remove your changes first");
    fs::remove_file(t.cwd.join("open")).unwrap();

    // Git names no ignored file by itself, and the swap would take it away. The release has the rule `kept.log`.
    put(t.cwd.join("orca/bin/kept.log"), "mine\n");
    refuse("v1.0.10", "orca/bin/kept.log is not part of the release");
    fs::remove_file(t.cwd.join("orca/bin/kept.log")).unwrap();

    // A change that Git was told to overlook.
    t.git(&["update-index", "--assume-unchanged", "orca/README.md"]);
    put(t.cwd.join("orca/README.md"), "mine\n");
    refuse("v1.0.10", "other content on the disk: orca/README.md");
    put(t.cwd.join("orca/README.md"), "Invented\n");
    t.git(&["update-index", "--no-assume-unchanged", "orca/README.md"]);

    let right = t.git(&["rev-parse", "orca-releases"]);
    let other = t.git(&["commit-tree", "-m", "Other", "HEAD:orca"]);
    for name in [
        "refs/remotes/origin/orca-releases",
        "refs/heads/orca-releases",
    ] {
        t.git(&["update-ref", name, &other]);
        refuse("v1.0.10", "ends with another commit than orca.lock names");
        t.git(&["update-ref", name, &right]);
    }

    let good = t.git(&["rev-parse", "HEAD"]);
    put(t.cwd.join("orca/README.md"), "ours\n");
    t.git(&[
        "commit",
        "-qm",
        "Change the release",
        "--",
        "orca/README.md",
    ]);
    refuse("v1.0.10", "v1.0.0 is changed");
    t.git(&["reset", "-q", "--hard", &good]);

    let brand = t.cwd.join("fork/brand.json");
    // The right name at another place does not help.
    let other = text(&brand).replace("v1.0.0", "v1.0.1");
    put(&brand, other.replace("Ikarus", "v1.0.0"));
    t.git(&[
        "commit",
        "-qm",
        "Name another release",
        "--",
        "fork/brand.json",
    ]);
    refuse(
        "v1.0.10",
        "fork/brand.json and orca.lock name different releases",
    );
}

#[test]
fn a_cut_import_brings_the_older_release_back() {
    let (t, from) = two();
    // The launcher hides such files, and the index remembers it.
    t.git(&["update-index", "--skip-worktree", "orca/lines.txt"]);
    let before = state(&t);
    let tool = t.root.join("tools/git");
    let import = ["fork", "import", "v1.0.10", "--from", path(&from)];
    let lock = t.cwd.join(".git/index.lock");
    let touch = format!("touch '{}'", lock.display());
    // The last two come after the folder has moved to its place.
    for (at, what, why) in [
        ("*' rm '*", "exit 3", "git rm failed"),
        ("*read-tree*", "exit 3", "git read-tree failed"),
        ("*update-index*", "exit 3", "git update-index failed"),
        (
            "*update-ref*orca-releases*",
            "exit 3",
            "git update-ref failed",
        ),
        ("*update-ref*orca-releases*", touch.as_str(), "another Git"),
    ] {
        let git =
            format!("#!/bin/sh\ncase \" $* \" in {at}) {what};; esac\nexec /usr/bin/git \"$@\"\n");
        write_program(&tool, git, 0o700);
        t.check(&import, why);
        fs::remove_file(&tool).unwrap();
        let _ = fs::remove_file(&lock);
        assert!(before == state(&t), "not as before after a stop at {at}");
    }
    // What somebody puts into the folder during the import stays there.
    let mine = t.cwd.join("orca/kept.log.mine");
    let git = format!(
        "#!/bin/sh\ncase \"$*\" in *read-tree*) echo mine > '{}';; esac\nexec /usr/bin/git \"$@\"\n",
        mine.display()
    );
    write_program(&tool, git, 0o700);
    t.check(&import, "orca/kept.log.mine is not part of the release");
    assert_eq!(text(&mine), "mine\n");
    fs::remove_file(&tool).unwrap();
    fs::remove_file(&mine).unwrap();
    assert!(before == state(&t));
    // Somebody stages something at the last moment.
    let git = "#!/bin/sh\ncase \"$*\" in *update-ref*orca-releases*) /usr/bin/git update-index --assume-unchanged own;; esac\nexec /usr/bin/git \"$@\"\n";
    write_program(&tool, git, 0o700);
    t.check(&import, "the index changed during the import");
    fs::remove_file(&tool).unwrap();
    assert!(t.git(&["ls-files", "-v", "own"]).starts_with('h'));
    t.git(&["update-index", "--no-assume-unchanged", "own"]);
    assert!(before == state(&t));
    t.ok(&import);
}
