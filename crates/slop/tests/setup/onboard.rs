use super::*;
use serde_json::Value;

/// An installed release, called from a folder that has nothing to do with Ikarus.
pub(super) fn empty() -> Setup {
    let mut t = Setup::new();
    t.release();
    let digest = Digest::of(&t.slop).unwrap();
    let data = t.home.join(".local/share/slop");
    let release = data.join("releases").join(digest.as_str());
    fs::create_dir_all(&release).unwrap();
    copy(&t.slop, release.join("slop"));
    for dir in [&data, &data.join("releases"), &release] {
        mode(dir, 0o700);
    }
    mode(release.join("slop"), 0o755);
    symlink(
        format!("releases/{}", digest.as_str()),
        data.join("current"),
    )
    .unwrap();
    fs::create_dir(t.home.join(".local/bin")).unwrap();
    symlink("../share/slop/current/slop", t.home.join(".local/bin/slop")).unwrap();
    t.cwd = t.root.join("elsewhere");
    fs::create_dir(&t.cwd).unwrap();
    t
}

fn steps(out: &str) -> usize {
    let (_, rest) = out.split_once("Only you can do this (").unwrap();
    rest.split_once(')').unwrap().0.parse().unwrap()
}

/// The set-up runs before any bot exists, and every hook that it writes can be called.
#[test]
fn every_hook_of_a_set_up_without_bots_can_be_called() {
    let t = empty();
    t.ok(&["onboard", "--headless"]);
    let mut commands = std::collections::BTreeSet::new();
    for file in [
        ".claude/settings.json",
        ".codex/hooks.json",
        ".gemini/config/hooks.json",
    ] {
        let saved: Value = serde_json::from_str(&text(t.home.join(file))).unwrap();
        let before = commands.len();
        let mut open = vec![&saved];
        while let Some(value) = open.pop() {
            if let (Some("command"), Some(command)) =
                (value["type"].as_str(), value["command"].as_str())
            {
                commands.insert(command.to_owned());
            }
            match value {
                Value::Object(map) => open.extend(map.values()),
                Value::Array(list) => open.extend(list),
                _ => (),
            }
        }
        assert!(commands.len() > before, "no hook in {file}");
    }
    for command in commands {
        let mut shell = t.cmd("/bin/sh");
        shell.args(["-c", &command]).stdin(Stdio::null());
        let out = shell.output().unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            !matches!(out.status.code(), Some(126 | 127)),
            "{command}: {error}"
        );
        assert!(
            !error.contains("unrecognized") && !error.contains("unexpected"),
            "{command}: {error}"
        );
    }
}

