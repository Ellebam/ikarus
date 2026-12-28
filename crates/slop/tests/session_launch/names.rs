use super::*;

const START: [&str; 6] = [
    "--tool",
    "codex",
    "--model",
    "fixture-model",
    "--confirm-timeout",
    "3",
];

fn named() -> String {
    PLOT.replace("[plot]\n", "[plot]\ndisplay-name = \"The Garden\"\n")
}

/// The declaration of the planet in the private overlay, as the installed program reads it.
fn declare(t: &World, text: &str) {
    let plots = t.home.join(".config/slop/overlay/plots");
    put(plots.join("slopmeister/plot.toml"), text);
}

fn start(t: &mut World, name: &str, more: &[&str]) -> Value {
    t.ws = t.repo.join(".worktrees").join(name);
    t.env.insert("TEST_WS", path(&t.ws).into());
    let target = ["launch", path(&t.repo), "slopmeister", name];
    t.reply(&t.home, &[&target[..], &START, more].concat())
}

#[test]
fn a_new_worker_starts_with_the_display_name_and_a_saved_one_keeps_its_name() {
    let mut t = World::new("slopmeister-old");
    let old = start(&mut t, "slopmeister-old", &[]);
    assert_eq!(old["ok"], true, "{old}");
    fs::remove_file(t.state.join("live")).unwrap();

    declare(&t, &named());
    let refused = start(&mut t, "slopmeister-next", &[]);
    assert_eq!(
        refused["error"], "session name must begin with the planet and a dash, here the-garden-",
        "{refused}"
    );
    assert!(!t.ws.exists());
    let new = start(&mut t, "the-garden-next", &[]);
    assert_eq!(new["ok"], true, "{new}");
    let saved = read(t.config(&t.ws).join("state.json"));
    assert_eq!(
        (&saved["plot"], &saved["task"]),
        (&json!("slopmeister"), &json!("the-garden-next"))
    );
    fs::remove_file(t.state.join("live")).unwrap();

    for name in ["slopmeister-old", "the-garden-next"] {
        let again = start(&mut t, name, &["--redispatch"]);
        assert_eq!(again["ok"], true, "{name} {again}");
        fs::remove_file(t.state.join("live")).unwrap();
        let ws = path(&t.ws).to_owned();
        t.ok(&t.home, &["workspace", "remove", &ws, "--force"]);
        assert!(!t.ws.exists());
    }
}

#[test]
fn the_shipped_planet_starts_workers_as_ikarus_and_restarts_older_ones() {
    let mut t = World::new("slopmeister-old");
    let old = start(&mut t, "slopmeister-old", &[]);
    assert_eq!(old["ok"], true, "{old}");
    fs::remove_file(t.state.join("live")).unwrap();

    declare(
        &t,
        include_str!("../../../../assets/plots/slopmeister/plot.toml"),
    );
    let refused = start(&mut t, "slopmeister-next", &[]);
    assert_eq!(
        refused["error"], "session name must begin with the planet and a dash, here ikarus-",
        "{refused}"
    );
    for (name, more) in [
        ("ikarus-next", &[][..]),
        ("slopmeister-old", &["--redispatch"]),
    ] {
        let reply = start(&mut t, name, more);
        assert_eq!(reply["ok"], true, "{name} {reply}");
        fs::remove_file(t.state.join("live")).unwrap();
    }
}

#[test]
fn another_computer_checks_a_worker_name_with_its_own_planet_files() {
    let mut t = World::new("the-garden-far");
    let word = "must begin with the planet";
    for (more, here) in [(&[][..], true), (&["--host", "far"], false)] {
        let refused = start(&mut t, "the-garden-far", more);
        let error = refused["error"].as_str().unwrap();
        assert_eq!(error.contains(word), here, "{refused}");
    }
}

#[test]
fn a_slot_of_either_spelling_is_released() {
    let mut t = World::new("slopmeister-one");
    let (old, down_old) = clients::slotted_in(&mut t, "slopmeister-one", 1, PLOT);
    let (new, down_new) = clients::slotted_in(&mut t, "the-garden-two", 2, &named());
    for (data, down) in [(old, down_old), (new, down_new)] {
        assert!(data.exists());
        let down: Vec<_> = down.iter().map(String::as_str).collect();
        // Another planet cannot release it, because the saved state names the planet.
        let mut other = down.clone();
        other[3] = "example-app";
        assert_eq!(t.reply(&t.home, &other)["ok"], false);
        assert!(data.exists());
        t.ok(&t.home, &down);
        assert!(!data.exists());
    }
}

#[test]
fn a_key_with_double_hyphens_works_as_before() {
    let mut t = World::new("green--house-one");
    let plots = t.home.join(".config/slop/overlay/plots");
    private_dir(&plots);
    let answers = "manual\nyes\nallow\nyes\n";
    let words = ["plots", "declare", "green--house"];
    let out = run_with_input(t.cmd(plots.parent().unwrap(), SLOP).args(words), answers);
    assert!(out.status.success(), "{out:?}");
    let text = fs::read_to_string(plots.join("green--house/plot.toml")).unwrap();
    assert!(!text.contains("display-name"), "{text}");
    put(
        plots.join("green--house/target.md"),
        "The project of this session.\n",
    );
    t.env.insert("TEST_WS", path(&t.ws).into());
    let target = ["launch", path(&t.repo), "green--house", "green--house-one"];
    let new = t.reply(&t.home, &[&target[..], &START].concat());
    assert_eq!(new["ok"], true, "{new}");
}

/// A launch reads the shipped planets beside the private ones, so a declaration must not break them.
#[test]
fn a_new_name_cannot_be_the_key_of_a_shipped_planet() {
    let t = World::new("slopmeister-one");
    let plots = t.home.join(".config/slop/overlay/plots");
    private_dir(&plots);
    let declare = |words: &[&str]| {
        let mut cmd = t.cmd(plots.parent().unwrap(), SLOP);
        cmd.args(["plots", "declare"]).args(words);
        run_with_input(&mut cmd, "manual\nno\nyes\n")
    };
    // A new planet without its text is there, as the guide has it between two declarations.
    assert!(declare(&["first"]).status.success());
    // A private text for a shipped planet leaves its name in place.
    put(plots.join("example-notes/target.md"), "Other text.\n");
    // `vault` is a base without a declaration.
    for (name, why) in [
        ("Inject", "is the key of the planet"),
        ("Vault", "is the key of the planet"),
        ("EXAMPLE NOTES", "have the same display name"),
    ] {
        let out = declare(&["other", name]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && error.contains(why), "{error}");
        assert!(!plots.join("other").exists());
    }
    assert!(declare(&["other", "Other Place"]).status.success());
    for key in ["first", "other"] {
        put(
            plots.join(key).join("target.md"),
            "The project of this session.\n",
        );
    }
    t.ok(&t.home, &["plots", "list"]);
}
