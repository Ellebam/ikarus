use super::*;
use serde_json::Value;
use std::collections::BTreeSet;

/// The event and the command of every hook in a settings file.
fn written(events: &Value) -> BTreeSet<(String, String)> {
    let mut found = BTreeSet::new();
    for (event, groups) in events.as_object().unwrap() {
        for group in groups.as_array().unwrap() {
            let alone = std::slice::from_ref(group);
            for hook in group["hooks"].as_array().map_or(alone, Vec::as_slice) {
                found.insert((event.clone(), hook["command"].as_str().unwrap().to_owned()));
            }
        }
    }
    found
}

/// What is wrong with a call: a program that is not in this home, or a command that the list does not hold.
fn fault(call: &str, list: &Value, home: &Path) -> Option<String> {
    let (program, words) = call.split_once(' ').unwrap_or((call, ""));
    if !["~/.local/bin/ikarus", "~/.local/bin/slop"].contains(&program) {
        let file = home.join(program.strip_prefix("~/")?);
        let Ok(script) = fs::read_to_string(&file) else {
            return Some(format!("{program} does not exist"));
        };
        if file.metadata().unwrap().permissions().mode() & 0o100 == 0 {
            return Some(format!("{program} cannot run"));
        }
        // The script hides a failed call, so its own calls count as well.
        return script.split("\"$ikarus\" ").skip(1).find_map(|rest| {
            let plain = |w: &&str| w.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            let words: Vec<_> = rest.split(' ').take_while(plain).collect();
            let call = format!("~/.local/bin/ikarus {}", words.join(" "));
            (!words.is_empty())
                .then(|| fault(&call, list, home))
                .flatten()
        });
    }
    let (options, words): (Vec<_>, Vec<_>) =
        words.split(' ').partition(|word| word.starts_with("--"));
    let mut commands = list["commands"].as_array().unwrap().iter();
    let Some(command) = commands.find(|c| c["words"] == serde_json::json!(words)) else {
        return Some(format!("ikarus {} is unknown", words.join(" ")));
    };
    let known = command["options"].as_array().unwrap();
    let wrong = options
        .iter()
        .find(|o| !known.iter().any(|k| k["name"] == **o))?;
    Some(format!("ikarus {} {wrong} is unknown", words.join(" ")))
}

