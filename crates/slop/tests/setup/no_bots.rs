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
    assert!(out.contains("so no bot was set up"), "{out}");
    assert!(settings(&t).contains(LINE), "{}", settings(&t));
    let first = snapshot(&t.home);
    let again = t.ok(&["onboard", "--headless"]);
    assert!(!again.contains("Nobody was at the keyboard"), "{again}");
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
    // What only the person can do stands in the list, and then nothing else is left to say here.
    let rules = out.lines().find(|line| line.starts_with("Rules, "));
    assert_eq!(rules, Some("Rules, hooks and skills: no changes"), "{out}");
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
            assert!(!out.contains("no bot was set up"), "{file}: {out}");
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
    assert!(out.contains("so no bot was set up"), "{out}");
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

/// A word that is neither yes nor no asks once more, and no answer at all saves nothing.
#[test]
fn only_a_clear_answer_is_saved() {
    let open = "nothing was saved. The next run asks again";
    for (answers, asked, saved) in [
        ("yep|n", 2, true),
        ("yep|ja", 2, false),
        ("\u{4}", 1, false),
        ("maybe|\u{4}", 2, false),
    ] {
        let t = onboard::empty();
        let out = talk(&t, &[""], answers);
        assert_eq!(out.matches(BOTS).count(), asked, "{answers:?}: {out}");
        assert_eq!(out.contains(open), !saved, "{answers:?}: {out}");
        assert_eq!(settings(&t).contains(LINE), saved, "{answers:?}: {out}");
        // The next run asks exactly when nothing was saved.
        let again = talk(&t, &[], "n");
        assert_eq!(again.contains(BOTS), !saved, "{answers:?}: {again}");
        assert!(settings(&t).contains(LINE), "{answers:?}");
    }
    let t = onboard::empty();
    let out = talk(&t, &[""], "sure|y");
    assert_eq!(out.matches("Which bot should").count(), 1, "{out}");
}

/// Somebody copies the command of the hint into a shell, so only a plain name stands in it.
#[test]
fn a_planet_name_that_is_not_plain_stays_out_of_the_command() {
    let t = onboard::empty();
    let make = "overlay && ikarus plots declare NAME";
    for name in ["x\u{1b}[31m';touch PWN #", "My Project", "$(id)"] {
        let step = ["onboard", "--headless", "--step", "bots"];
        let mut cmd = t.cmd(&t.slop);
        let out = cmd.args(step).args(["--bot", "Dispatcher", name]).output();
        let said = String::from_utf8(out.unwrap().stderr).unwrap();
        assert!(said.trim_end().ends_with(make), "{said}");
        assert!(said.contains("`plots/NAME/target.md`"), "{said}");
        assert!(!said.contains('\u{1b}'), "{said}");
    }
}

/// A planet that is not there is named with the way to one, and a step that fails gives the computer no name.
#[test]
fn a_bot_step_that_fails_changes_nothing() {
    let t = onboard::empty();
    let step = [
        "onboard",
        "--headless",
        "--step",
        "bots",
        "--bot",
        "Dispatcher",
    ];
    let host = t.home.join(".config/ikarus/host");
    let run = |planet, error| t.check(&[&step[..], &[planet]].concat(), error);
    run("my-project", "There is no planet my-project.");
    assert!(!host.exists());
    // The command of the hint works as it stands, whatever folder the person is in.
    let out = t.cmd(&t.slop).args(step).arg("my-project").output();
    let said = String::from_utf8(out.unwrap().stderr).unwrap();
    let line = said.lines().find(|line| line.contains("plots declare"));
    let mut shell = t.cmd("/bin/sh");
    shell.args(["-c", line.unwrap()]);
    let tool = t.root.join("tools/ikarus");
    std::os::unix::fs::symlink(&t.slop, tool).unwrap();
    t.run(shell, "manual\nno\nyes\n", "");
    let plot = t.home.join(".config/ikarus/overlay/plots/my-project");
    assert!(plot.join("plot.toml").exists(), "{said}");
    assert!(said.contains("`plots/my-project/target.md`"), "{said}");
    put(plot.join("target.md"), "The project of this session.\n");
    let job = t
        .home
        .join(".config/ikarus/overlay/bots/Dispatcher/SOUL.md");
    put(&job, "my own text");
    for dir in job.ancestors().skip(1).take(4) {
        mode(dir, 0o700);
    }
    run("slopmeister", "bot job already exists");
    assert!(!host.exists());
    fs::remove_file(job).unwrap();
    t.ok(&["onboard", "--headless"]);
    assert!(settings(&t).contains(LINE), "{}", settings(&t));
}

/// A switch with a wrong value names its file and line.
#[test]
fn a_switch_that_is_no_switch_is_named() {
    let t = onboard::empty();
    let file = t.home.join(".config/ikarus/config.toml");
    for value in ["\"false\"", "0", "no"] {
        put(&file, format!("# mine\n[features]\nbots = {value}\n"));
        let step = ["onboard", "--headless", "--step", "bots"];
        t.check(&step, "config.toml line 3: ");
    }
}
