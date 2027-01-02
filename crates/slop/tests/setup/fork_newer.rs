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
    // The release asks for other line ends than this file has. Git sees that only when it reads the file, so
    // the file gets a time that the index never has. Otherwise the answer would depend on the clock.
    if let Ok(file) = fs::File::open(t.cwd.join("orca/lines.txt")) {
        file.set_modified(std::time::UNIX_EPOCH).unwrap();
    }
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
    for odd in ["1.1.0", "vv1.1.0", "v01.1.0", "v1.1", "v1.1.0-rc.1"] {
        source(&t, &from, &["tag", odd]);
        refuse(odd, "give a release such as v1.2.3");
    }
    source(&t, &from, &["tag", "v1.1.1", "v1.0.10^{tree}"]);
    refuse("v1.1.1", "the tag v1.1.1 is no commit in the source");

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

/// Each place is cut in a checkout of its own.
fn cut(places: &[(&str, &str, &str)]) {
    let (t, from) = two();
    // The launcher hides such files, and the index remembers it.
    t.git(&["update-index", "--skip-worktree", "orca/lines.txt"]);
    let before = state(&t);
    let tool = t.root.join("tools/git");
    let import = ["fork", "import", "v1.0.10", "--from", path(&from)];
    let lock = t.cwd.join(".git/index.lock");
    let touch = format!("touch '{}'", lock.display());
    for (at, what, why) in places {
        let what = if *what == "touch" { &touch } else { *what };
        let git =
            format!("#!/bin/sh\ncase \" $* \" in {at}) {what};; esac\nexec /usr/bin/git \"$@\"\n");
        write_program(&tool, git, 0o700);
        t.check(&import, why);
        fs::remove_file(&tool).unwrap();
        let _ = fs::remove_file(&lock);
        assert!(before == state(&t), "not as before after a stop at {at}");
    }
    t.ok(&import);
}

#[test]
fn a_cut_before_the_folder_moves_brings_the_older_release_back() {
    cut(&[
        ("*' rm '*", "exit 3", "git rm failed"),
        ("*read-tree*", "exit 3", "git read-tree failed"),
        ("*update-index*", "exit 3", "git update-index failed"),
    ]);
}

#[test]
fn a_cut_after_the_folder_moved_brings_the_older_release_back() {
    let at = "*update-ref*orca-releases*";
    cut(&[
        (at, "exit 3", "git update-ref failed"),
        (at, "touch", "another Git"),
    ]);
}

