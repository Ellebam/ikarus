use super::*;

const BOTH: [&str; 2] = ["refs/heads/feature", "refs/heads/orca-releases"];

/// A tested branch that brings an invented release in, as `ikarus fork import` leaves it.
/// The change comes before the commit, so the tests cover it and only the delivery can refuse it.
fn imported(change: impl Fn(&World)) -> World {
    let mut w = World::new("");
    fs::create_dir(w.home.join("Ellebam")).unwrap();
    let remote = w.home.join("Ellebam/ikarus.git");
    fs::rename(&w.remote, &remote).unwrap();
    w.remote = remote;
    renamed(&w, w.remote.to_str().unwrap());
    fs::create_dir_all(w.repo.join("orca/bin")).unwrap();
    fs::write(w.repo.join("orca/README.md"), "Invented\n").unwrap();
    script(&w.repo.join("orca/bin/start"), "true");
    std::os::unix::fs::symlink("../README.md", w.repo.join("orca/bin/readme")).unwrap();
    w.git(&["add", "orca"]);
    let tree = w.git(&["write-tree", "--prefix=orca/"]);
    lock(&w, &tree, &commit(&w, &tree, &[]));
    change(&w);
    w.git(&["add", "-A"]);
    w.git(&["commit", "-qm", "Bring the release in"]);
    w.slop(&["candidate", "freeze"]);
    w.slop(&["spine", "gate"]);
    w
}

fn renamed(w: &World, remote: &str) {
    w.git(&["remote", "set-url", "origin", remote]);
    let path = w.dir.join("state.json");
    let mut launch: Value = state::load(&path).unwrap();
    launch["ship_target"]["remote"] = json!(remote);
    state::save(&path, &launch).unwrap();
}

fn commit(w: &World, tree: &str, parents: &[&str]) -> String {
    let parents = parents.iter().flat_map(|id| ["-p", id]);
    let start = ["commit-tree", "-m", "Orca v1.0.0"];
    w.git(
        &start
            .into_iter()
            .chain(parents)
            .chain([tree])
            .collect::<Vec<_>>(),
    )
}

fn lock(w: &World, tree: &str, import: &str) {
    let text = format!("release = \"v1.0.0\"\ntree = \"{tree}\"\nimport = \"{import}\"\n");
    fs::write(w.repo.join("orca.lock"), text).unwrap();
}

fn saved(w: &World, key: &str) -> String {
    let text = fs::read_to_string(w.repo.join("orca.lock")).unwrap();
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{key} = ")));
    line.unwrap().trim_matches('"').into()
}

/// What the server has under this name, or nothing.
fn there(w: &World, name: &str) -> String {
    let line = w.git(&["ls-remote", "origin", name]);
    line.split('\t').next().unwrap().into()
}

/// Gives the server a commit on the branch of the releases.
fn seed(w: &World, id: &str) {
    w.git(&["push", "-q", "origin", &format!("{id}:{}", BOTH[1])]);
}

#[test]
fn a_release_goes_out_together_with_its_branch() {
    let w = imported(|_| ());
    w.git(&[
        "tag",
        "-a",
        "-m",
        "Invented",
        "v1.0.0",
        &saved(&w, "import"),
    ]);
    w.git(&["config", "push.followTags", "true"]);
    let import = saved(&w, "import");
    assert_eq!(w.slop(&["deliver", "--check"])["orca_releases"], import);
    assert_eq!(BOTH.map(|name| there(&w, name)), ["", ""]);
    let report = w.slop(DELIVER);
    assert_eq!(report["pushed"], true);
    assert_eq!(report["orca_releases"], import);
    assert_eq!(there(&w, BOTH[0]), w.git(&["rev-parse", "HEAD"]));
    assert_eq!(there(&w, BOTH[1]), import);
    assert_eq!(w.git(&["ls-remote", "--tags", "origin"]), "");
    let again = w.slop(DELIVER);
    assert_eq!(again["pushed"], false);
    assert!(again["orca_releases"].is_null(), "{again}");
}

#[test]
fn a_server_that_refuses_one_branch_gets_none() {
    for refused in BOTH {
        let w = imported(|_| ());
        let hook = format!("test \"$1\" != {refused}");
        script(&w.remote.join("hooks/update"), &hook);
        w.fails(DELIVER, "the push did not arrive");
        assert_eq!(BOTH.map(|name| there(&w, name)), ["", ""], "{refused}");
    }
}