/// A program of a hook that is missing in this home or on a plain system.
fn missing(text: &str, home: &Path) -> Option<String> {
    let make = |rule: &str| regex::Regex::new(rule).unwrap();
    let text = make(r#""\$HOME/([^"$]+)""#).replace_all(text, "~/$1");
    let text = make(r"[0-9]*>+\s*(?:&[0-9]|[^\s;&|)]+)").replace_all(&text, " ");
    let text = make(r#"'[^']*'|"[^"]*""#).replace_all(&text, "QUOTED");
    let start = make(r"^(?:\s|(?:if|then|else|!|exec)(?:\s|$)|\w+=\S*)*");
    text.split([';', '|', '&', '(', ')', '\n'])
        .find_map(|part| {
            let program = start.replace(part, "");
            let program = program.split_whitespace().next()?;
            // The shell runs these itself, and a pattern of `case` is no program.
            if matches!(program, "case" | "esac" | "fi" | "exit") || program.starts_with('*') {
                return None;
            }
            if program == "QUOTED" {
                return Some("a program stands in quotes".into());
            }
            let found = match program.strip_prefix("~/") {
                Some(file) => home.join(file).is_file(),
                None => ["/bin", "/usr/bin"]
                    .iter()
                    .any(|dir| Path::new(dir).join(program).is_file()),
            };
            (!found).then(|| format!("{program} does not exist"))
        })
}

/// A home that is ready for an installation of all hooks, with one bot.
fn prepare(t: &mut Setup) {
    let home = t.home.clone();
    let stage = t.root.join("stage");
    t.cwd = stage.clone();
    let overlay = home.join(".config/slop/overlay");
    overlay::bot_overlay(&home, &overlay.join("slop/bots.toml"));
    put(
        overlay.join("skills/sample/SKILL.md"),
        "---\nname: sample\ndescription: sample\n---\nSkill",
    );
    mode(&overlay, 0o700);
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    fs::create_dir(&stage).unwrap();
    mode(&stage, 0o700);
    copy(assets.join("plots"), stage.join("plots"));
    copy(assets.join("home"), stage.join("plots/home"));
    fs::create_dir(stage.join("src")).unwrap();
    for name in ["skills", "permissions.toml", "claude"] {
        copy(assets.join(name), stage.join("src").join(name));
    }
    put(home.join(".orca/bots/Example/bot.json"), "{}");
    t.ok(&["render"]);
}

/// The hooks without the second try of the two guards, which reaches the first name when the new one is gone.
fn first_try(hooks: &str) -> String {
    let second = r#" \|\| reply=\$\(\\"\$HOME/\.local/bin/slop\\" hook (agy-)?guard 2>/dev/null\)"#;
    let second = regex::Regex::new(second).unwrap();
    second.replace_all(hooks, "").into_owned()
}

/// The name that the hooks of a home call, each with its file, event and command.
fn called(t: &Setup, name: &str) -> Value {
    let list: Value = serde_json::from_str(&t.ok(&["commands", "--json"])).unwrap();
    let mut found = serde_json::Map::new();
    let hooks = list["result"]["hooks"].as_array().unwrap();
    for hook in hooks {
        let file = hook["file"].as_str().unwrap();
        // A bot calls the program only through its script.
        if let Some(file) = file.strip_prefix("~/").filter(|f| !f.contains("<bot>")) {
            let saved = text(t.home.join(file));
            let first = first_try(&saved);
            let guards = name == "ikarus" && !file.starts_with(".claude/");
            assert_eq!(first != saved, guards, "{file}: {saved}");
            for other in ["slop", "ikarus"] {
                let uses = first.contains(&format!("/.local/bin/{other} hook "))
                    || first.contains(&format!("/.local/bin/{other}\\\" hook "));
                assert_eq!(uses, other == name, "{file} {other}: {saved}");
            }
            found.insert(file.to_owned(), serde_json::from_str(&saved).unwrap());
        }
    }
    assert_eq!(found.len(), 3);
    found.into()
}

#[test]
fn hooks_call_ikarus_while_that_name_is_ours() {
    let mut t = names::releases("this");
    prepare(&mut t);
    let link = t.home.join(".local/bin/ikarus");
    let trust = |t: &Setup, hooks: &Value| {
        let config: toml::Table = toml::from_str(&text(t.home.join(".codex/config.toml"))).unwrap();
        for (event, native) in [
            ("PreToolUse", "pre_tool_use"),
            ("PermissionRequest", "permission_request"),
        ] {
            // The one group of ours stands alone, so no old hook is left beside the new one.
            let groups = hooks[".codex/hooks.json"]["hooks"][event]
                .as_array()
                .unwrap();
            assert_eq!(groups.len(), 1, "{event}");
            let key = format!(
                "{}:{native}:0:0",
                t.home.join(".codex/hooks.json").display()
            );
            assert_eq!(
                config["hooks"]["state"][&key]["trusted_hash"].as_str(),
                Some(&*slop_policy::hooks::codex_hash(groups[0].clone(), native)),
                "{event}"
            );
        }
    };
    // Another program has the name, as a link or a file. Its empty answer would let each command of Codex through.
    let line = "hooks keep ~/.local/bin/slop, because ~/.local/bin/ikarus is another program";
    symlink("/usr/bin/true", &link).unwrap();
    let report = t.ok(&["install"]);
    assert_eq!(report.lines().filter(|l| *l == line).count(), 1, "{report}");
    assert!(
        report.contains("preserve foreign .local/bin/ikarus"),
        "{report}"
    );
    trust(&t, &called(&t, "slop"));
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("/usr/bin/true"));
    fs::remove_file(&link).unwrap();
    write_program(&link, "#!/bin/sh\n", 0o755);
    let report = t.ok(&["install"]);
    assert_eq!(report.lines().filter(|l| *l == line).count(), 1, "{report}");
    let before = called(&t, "slop");
    trust(&t, &before);

    fs::remove_file(&link).unwrap();
    let diff = t.ok(&["install", "--diff"]);
    assert!(
        diff.contains(".codex/hooks.json") && !diff.contains(line),
        "{diff}"
    );
    assert!(!t.ok(&["install"]).contains(line));
    let after = called(&t, "ikarus");
    trust(&t, &after);
    let named = before.to_string();
    let named = named.replace("/.local/bin/slop", "/.local/bin/ikarus");
    let named = named.replace("the slop program", "the ikarus program");
    assert_eq!(first_try(&after.to_string()), named);
    assert_eq!(t.ok(&["install"]), "no changes\n");

    // The way back to a release without the second name takes the link away.
    t.ok(&["update", "--rollback"]);
    assert!(!link.is_symlink());
    t.ok(&["install"]);
    trust(&t, &called(&t, "slop"));
}

#[test]
fn every_delivered_hook_calls_a_program_and_a_command_that_exist() {
    let mut t = names::releases("this");
    prepare(&mut t);
    let home = t.home.clone();
    t.ok(&["install"]);

    let list: Value = serde_json::from_str(&t.ok(&["commands", "--json"])).unwrap();
    let list = &list["result"];
    let hooks = list["hooks"].as_array().unwrap();
    let mut files = BTreeSet::new();
    for hook in hooks {
        let calls = hook["calls"].as_array().unwrap();
        assert!(!calls.is_empty(), "no program in {hook}");
        assert_eq!(
            missing(hook["command"].as_str().unwrap(), &home),
            None,
            "{hook}"
        );
        for call in calls {
            assert_eq!(fault(call.as_str().unwrap(), list, &home), None, "{hook}");
        }
        files.insert(hook["file"].as_str().unwrap());
    }
    // The list names exactly the hooks that the installation wrote.
    let installed: Vec<_> = files.iter().filter_map(|f| f.strip_prefix("~/")).collect();
    assert_eq!(installed.len(), 4, "{files:?}");
    for file in installed {
        let saved: Value =
            serde_json::from_str(&text(home.join(file.replace("<bot>", "Example")))).unwrap();
        let mut actual = BTreeSet::new();
        if file.starts_with(".gemini/") {
            for (_, events) in saved.as_object().unwrap() {
                actual.append(&mut written(events));
            }
        } else {
            actual = written(&saved["hooks"]);
        }
        let named: BTreeSet<_> = hooks
            .iter()
            .filter(|h| h["file"].as_str().unwrap().strip_prefix("~/") == Some(file))
            .map(|h| (h["event"].as_str().unwrap(), h["command"].as_str().unwrap()))
            .map(|(event, command)| (event.to_owned(), command.to_owned()))
            .collect();
        assert_eq!(actual, named, "{file}");
    }
    // Each kind of fault is seen, also behind a wrapper that hides it.
    put(
        home.join("broken.sh"),
        "\"$ikarus\" worker watch-gone || true\n",
    );
    mode(home.join("broken.sh"), 0o700);
    for (call, wrong) in [
        (
            "~/.local/bin/ikarus hook stat",
            "ikarus hook stat is unknown",
        ),
        (
            "~/.local/bin/ikarus workspace check --gone",
            "ikarus workspace check --gone is unknown",
        ),
        (
            "~/.claude/gone.sh watch",
            "~/.claude/gone.sh does not exist",
        ),
        ("~/broken.sh watch", "ikarus worker watch-gone is unknown"),
    ] {
        assert_eq!(fault(call, list, &home).as_deref(), Some(wrong));
    }
    for (text, wrong) in [
        (
            "gone-program state; ~/.local/bin/ikarus hook state",
            "gone-program does not exist",
        ),
        (
            "[ -z \"$a\" ] || a=$(/opt/gone/program \"$a\") 2>&1\nexit 0",
            "/opt/gone/program does not exist",
        ),
        (
            "x=$(~/.local/bin/gone state); ~/.local/bin/ikarus hook state",
            "~/.local/bin/gone does not exist",
        ),
        ("\"$tool\" state", "a program stands in quotes"),
    ] {
        assert_eq!(missing(text, &home).as_deref(), Some(wrong));
    }
}
