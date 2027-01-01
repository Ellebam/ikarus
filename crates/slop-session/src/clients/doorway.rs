//! Runs this test program again as a command in a terminal of an invented app.

use super::{orca, orca_raw};
use slop_core::api::app::{self, App};
use slop_testkit::api::{TestHome, write_program};
use std::{env, fs, path::Path, process::Command, time::Duration};

/// Hands over like the launcher of Orca, then writes its name and words down and answers like an old app, which knows
/// neither `--all` nor Claude accounts.
const STAND_IN: &str = r#"#!/bin/sh
if [ -n "${ORCA_CLI_COMMAND-}" ] && [ "$ORCA_CLI_COMMAND" != "$0" ]; then exec "$ORCA_CLI_COMMAND" "$@"; fi
printf '%s %s\n' "${0##*/}" "$*" >>"$HOME/calls"
case "$*" in
    --version) [ -n "${ORCA_PAIRING_CODE-}${ORCA_ENVIRONMENT-}" ] || echo 1.4.290 ;;
    *" --all "*) echo '{"ok":false,"error":{"code":"invalid_argument","message":"Unknown flag --all for command: bot chats"}}'; exit 1 ;;
    "account list "*) echo '{"ok":false,"error":{"code":"invalid_argument","message":"Unknown command: account list"}}'; exit 1 ;;
    *) echo '{"ok":true,"result":{}}' ;;
esac
"#;

fn guest(test: &str, home: &Path, bin: Option<&str>, other: Option<&str>) -> Vec<String> {
    for name in ["orca", "second", "dev"] {
        let dir = home.join(name).join("bin");
        fs::create_dir_all(&dir).unwrap();
        let program = dir.join(name);
        write_program(&program, STAND_IN, 0o700);
        // macOS checks a new program at its first start, which can outlast the limit of a call.
        let mut first = Command::new(&program);
        first.env_clear().env("HOME", home).output().unwrap();
    }
    let _ = fs::remove_file(home.join("calls"));
    let mut cmd = Command::new(env::current_exe().unwrap());
    cmd.env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env("DOORWAY_GUEST", home)
        .env("ORCA_PAIRING_CODE", "invented")
        .env("ORCA_ENVIRONMENT", "other")
        .args([
            &format!("clients::doorway::{test}"),
            "--exact",
            "--nocapture",
        ]);
    if let Some(bin) = bin {
        cmd.env("ORCA_CLI_BIN_DIR", home.join(bin));
    }
    if let Some(other) = other {
        cmd.env("ORCA_CLI_COMMAND", home.join(other));
    }
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let calls = fs::read_to_string(home.join("calls")).unwrap();
    calls.lines().map(String::from).collect()
}

/// In the guest this sets the two invented apps, in the test itself it does nothing.
fn two_apps() -> bool {
    let Some(home) = env::var_os("DOORWAY_GUEST") else {
        return false;
    };
    let app = |name: &str, dir: &str| {
        let program = Path::new(&home).join(dir).join("bin").join(dir);
        App::new(
            name,
            program.to_str().unwrap(),
            dir,
            &format!(".{dir}/bots"),
        )
    };
    app::know(vec![app("Orca", "orca"), app("Second", "second")]);
    true
}

#[test]
fn a_call_goes_to_the_app_of_its_terminal_and_else_to_orca() {
    if two_apps() {
        orca(&["repo", "list"]).unwrap();
        crate::mail::orca(&["status"], "", Duration::from_secs(5)).unwrap();
        return;
    }
    let temp = TestHome::new().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let data = if cfg!(target_os = "macos") {
        "Library/Application Support/second/cli/bin"
    } else {
        ".config/second/cli/bin"
    };
    let (orca, second) = (Some("orca/bin/orca"), Some("second/bin/second"));
    for (bin, other, app) in [
        (Some("second/bin"), None, "second"),
        (Some(data), second, "second"),
        (Some("second/bin"), orca, "second"),
        (Some("orca/bin"), None, "orca"),
        (Some("orca/bin"), second, "orca"),
        (Some("unknown/bin"), None, "orca"),
        // A program of no known app is the choice of its user, as before.
        (Some("orca/bin"), Some("dev/bin/dev"), "dev"),
        (None, second, "orca"),
        (None, None, "orca"),
    ] {
        let calls = guest(
            "a_call_goes_to_the_app_of_its_terminal_and_else_to_orca",
            &home,
            bin,
            other,
        );
        assert_eq!(
            calls,
            [format!("{app} repo list --json"), format!("{app} status")],
            "{bin:?} {other:?}"
        );
    }
}

#[test]
fn an_old_app_names_what_it_lacks_and_its_version_is_asked_once() {
    if two_apps() {
        // A caller that goes on without the answer costs no question for the version.
        let error = orca_raw(&["account", "list"], Duration::from_secs(5)).unwrap_err();
        assert_eq!(error.code(), "invalid_argument");
        let chats = ["bot", "chats", "--all"];
        let sentence = "Second 1.4.290 does not know `bot chats --all`, which Ikarus needs, so update Second and repeat the command";
        assert_eq!(orca(&chats).unwrap_err(), sentence);
        assert_eq!(orca(&chats).unwrap_err(), sentence);
        assert!(error.message().contains("`account list`"), "{error:?}");
        assert_eq!(app::old_or(sentence.into(), "other"), sentence);
        assert_eq!(app::old_or("Orca timed out".into(), "other"), "other");
        return;
    }
    let temp = TestHome::new().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let calls = guest(
        "an_old_app_names_what_it_lacks_and_its_version_is_asked_once",
        &home,
        Some("second/bin"),
        None,
    );
    assert_eq!(
        calls,
        [
            "second account list --json",
            "second bot chats --all --json",
            "second --version",
            "second bot chats --all --json",
        ]
    );
}