#[test]
fn what_somebody_does_during_the_import_stays() {
    let (t, from) = two();
    t.git(&["update-index", "--skip-worktree", "orca/lines.txt"]);
    let before = state(&t);
    let tool = t.root.join("tools/git");
    let import = ["fork", "import", "v1.0.10", "--from", path(&from)];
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
    let git = "#!/bin/sh\ncase \"$*\" in *read-tree*) touch .git/ready;; *-vsz*) [ ! -e .git/ready ] || echo >> fork/brand.json;; esac\nexec /usr/bin/git \"$@\"\n";
    write_program(&tool, git, 0o700);
    t.check(&import, "fork/brand.json must be a plain file");
    fs::remove_file(&tool).unwrap();
    fs::remove_file(t.cwd.join(".git/ready")).unwrap();
    assert!(text(t.cwd.join("fork/brand.json")).ends_with("\n\n"));
    t.git(&["checkout", "-q", "--", "fork/brand.json"]);
    mode(t.cwd.join("fork/brand.json"), 0o600);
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

#[test]
fn a_file_that_names_the_release_must_be_a_plain_one() {
    let (t, from) = two();
    let good = t.git(&["rev-parse", "HEAD"]);
    let refuse = |why: &str| {
        let before = state(&t);
        t.check(&["fork", "import", "v1.0.10", "--from", path(&from)], why);
        assert!(before == state(&t), "changed by the refusal: {why}");
    };
    let brand = t.cwd.join("fork/brand.json");
    for (name, file) in [
        ("fork/brand.json", brand.clone()),
        ("orca.lock", t.cwd.join("orca.lock")),
    ] {
        let why =
            format!("{name} must be a plain file, the same on the disk as in the last commit");
        // Git overlooks the link. A write would go to its target, which can lie outside.
        let outside = t.root.join("outside");
        let kept = text(&file);
        t.git(&["update-index", "--skip-worktree", name]);
        fs::rename(&file, &outside).unwrap();
        symlink(&outside, &file).unwrap();
        refuse(&why);
        assert_eq!(text(&outside), kept);
        fs::remove_file(&file).unwrap();
        put(&file, kept.replace("v1.0.0", "v1.0.1"));
        refuse(&why);
        t.git(&["update-index", "--no-skip-worktree", name]);
        t.git(&["reset", "-q", "--hard", &good]);
    }
    let why = "fork/brand.json must be a plain file";
    for target in ["../missing", "../own"] {
        fs::remove_file(&brand).unwrap();
        symlink(target, &brand).unwrap();
        t.git(&["commit", "-qam", "Link"]);
        refuse(why);
        t.git(&["reset", "-q", "--hard", &good]);
    }
    mode(&brand, 0o700);
    t.git(&["commit", "-qam", "Right"]);
    refuse(why);
    t.git(&["reset", "-q", "--hard", &good]);

    for (content, why) in [
        (
            "[]\n",
            "fork/brand.json and orca.lock name different releases",
        ),
        ("{\n", "fork/brand.json: EOF while parsing"),
    ] {
        put(&brand, content);
        t.git(&["commit", "-qam", "Other content"]);
        refuse(why);
        t.git(&["reset", "-q", "--hard", &good]);
    }

    t.git(&["rm", "-rfq", "orca"]);
    t.git(&["commit", "-qm", "Lose the folder"]);
    refuse("no whole folder orca/ in the index");
    t.git(&["reset", "-q", "--hard", &good]);

    // The branch would move under that worktree.
    let other = t.root.join("other");
    t.git(&["worktree", "add", "-q", path(&other), "orca-releases"]);
    refuse("another worktree stands on the branch orca-releases");
    t.git(&["worktree", "remove", "--force", path(&other)]);

    // Without that file there is nothing to name.
    t.git(&["rm", "-q", "fork/brand.json"]);
    t.git(&["commit", "-qm", "No brand"]);
    t.ok(&["fork", "import", "v1.0.10", "--from", path(&from)]);
}

/// The commands that the page gives below a heading.
fn page(heading: &str) -> String {
    let page = text(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/orca-import.md"
    ));
    let (_, rest) = page.split_once(heading).unwrap();
    let (_, rest) = rest.split_once("```sh\n").unwrap();
    rest.split_once("```").unwrap().0.to_owned()
}

/// Stops the import for good at each of these calls of Git, and once not at all. Then the commands of the page
/// must bring everything back.
fn way_back(t: &Setup, import: &[&str], heading: &str, stops: &[&str]) {
    let before = state(t);
    let tool = t.root.join("tools/git");
    for at in [stops, &["never) exit"]].concat() {
        let git = format!("#!/bin/sh\ncase \"$*\" in {at};; esac\nexec /usr/bin/git \"$@\"\n");
        write_program(&tool, git, 0o700);
        let out = t.cmd(&t.slop).args(import).output().unwrap();
        assert_eq!(out.status.success(), at == "never) exit", "{at}");
        fs::remove_file(&tool).unwrap();
        assert!(before != state(t), "nothing to bring back: {at}");
        if !out.status.success() {
            t.check(import, "docs/orca-import.md says how to go back");
        }
        let mut sh = t.cmd("/bin/sh");
        sh.args(["-ec", &page(heading)]);
        t.run(sh, "", "");
        assert!(before == state(t), "not as before: {at}");
    }
    t.ok(import);
}

#[test]
fn the_page_brings_the_older_release_back_after_a_stop() {
    let (t, from) = two();
    // Git gives each file the usual rights.
    fs::remove_file(t.cwd.join("fork/brand.json")).unwrap();
    t.git(&["checkout", "-q", "--", "fork/brand.json"]);
    let import = ["fork", "import", "v1.0.10", "--from", path(&from)];
    let stops = [
        "*read-tree*) kill -9 $PPID; exit",
        "*update-ref*orca-releases*) kill -9 $PPID; exit",
        "*update-ref*orca-releases*) /usr/bin/git \"$@\"; kill -9 $PPID; exit",
    ];
    way_back(&t, &import, "### Back to the older release", &stops);
}