#[test]
fn only_the_release_that_the_branch_shows_goes_out() {
    let other = |w: &World| {
        let blob = w.git(&["hash-object", "-w", "change"]);
        fs::write(w.home.join("row"), format!("100644 blob {blob}\tnew\n")).unwrap();
        let tree = format!("git mktree < {}", w.home.join("row").display());
        ok(w.cmd("sh").args(["-c", &tree]).output().unwrap())
    };
    type Change<'a> = &'a dyn Fn(&World);
    let changes: [(&str, Change); 10] = [
        ("another file in the folder", &|w| {
            fs::write(w.repo.join("orca/README.md"), "Changed\n").unwrap()
        }),
        ("another right in the folder", &|w| {
            let start = w.repo.join("orca/bin/start");
            fs::set_permissions(start, fs::Permissions::from_mode(0o600)).unwrap()
        }),
        ("another target of a link in the folder", &|w| {
            let link = w.repo.join("orca/bin/readme");
            fs::remove_file(&link).unwrap();
            std::os::unix::fs::symlink("start", link).unwrap()
        }),
        ("another tree in the commit of the release", &|w| {
            lock(w, &saved(w, "tree"), &commit(w, &other(w), &[]))
        }),
        ("another tree in the lock", &|w| {
            lock(w, &other(w), &saved(w, "import"))
        }),
        ("a text that nobody looked at", &|w| {
            let tree = saved(w, "tree");
            let text = "Orca v1.0.0\n\nmore";
            lock(w, &tree, &w.git(&["commit-tree", "-m", text, &tree]))
        }),
        ("a hidden line in the commit", &|w| {
            let plain = w.git(&["cat-file", "commit", &saved(w, "import")]);
            let file = w.home.join("commit");
            fs::write(&file, plain.replacen("\n\n", "\nnote hidden\n\n", 1) + "\n").unwrap();
            let file = file.to_str().unwrap();
            let id = w.git(&["hash-object", "-t", "commit", "--literally", "-w", file]);
            lock(w, &saved(w, "tree"), &id)
        }),
        ("a tag in the lock", &|w| {
            w.git(&["tag", "-a", "-m", "Invented", "v1", &saved(w, "import")]);
            lock(w, &saved(w, "tree"), &w.git(&["rev-parse", "v1"]))
        }),
        ("the name of a branch in the lock", &|w| {
            w.git(&["branch", "orca-releases", &saved(w, "import")]);
            lock(w, &saved(w, "tree"), "orca-releases")
        }),
        ("no such commit", &|w| {
            lock(w, &saved(w, "tree"), &"1".repeat(40))
        }),
    ];
    for (name, change) in changes {
        let w = imported(change);
        w.fails(DELIVER, "are not the same release");
        assert_eq!(BOTH.map(|name| there(&w, name)), ["", ""], "{name}");
    }
}

#[test]
fn the_server_keeps_its_releases() {
    // The server has nothing, and the commit brings an older one along.
    let w = imported(|w| {
        let tree = saved(w, "tree");
        lock(w, &tree, &commit(w, &tree, &[&saved(w, "import")]))
    });
    w.fails(DELIVER, "exactly one new commit");
    assert_eq!(BOTH.map(|name| there(&w, name)), ["", ""]);

    // The server has a commit that ours does not build on.
    let w = imported(|_| ());
    let main = w.git(&["rev-parse", "main"]);
    seed(&w, &main);
    w.fails(DELIVER, "exactly one new commit");
    assert_eq!(BOTH.map(|name| there(&w, name)), [String::new(), main]);

    // The next release goes on top, but not two at once.
    for (steps, answer) in [(1, Ok(())), (2, Err("exactly one new commit"))] {
        let w = imported(|w| {
            let tree = saved(w, "tree");
            let old = saved(w, "import");
            seed(w, &old);
            let new = (0..steps).fold(old, |id, _| commit(w, &tree, &[&id]));
            lock(w, &tree, &new);
        });
        let old = there(&w, BOTH[1]);
        match answer {
            Ok(()) => {
                w.slop(DELIVER);
                assert_eq!(there(&w, BOTH[1]), saved(&w, "import"));
            }
            Err(why) => {
                w.fails(DELIVER, why);
                assert_eq!(BOTH.map(|name| there(&w, name)), [String::new(), old]);
            }
        }
    }
}

#[test]
fn every_other_delivery_sends_one_branch() {
    // A branch that comes after the import has the same lock as main.
    let w = imported(|_| ());
    w.git(&["push", "-q", "origin", "feature:main"]);
    fs::write(w.repo.join("change"), "two").unwrap();
    w.git(&["commit", "-qam", "Change more"]);
    w.slop(&["candidate", "freeze"]);
    w.slop(&["spine", "gate"]);
    let report = w.slop(DELIVER);
    assert_eq!(report["pushed"], true);
    assert!(report["orca_releases"].is_null(), "{report}");
    assert_eq!(there(&w, BOTH[1]), "");

    // Another repository can have a file with this name.
    let w = imported(|_| ());
    let remote = w.home.join("Ellebam/other.git");
    fs::rename(&w.remote, &remote).unwrap();
    renamed(&w, remote.to_str().unwrap());
    w.slop(&["candidate", "freeze"]);
    w.slop(&["spine", "gate"]);
    w.slop(DELIVER);
    assert_eq!(there(&w, BOTH[1]), "");
}

#[test]
fn no_task_goes_out_under_the_name_of_the_releases() {
    let w = imported(|_| ());
    let path = w.dir.join("state.json");
    let mut launch: Value = state::load(&path).unwrap();
    launch["ship_target"]["push"] = json!("orca-releases");
    state::save(&path, &launch).unwrap();
    w.fails(DELIVER, "orca-releases is no branch for a task");
    assert_eq!(there(&w, BOTH[1]), "");
}

#[test]
fn no_tag_goes_out_with_a_release() {
    let w = imported(|_| ());
    w.git(&["tag", "v1.0.0-test"]);
    w.fails(
        &["deliver", "--push-only", "--tag", "v1.0.0-test"],
        "no tag together with a release",
    );
    assert_eq!(
        w.git(&["ls-remote", "--heads", "--tags", "origin", "feature", "v*"]),
        ""
    );
}

#[test]
fn a_push_out_of_time_says_what_the_server_has() {
    for (push, answer) in [
        (
            "exit 124",
            Err("git ls-remote origin refs/heads/feature refs/heads/orca-releases"),
        ),
        ("/usr/bin/git \"$@\"; exit 124", Ok(())),
    ] {
        let w = imported(|_| ());
        let text = format!("if test \"$1\" = push; then\n{push}\nfi\nexec /usr/bin/git \"$@\"");
        script(&w.home.join("bin/git"), &text);
        match answer {
            Ok(()) => assert_eq!(w.slop(DELIVER)["pushed"], true),
            Err(why) => w.fails(DELIVER, why),
        }
    }
}
