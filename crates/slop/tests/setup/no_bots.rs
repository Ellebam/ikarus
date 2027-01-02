//! Bots are offered once. Who wants none gets no text that sends somebody to one.
use super::{
    notes::{BOTS, talk},
    *,
};

const LINE: &str = "bots = false";

fn settings(t: &Setup) -> String {
    fs::read_to_string(t.home.join(".config/ikarus/config.toml")).unwrap_or_default()
}

fn row(out: &str) -> &str {
    out.lines()
        .find(|line| line.starts_with("Bots: "))
        .unwrap_or_else(|| panic!("no line about the bots: {out}"))
        .trim_end()
}

#[test]
fn without_a_person_there_is_no_bot_and_the_run_says_so() {
    let t = onboard::empty();
    let out = t.ok(&["onboard", "--headless"]);
    assert!(row(&out).starts_with("Bots: none"), "{out}");
    assert!(
        out.contains("No bot was chosen without a question"),
        "{out}"
    );
    assert!(settings(&t).contains(LINE), "{}", settings(&t));
    let first = snapshot(&t.home);
    let again = t.ok(&["onboard", "--headless"]);
    assert!(!again.contains("without a question"), "{again}");
    assert!(row(&again).starts_with("Bots: none"), "{again}");
    assert!(first == snapshot(&t.home), "the second run changed a file");
    assert!(t.ok(&["doctor"]).contains("bots: ok, switched off"));
}

#[test]
fn a_person_is_asked_once_and_can_go_without() {
    let t = onboard::empty();
    let out = talk(&t, &[""], "");
    assert_eq!(out.matches(BOTS).count(), 1, "{out}");
    assert!(!out.contains("Which bot should"), "{out}");
    assert!(settings(&t).contains(LINE));
    let first = snapshot(&t.home);
    let again = talk(&t, &[], "");
    assert!(
        !again.contains(BOTS) && !again.contains("Which bot should"),
        "{again}"
    );
    assert!(first == snapshot(&t.home), "the second run changed a file");
}

/// Yes leads to the questions of today. Naming none there is a no.
#[test]
fn yes_without_a_name_is_a_no() {
    let t = onboard::empty();
    let out = talk(&t, &[""], "y");
    assert_eq!(out.matches("Which bot should").count(), 1, "{out}");
    assert!(settings(&t).contains(LINE));
}

/// The command that names a bot works later too.
#[test]
fn a_bot_that_comes_later_switches_them_on() {
    let t = onboard::empty();
    t.ok(&["onboard", "--headless"]);
    let out = t.ok(&[
        "onboard",
        "--headless",
        "--bot",
        "Dispatcher",
        "slopmeister",
    ]);
    assert!(
        row(&out).contains("bot create") || out.contains("bot create"),
        "{out}"
    );
    assert!(settings(&t).contains("bots = true"), "{}", settings(&t));
    let first = snapshot(&t.home);
    for out in [t.ok(&["onboard", "--headless"]), talk(&t, &[], "")] {
        assert!(
            !out.contains(BOTS) && !out.contains("Which bot should"),
            "{out}"
        );
    }
    assert!(first == snapshot(&t.home), "a later run changed a file");
}

/// Each sign of a bot is enough, and nothing about them is asked or written.
#[test]
fn a_computer_with_bots_gets_no_question_and_no_line() {
    let other = r#"{"bots":{"hosts":{"other":{}}},"agent_hosts":{"hosts":{"demo":{}}}}"#;
    for (file, content) in [
        ("", ""),
        (".orca/bots/demo/bot.json", r#"{"id":"demo","name":"Demo"}"#),
        (".config/ikarus/hosts.json", other),
    ] {
        let t = onboard::empty();
        let mut first = vec!["onboard", "--headless"];
        if file.is_empty() {
            first.extend(["--bot", "Dispatcher", "slopmeister"]);
        } else {
            put(t.home.join(".config/ikarus/host"), "demo");
            put(t.home.join(file), content);
        }
        // The first run settles the notes, so the last one asks nothing at all.
        t.ok(&first);
        for out in [t.ok(&["onboard", "--headless"]), talk(&t, &[], "")] {
            assert!(row(&out).starts_with("Bots: "), "{file}: {out}");
            assert!(!out.contains(BOTS), "{file}: {out}");
            assert!(!out.contains("No bot was chosen"), "{file}: {out}");
        }
        assert!(!settings(&t).contains("bots ="), "{file}: {}", settings(&t));
    }
}

/// Settings that a person wrote get no line without their word.
#[test]
fn settings_of_a_person_get_no_line_without_their_word() {
    let t = onboard::empty();
    put(
        t.home.join(".config/ikarus/config.toml"),
        "[features]\ncore = true\n",
    );
    let out = t.ok(&["onboard", "--headless"]);
    assert!(
        out.contains("No bot was chosen without a question"),
        "{out}"
    );
    assert_eq!(settings(&t), "[features]\ncore = true\n");
    talk(&t, &[], "");
    assert!(settings(&t).contains(LINE));
}

/// A bot that is there does not turn the word of a person around. Only asking for one does.
#[test]
fn a_no_by_hand_stays_until_a_bot_is_wanted() {
    let t = onboard::empty();
    let file = t.home.join(".config/ikarus/config.toml");
    put(t.home.join(".config/ikarus/host"), "demo");
    put(&file, "# mine\n[features]\nbots = false\n");
    mode(&file, 0o600);
    put(
        t.home.join(".orca/bots/demo/bot.json"),
        r#"{"id":"demo","name":"Demo"}"#,
    );
    t.ok(&["onboard", "--headless"]);
    assert!(settings(&t).contains(LINE), "{}", settings(&t));
    t.ok(&[
        "onboard",
        "--headless",
        "--bot",
        "Dispatcher",
        "slopmeister",
    ]);
    assert!(settings(&t).contains("bots = true"), "{}", settings(&t));
}