#[test]
fn the_page_takes_a_first_release_away_after_a_stop() {
    let t = ours();
    let from = release(&t);
    let import = ["fork", "import", "v1.0.0", "--from", path(&from)];
    let stops = [
        "*update-ref*orca-releases*) /usr/bin/git \"$@\"; kill -9 $PPID; exit",
        "*read-tree*) kill -9 $PPID; exit",
        "*read-tree*) /usr/bin/git \"$@\"; kill -9 $PPID; exit",
    ];
    way_back(&t, &import, "### Back to no release", &stops);
}

#[test]
fn two_imports_at_once_never_take_a_release_off_the_branch() {
    let (t, from) = two();
    let tool = t.root.join("tools/git");
    // Another worktree finishes its import while this one looks at its folder for the last time.
    let other = t.git(&[
        "commit-tree",
        "-p",
        "orca-releases",
        "-m",
        "Other",
        "HEAD:orca",
    ]);
    let old = t.git(&["rev-parse", "orca-releases"]);
    // Right after the branch was read, and after all files were.
    for at in ["*for-each-ref*", "*-vsz*"] {
        let git = format!(
            "#!/bin/sh\ncase \"$*\" in *read-tree*) touch .git/ready;; {at}) [ ! -e .git/ready ] || /usr/bin/git update-ref refs/heads/orca-releases {other};; esac\nexec /usr/bin/git \"$@\"\n"
        );
        write_program(&tool, git, 0o700);
        t.check(
            &["fork", "import", "v1.0.10", "--from", path(&from)],
            "ends with another commit than orca.lock names. When another worktree",
        );
        fs::remove_file(&tool).unwrap();
        fs::remove_file(t.cwd.join(".git/ready")).unwrap();
        assert_eq!(t.git(&["rev-parse", "orca-releases"]), other);
        assert_eq!(t.git(&["diff", "--cached", "--name-only"]), "");
        assert_eq!(text(t.cwd.join("orca/README.md")), "Invented\n");
        t.git(&["update-ref", "refs/heads/orca-releases", &old]);
    }
}

#[test]
fn a_refusal_names_the_next_step() {
    let (t, from) = two();
    let import = ["fork", "import", "v1.0.10", "--from", path(&from)];
    let right = t.git(&["rev-parse", "orca-releases"]);
    let other = t.git(&["commit-tree", "-p", &right, "-m", "Other", "HEAD:orca"]);

    // An import that nobody committed leaves the branch ahead, and the files are fine.
    t.git(&["update-ref", "refs/heads/orca-releases", &other]);
    let step = format!("set it back with `git update-ref refs/heads/orca-releases {right}`");
    t.check(&import, &step);
    t.git(&["update-ref", "refs/heads/orca-releases", &right]);

    t.git(&["update-ref", "refs/remotes/origin/orca-releases", &other]);
    t.check(&import, "take the newest main in first");
    t.git(&["update-ref", "-d", "refs/remotes/origin/orca-releases"]);

    t.git(&["update-ref", "-d", "refs/heads/orca-releases"]);
    let fetch = "run `git fetch origin refs/heads/orca-releases:refs/heads/orca-releases`";
    t.check(&import, fetch);
    t.check(&["fork", "verify", "--from", path(&from)], fetch);
    t.git(&["update-ref", "refs/heads/orca-releases", &right]);

    for name in ["orca.lock", "fork/brand.json"] {
        mode(t.cwd.join(name), 0o400);
        t.check(&import, &format!("{name} cannot be written"));
        mode(t.cwd.join(name), 0o600);
    }
    let empty = t.root.join("empty");
    fs::create_dir(&empty).unwrap();
    t.check(
        &["fork", "import", "v1.0.10", "--from", path(&empty)],
        "does not appear to be a git repository",
    );
    assert_eq!(t.git(&["diff", "--cached", "--name-only"]), "");

    // The older files cannot go, so the answer names them.
    mode(t.cwd.join("orca/bin"), 0o500);
    let answer = t.ok(&import);
    assert!(answer.contains("could not be removed"), "{answer}");
    for entry in fs::read_dir(&t.cwd).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name().to_string_lossy().starts_with(".orca-") {
            assert!(answer.contains(path(&entry.path())), "{answer}");
            mode(entry.path().join("old/bin"), 0o700);
            return;
        }
    }
    panic!("nothing was left");
}