/// A clean computer gets every file that the guide promises.
#[test]
fn an_empty_home_gets_what_the_guide_promises() {
    let t = empty();
    // A project of somebody else with a folder that Ikarus knows too.
    fs::create_dir_all(t.cwd.join("plots/home")).unwrap();
    let out = t.ok(&["onboard", "--headless"]);
    let guide = text(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/home-install.md"));
    let promised: Vec<_> = guide
        .lines()
        .filter_map(|line| line.strip_prefix("| `~/")?.split_once('`'))
        .map(|(file, _)| file)
        .collect();
    assert!(promised.len() >= 12, "{promised:?}");
    for file in promised {
        assert!(t.home.join(file).is_file(), "{file} is missing");
    }
    assert_eq!(t.ok(&["install", "drift"]).trim(), "no changes");
    assert!(steps(&out) > 0 && out.contains("App: "), "{out}");
    assert!(
        t.ok(&["doctor"])
            .contains("from ~/.config/ikarus/config.toml")
    );
    // This home is not the one of the login, so nothing touches its timers.
    assert!(!t.home.join(".config/systemd").exists());

    let first = snapshot(&t.home);
    assert_eq!(steps(&t.ok(&["onboard", "--headless"])), steps(&out));
    assert!(first == snapshot(&t.home), "the second run changed a file");
}

#[test]
fn a_file_that_cannot_be_handled_is_named_and_the_rest_is_set_up() {
    let t = empty();
    let real = t.home.join("dotfiles/claude");
    fs::create_dir_all(&real).unwrap();
    symlink(&real, t.home.join(".claude")).unwrap();
    let mine = [
        (".codex/AGENTS.md", "my rules"),
        (".gemini/config/hooks.json", "no JSON"),
        (".config/ikarus/config.toml", "[features]\ncore = true\n"),
    ];
    for (file, data) in mine {
        put(t.home.join(file), data);
    }
    // A plain install stays strict.
    t.check(&["install"], "invalid home hook configuration");
    let out = t.ok(&["onboard", "--headless"]);
    for (file, data) in mine {
        assert_eq!(text(t.home.join(file)), data);
        assert!(out.contains(file), "{file}: {out}");
    }
    assert!(
        out.contains("~/.claude is a link") && out.contains("[computer]"),
        "{out}"
    );
    assert_eq!(fs::read_dir(&real).unwrap().count(), 0);
    assert!(t.home.join(".codex/hooks.json").is_file());
    assert!(t.home.join(".gemini/AGENTS.md").is_file());

    // A folder in the place of a link stops only that link.
    fs::remove_file(t.home.join(".local/bin/op")).unwrap();
    fs::create_dir(t.home.join(".local/bin/op")).unwrap();
    fs::remove_file(t.home.join(".gemini/AGENTS.md")).unwrap();
    assert!(t.ok(&["onboard", "--headless"]).contains("~/.local/bin/op"));
    assert!(t.home.join(".gemini/AGENTS.md").is_file());

    // A broken list of computers is named and the rest still runs.
    let hosts = t.home.join(".config/ikarus/hosts.json");
    put(&hosts, r#"{"bots":["demo"]}"#);
    t.check(
        &["onboard", "--headless"],
        "~/.config/ikarus/hosts.json: invalid hosts file",
    );
    fs::remove_file(hosts).unwrap();

    fs::remove_file(t.home.join(".claude")).unwrap();
    fs::rename(t.home.join(".config"), t.home.join("settings")).unwrap();
    symlink("settings", t.home.join(".config")).unwrap();
    let before = snapshot(&t.home.join(".codex"));
    t.check(&["onboard", "--headless"], ".config is a link to");
    assert!(before == snapshot(&t.home.join(".codex")));
}

/// A computer that is set up sees the same files from every folder, also with private settings.
#[test]
fn an_install_says_the_same_in_every_folder() {
    let mut t = empty();
    t.ok(&["onboard", "--headless"]);
    let overlay = t.home.join(".config/ikarus/overlay");
    put(
        overlay.join("skills/sample/SKILL.md"),
        "---\nname: sample\ndescription: sample\n---\nSkill",
    );
    mode(&overlay, 0o700);
    let release = t.root.join("release");
    let elsewhere = std::mem::replace(&mut t.cwd, release);
    t.ok(&["install"]);
    put(elsewhere.join("dist/index.html"), "a web page");
    for folder in [t.cwd.clone(), elsewhere, t.home.clone()] {
        t.cwd = folder;
        assert_eq!(t.ok(&["install", "drift"]).trim(), "no changes");
        // A file that is gone is missed in every folder.
        let rules = t.home.join(".claude/CLAUDE.md");
        fs::remove_file(&rules).unwrap();
        t.check(&["install", "drift"], "install .claude/CLAUDE.md");
        assert!(t.ok(&["doctor"]).contains("home-install: problem"));
        t.ok(&["install"]);
        assert!(rules.is_file());
    }
    // The name of a computer is its own and never comes with shared private settings.
    put(
        overlay.join("config.toml"),
        "[computer]\nname = \"other\"\n",
    );
    t.check(&["config", "check"], "host-local section in overlay");
}

#[test]
fn a_bot_is_declared_without_a_checkout() {
    let t = empty();
    let out = t.ok(&[
        "onboard",
        "--headless",
        "--bot",
        "Dispatcher",
        "slopmeister",
    ]);
    assert!(
        out.contains("bot create --offer --name 'Dispatcher'"),
        "{out}"
    );
    let list = text(t.home.join(".config/ikarus/overlay/bots.toml"));
    let settings = text(t.home.join(".config/ikarus/config.toml"));
    let name = settings
        .lines()
        .find_map(|l| l.strip_prefix("name = "))
        .unwrap();
    assert!(list.contains(&format!("host = {name}")), "{list}");
    let first = snapshot(&t.home);
    t.ok(&["onboard", "--headless"]);
    assert!(first == snapshot(&t.home));
}

/// What a person changed in a part that Ikarus wrote stays as well, until the person orders it.
#[test]
fn a_changed_hook_of_ikarus_stays_and_is_named() {
    let t = empty();
    t.ok(&["onboard", "--headless"]);
    let agy = t.home.join(".gemini/config/hooks.json");
    let codex = t.home.join(".codex/hooks.json");
    let other = text(&codex);
    // Another program adds its own hook. That alone is no reason to ask.
    let mut saved: Value = serde_json::from_str(&other).unwrap();
    let own = serde_json::json!({"hooks":[{"type":"command","command":"other"}]});
    saved["hooks"]["Stop"] = serde_json::json!([own]);
    put(&codex, saved.to_string());
    let longer = text(&agy).replacen("\"timeout\": 10", "\"timeout\": 11", 1);
    assert_ne!(longer, text(&agy));
    put(&agy, &longer);
    let out = t.ok(&["onboard", "--headless"]);
    t.ok(&["onboard", "--headless", "--step", "install"]);
    assert_eq!(text(&agy), longer);
    assert!(
        out.contains("The part of Ikarus in ~/.gemini/config/hooks.json"),
        "{out}"
    );
    assert!(!out.contains("~/.codex/hooks.json"), "{out}");
    assert!(text(&codex).contains("\"other\""));
    t.ok(&["install"]);
    assert_ne!(text(&agy), longer);

    // Trust that a person took from a hook comes back only on their word.
    let settings = t.home.join(".codex/config.toml");
    let given = text(&settings);
    let taken: String = given
        .lines()
        .filter(|line| !line.starts_with("trusted_hash"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(taken.trim(), given.trim());
    put(&settings, &taken);
    let out = t.ok(&["onboard", "--headless"]);
    assert_eq!(text(&settings), taken);
    assert!(
        out.contains("The part of Ikarus in ~/.codex/config.toml"),
        "{out}"
    );
    t.ok(&["install"]);
    assert!(text(&settings).contains("trusted_hash"));
}

/// A release gives the hooks a new name. Only what a person did to them makes a file stay, under both names.
#[test]
fn hooks_follow_the_name_of_the_program_and_keep_what_a_person_did() {
    const FILES: [(&str, &str); 3] = [
        (".claude/settings.json", "/hooks/Stop"),
        (".codex/hooks.json", "/hooks/PermissionRequest"),
        (".gemini/config/hooks.json", "/slopmeister-turn-end/Stop"),
    ];
    let t = empty();
    let ikarus = t.home.join(".local/bin/ikarus");
    let read = |file: &str| -> Value { serde_json::from_str(&text(t.home.join(file))).unwrap() };
    let calls =
        |file: &str, name: &str| text(t.home.join(file)).contains(&format!(".local/bin/{name}"));
    // While another program has the new name, the hooks keep the old one.
    let old_name = || {
        let _ = fs::remove_file(&ikarus);
        put(&ikarus, "another program");
        t.ok(&["install"]);
        for (file, _) in FILES {
            assert!(calls(file, "slop") && !calls(file, "ikarus"), "{file}");
        }
    };
    let held = |file: &str| match file {
        ".claude/settings.json" => format!("changed ~/{file}"),
        _ => format!("The part of Ikarus in ~/{file}"),
    };
    let trust = t.home.join(".codex/config.toml");
    let edit = |file: &str, change: &dyn Fn(&mut Value)| {
        let mut saved = read(file);
        change(&mut saved);
        put(t.home.join(file), saved.to_string());
    };

    // A hook of another program is no reason to keep the old name.
    old_name();
    let other = serde_json::json!([{"hooks":[{"type":"command","command":"other"}]}]);
    for (file, _) in FILES {
        edit(file, &|saved| match file {
            ".gemini/config/hooks.json" => saved["other"] = serde_json::json!({"Stop":other}),
            _ => saved["hooks"]["SubagentStop"] = other.clone(),
        });
    }
    let trusted = format!(
        "{}\n[projects.x]\ntrust_level = \"trusted\"\n",
        text(&trust)
    );
    put(&trust, &trusted);
    fs::remove_file(&ikarus).unwrap();
    let out = t.ok(&["onboard", "--headless"]);
    assert!(!out.contains("The part of Ikarus"), "{out}");
    // A changed file of Claude always waits for its person, and the old name works.
    assert!(out.contains("changed ~/.claude/settings.json"), "{out}");
    for (file, _) in &FILES[1..] {
        assert!(
            calls(file, "ikarus") && text(t.home.join(file)).contains("\"other\""),
            "{file}"
        );
    }
    let first = snapshot(&t.home);
    t.ok(&["onboard", "--headless"]);
    assert!(first == snapshot(&t.home), "the second run changed a file");

    for old in [false, true] {
        for (file, place) in FILES {
            for removed in [false, true] {
                fs::remove_file(&ikarus).unwrap();
                fs::remove_file(t.home.join(file)).unwrap();
                t.ok(&["install"]);
                if old {
                    old_name();
                }
                edit(file, &|saved| {
                    let list = saved.pointer_mut(place).unwrap();
                    if removed {
                        *list = serde_json::json!([]);
                    } else if list[0]["hooks"].is_array() {
                        list[0]["hooks"][0]["timeout"] = 11.into();
                    } else {
                        list[0]["timeout"] = 11.into();
                    }
                });
                if old {
                    fs::remove_file(&ikarus).unwrap();
                }
                let mine = text(t.home.join(file));
                let case = format!("{file}, old name {old}, removed {removed}");
                let out = t.ok(&["onboard", "--headless"]);
                assert!(out.contains(&held(file)), "{case}: {out}");
                let mut step = t.cmd(&t.slop);
                step.args(["onboard", "--headless", "--step", "install"]);
                // Without the Codex hooks this step stops and says why.
                step.output().unwrap();
                assert_eq!(text(t.home.join(file)), mine, "{case}");
            }
        }
        // Trust that a person took stays away, also when the hook gets its new name.
        fs::remove_file(&ikarus).unwrap();
        t.ok(&["install"]);
        if old {
            old_name();
        }
        let given = text(&trust);
        let (before, rest) = given.split_once("trusted_hash").unwrap();
        let taken = format!("{before}{}", rest.split_once('\n').unwrap().1);
        put(&trust, &taken);
        if old {
            fs::remove_file(&ikarus).unwrap();
        }
        let out = t.ok(&["onboard", "--headless"]);
        assert!(out.contains(&held(".codex/config.toml")), "{old}: {out}");
        assert_eq!(text(&trust), taken, "{old}");
    }
}

/// One entry for all files that one command replaces, and a word about each file that is set up again.
#[test]
fn the_list_says_what_its_command_does() {
    let t = empty();
    t.ok(&["onboard", "--headless"]);
    let (agy, codex) = (".gemini/config/hooks.json", ".codex/hooks.json");
    for file in [agy, codex] {
        let file = t.home.join(file);
        put(
            &file,
            text(&file).replacen("\"timeout\": ", "\"timeout\": 1", 1),
        );
    }
    let out = t.ok(&["onboard", "--headless"]);
    let both = format!("The part of Ikarus in ~/{agy}, ~/{codex} was changed, so each file stays");
    assert!(out.contains(&both), "{out}");
    assert_eq!(out.matches("\n   ikarus install\n").count(), 1, "{out}");
    t.ok(&["install"]);

    let settings = ".codex/config.toml";
    for file in [agy, codex, settings] {
        fs::remove_file(t.home.join(file)).unwrap();
    }
    let out = t.ok(&["onboard", "--headless"]);
    for file in [agy, codex, settings] {
        assert!(out.contains(&format!(" install {file}\n")), "{file}: {out}");
    }
    put(t.home.join(settings), "");
    let out = t.ok(&["onboard", "--headless"]);
    assert!(out.contains(&format!(" install {settings}\n")), "{out}");
    assert!(text(t.home.join(settings)).contains("trusted_hash"));

    // A fault that stops several parts is one entry.
    put(t.home.join(".config/ikarus/config.toml"), "no settings");
    let mut broken = t.cmd(&t.slop);
    let out = broken.args(["onboard", "--headless"]).output().unwrap();
    assert!(!out.status.success());
    let out = String::from_utf8_lossy(&out.stderr).into_owned();
    let (_, list) = out.split_once("Only you can do this (").unwrap();
    assert_eq!(list.matches("config.toml").count(), 1, "{out}");
}

/// Only the files that are missing are written, and the groups of a known computer are its owner's choice.
#[test]
fn a_computer_with_one_old_file_keeps_its_groups() {
    let t = empty();
    let config = t.home.join(".config/ikarus");
    put(config.join("host"), "demo");
    let out = t.ok(&["onboard", "--headless"]);
    assert!(
        out.contains("Add these lines to ~/.config/ikarus/config.toml"),
        "{out}"
    );
    assert!(!config.join("config.toml").exists());
    fs::remove_file(config.join("host")).unwrap();
    put(
        config.join("hosts.json"),
        r#"{"bots":{"hosts":{"demo":{}}},"agent_hosts":{"hosts":{"demo":{}}}}"#,
    );
    let out = t.ok(&["onboard", "--headless"]);
    assert!(out.contains("into ~/.config/ikarus/host."), "{out}");
    assert!(!config.join("config.toml").exists());
}
