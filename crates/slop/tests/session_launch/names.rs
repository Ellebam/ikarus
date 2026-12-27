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
