use std::process::Command;

#[test]
fn shots_escape_titles_and_reject_non_images_without_partial_output() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let args = [
        "shots",
        "--title",
        "A < B & 'C'",
        "assets/decision-board.png",
    ];
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_slop"));
    cmd.current_dir(root).arg("bloom").args(args);
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = String::from_utf8(out.stdout).unwrap();
    assert!(html.contains("<title>A &lt; B &amp; &#x27;C&#x27;</title>"));
    assert!(html.contains("data:image/png;base64,iVBORw0KGgo"));
    assert!(html.contains("decision-board.png"));
    let out = cmd.arg("Cargo.toml").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("complete PNG or JPEG"));
}

#[path = "tools/ci.rs"]
mod ci;

#[path = "tools/mac.rs"]
mod mac;

#[path = "tools/pages.rs"]
mod pages;

#[path = "tools/release.rs"]
mod release;

#[path = "tools/watch.rs"]
mod watch;

#[test]
fn browser_options_reach_the_page_guard() {
    for (tail, reason) in [
        (vec!["snapshot", "--json"], "BROWSER_OPTION_REFUSED"),
        (vec!["screenshot", "--full-page"], "BROWSER_STATE_REFUSED"),
        (vec!["mousewheel", "0", "-100"], "BROWSER_STATE_REFUSED"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_slop"))
            .args(["login", "run", "invalid-state"])
            .args(tail)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(1),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let reply: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(reply["reason"], reason);
    }
}

#[test]
fn old_word_does_the_same_work_and_names_the_new_one() {
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_slop"))
            .args(args)
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (out.status.code(), text(out.stdout), text(out.stderr))
    };
    let note = "`ikarus browser` is now `ikarus login`\n";
    for rest in [
        &["start", "--mode", "none", "https://example.test/"][..],
        &["run", "gone", "goto", "browser"],
        &["check", "gone", "--step", "{}"],
        &["fill", "gone", "--step", "{}"],
        &["code", "gone"],
        &["close", "gone"],
        &["close", "--help"],
        &["gone"],
    ] {
        for before in [&[][..], &["--json"]] {
            let [old, new] =
                ["browser", "login"].map(|word| run(&[before, &[word], rest].concat()));
            assert_eq!((old.0, &old.1), (new.0, &new.1), "{rest:?}");
            assert_eq!(old.2, format!("{note}{}", new.2), "{rest:?}");
            assert!(!new.2.contains(note));
        }
    }
    assert_eq!(run(&["help", "browser", "fill"]).2, note);
    // Nobody reads the line, and the work goes on.
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = Command::new(env!("CARGO_BIN_EXE_slop"))
        .args(["browser", "close", "--help"])
        .stderr(writer)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(!out.stdout.is_empty());
    // Only the group is an old word, and the lasting ones say nothing.
    for args in [
        &["login", "run", "browser", "snapshot"][..],
        &["bloom", "--help"],
    ] {
        assert!(!run(args).2.contains(" is now "), "{args:?}");
    }
}

#[test]
fn login_on_loopback() {
    for test in ["login.mjs", "code.mjs"] {
        let status = Command::new("node")
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .arg(format!("crates/slop-tools/tests/{test}"))
            .arg(env!("CARGO_BIN_EXE_slop"))
            .status()
            .unwrap();
        assert!(status.success(), "{test}");
    }
}

#[test]
fn orca_uses_isolated_profile_and_keeps_refusals() {
    use std::{fs, os::unix::fs::PermissionsExt, path::Path};
    let binary = env!("CARGO_BIN_EXE_slop");
    let sandbox = slop_testkit::api::Sandbox::new(Path::new(binary)).unwrap();
    let root = sandbox.home();
    fs::create_dir_all(root.join(".config/slop")).unwrap();
    let config = root.join(".config/slop/config.toml");
    fs::write(&config, "[browser]\nmode = 'orca'\n").unwrap();
    fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).unwrap();
    let orca = root.join("bin/orca");
    slop_testkit::api::write_program(
        &orca,
        r#"#!/bin/sh
set -eu
profile=00000000-0000-0000-0000-000000000001
page=00000000-0000-0000-0000-000000000002
case "$*" in
 'tab profile list '*) result='{"profiles":[{"id":"'$profile'","scope":"isolated"}]}' ;;
 'tab create --url about:blank '*) result='{"browserPageId":"'$page'"}' ;;
 *" --page $page")
    case "$*" in
      'tab profile show '*)
        if test -f "$HOME/changed"; then profile=other; fi
        result='{"browserPageId":"'$page'","profileId":"'$profile'"}' ;;
      'goto --url https://example.test/ '*) result='{}' ;;
      'snapshot '*) result='{"snapshot":"ready"}' ;;
      'tab close '*) result='{"closed":true}' ;;
      *) exit 3 ;;
    esac ;;
 *) exit 4 ;;
esac
printf '{"ok":true,"result":%s}\n' "$result"
"#,
        0o700,
    );
    let browser = |args: &[&str], ok: bool| {
        let out = sandbox
            .command(binary)
            .arg("login")
            .args(args)
            .output()
            .unwrap();
        let reply: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(out.status.success(), ok, "{reply}");
        reply
    };
    let url = "https://example.test/";
    let profile = "00000000-0000-0000-0000-000000000001";
    let session = browser(&["start", "--profile", profile, url], true);
    let path = session["state"].as_str().unwrap();
    assert_eq!(
        browser(&["run", path, "snapshot"], true)["snapshot"],
        "ready"
    );
    for action in ["check", "fill"] {
        assert_eq!(
            browser(&[action, path, "--step", "{}"], false)["reason"],
            "BROWSER_PLAYWRIGHT_REQUIRED"
        );
    }
    assert_eq!(
        browser(&["run", path, "storage-state"], false)["reason"],
        "BROWSER_COMMAND_REFUSED"
    );
    let changed = root.join("changed");
    fs::write(&changed, "").unwrap();
    assert_eq!(
        browser(&["run", path, "snapshot"], false)["reason"],
        "BROWSER_STATE_REFUSED"
    );
    fs::remove_file(changed).unwrap();
    browser(&["close", path], true);
    assert!(!Path::new(path).exists());
    assert_eq!(
        browser(
            &["start", "--mode", "playwright", "--profile", profile, url],
            false
        )["reason"],
        "BROWSER_PROFILE_REFUSED"
    );
}

fn confirmed(home: &std::path::Path, task: &str) -> std::path::PathBuf {
    use std::{fs, os::unix::fs::PermissionsExt};
    let repo = home.join(task);
    fs::create_dir_all(&repo).unwrap();
    let dir = home.join(".local/state/slop/launch");
    fs::create_dir_all(&dir).unwrap();
    let digest = slop_core::api::hex::sha256(repo.as_os_str().as_encoded_bytes());
    let record = dir.join(format!("{digest}.json"));
    let data = serde_json::json!({"state":"confirmed","task":task,"version":1,"workspace":repo,"tool":"opencode","session_id":"fixture"});
    fs::write(&record, data.to_string()).unwrap();
    fs::set_permissions(record, fs::Permissions::from_mode(0o600)).unwrap();
    repo
}