/// After a race the loser can run the commands of the page. The release of the other worktree stays on the branch.
#[test]
fn the_way_back_leaves_the_release_of_another_worktree_alone() {
    let clean = |t: &Setup, at: &Path, heading: &str| {
        let mut sh = t.cmd("/bin/sh");
        sh.current_dir(at).args(["-ec", &page(heading)]);
        t.run(sh, "", "");
    };
    let run = |t: &Setup, at: &Path, args: &[&str]| {
        let out = t.cmd(&t.slop).current_dir(at).args(args).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(text).unwrap())
    };

    // A newer release, first only staged and then committed on the branch of the other worktree.
    let (t, from) = two();
    let other = t.root.join("other");
    t.git(&["worktree", "add", "-q", "-b", "other", path(&other)]);
    let import = ["fork", "import", "v1.0.10", "--from", path(&from)];
    let (done, text) = run(&t, &other, &import);
    assert!(done, "{text}");
    let tip = t.git(&["rev-parse", "orca-releases"]);
    t.check(&import, "take that branch in first");
    clean(&t, &t.cwd, "### Back to the older release");
    assert_eq!(t.git(&["rev-parse", "orca-releases"]), tip);
    t.git(&["-C", path(&other), "commit", "-qm", "Newer"]);
    t.git(&["worktree", "remove", "--force", path(&other)]);
    clean(&t, &t.cwd, "### Back to the older release");
    assert_eq!(t.git(&["rev-parse", "orca-releases"]), tip);

    // A first release.
    let t = ours();
    let from = release(&t);
    let other = t.root.join("other");
    t.git(&["worktree", "add", "-q", "-b", "other", path(&other)]);
    let import = ["fork", "import", "v1.0.0", "--from", path(&from)];
    let (done, text) = run(&t, &other, &import);
    assert!(done, "{text}");
    let tip = t.git(&["rev-parse", "orca-releases"]);
    t.check(&import, "take that branch in first");
    clean(&t, &t.cwd, "### Back to no release");
    assert_eq!(t.git(&["rev-parse", "orca-releases"]), tip);
}

#[test]
fn a_locked_index_keeps_the_trace_of_a_stopped_import() {
    let (t, from) = two();
    let import = ["fork", "import", "v1.0.10", "--from", path(&from)];
    fs::create_dir(t.cwd.join(".orca-left")).unwrap();
    fs::write(t.cwd.join(".git/index.lock"), "").unwrap();
    let mut sh = t.cmd("/bin/sh");
    sh.args(["-c", &page("### Back to the older release")]);
    assert!(!sh.output().unwrap().status.success());
    assert!(t.cwd.join(".orca-left").exists());
    fs::remove_file(t.cwd.join(".git/index.lock")).unwrap();
    t.check(&import, "a stopped one left .orca-left");

    // Stopped before the folder stands there, only the lock can be staged.
    let t = ours();
    let from = release(&t);
    fs::write(t.cwd.join("orca.lock"), "").unwrap();
    t.git(&["add", "orca.lock"]);
    let import = ["fork", "import", "v1.0.0", "--from", path(&from)];
    t.check(&import, "docs/orca-import.md says how to go back");
}

#[test]
fn a_branch_that_moves_at_the_last_call_gets_one_sentence() {
    let (t, from) = two();
    let tool = t.root.join("tools/git");
    let other = t.git(&["commit-tree", "-m", "Other", "HEAD:orca"]);
    let git = format!(
        "#!/bin/sh\ncase \"$*\" in *update-ref*orca-releases*) /usr/bin/git update-ref refs/heads/orca-releases {other};; esac\nexec /usr/bin/git \"$@\"\n"
    );
    write_program(&tool, git, 0o700);
    t.check(
        &["fork", "import", "v1.0.10", "--from", path(&from)],
        "the branch orca-releases moved during the import, try again",
    );
    fs::remove_file(&tool).unwrap();
    assert_eq!(t.git(&["rev-parse", "orca-releases"]), other);
    assert_eq!(t.git(&["diff", "--cached", "--name-only"]), "");
}
