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
    if program != "~/.local/bin/slop" {
        let file = home.join(program.strip_prefix("~/")?);
        let Ok(script) = fs::read_to_string(&file) else {
            return Some(format!("{program} does not exist"));
        };
        if file.metadata().unwrap().permissions().mode() & 0o100 == 0 {
            return Some(format!("{program} cannot run"));
        }
        // The script hides a failed call, so its own calls count as well.
        return script.split("\"$slop\" ").skip(1).find_map(|rest| {
            let plain = |w: &&str| w.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            let words: Vec<_> = rest.split(' ').take_while(plain).collect();
            let call = format!("~/.local/bin/slop {}", words.join(" "));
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

/// A program of a hook that is missing on a plain system. `fault` checks the ones in the home folder.
fn missing(text: &str) -> Option<String> {
    let make = |rule: &str| regex::Regex::new(rule).unwrap();
    let text = text.replace("\"$HOME/.local/bin/slop\"", "~/.local/bin/slop");
    let text = make(r"[0-9]*>+\s*(?:&[0-9]|[^\s;&|)]+)").replace_all(&text, " ");
    let text = make(r#"'[^']*'|"[^"]*""#).replace_all(&text, "QUOTED");
    let start = make(r"^(?:\s|(?:if|then|else|!|exec)(?:\s|$)|\w+=\S*)*");
    text.split([';', '|', '&', '(', ')', '\n'])
        .find_map(|part| {
            let program = start.replace(part, "");
            let program = program.split_whitespace().next()?;
            // The shell runs these itself, and a pattern of `case` is no program.
            if matches!(program, "case" | "esac" | "fi" | "exit") || program.starts_with(['~', '*'])
            {
                return None;
            }
            if program == "QUOTED" {
                return Some("a program stands in quotes".into());
            }
            let found = ["/bin", "/usr/bin"].map(|dir| Path::new(dir).join(program).is_file());
            (!found.contains(&true)).then(|| format!("{program} does not exist"))
        })
}

#[test]
fn every_delivered_hook_calls_a_program_and_a_command_that_exist() {
    let mut t = Setup::new();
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
    t.ok(&["install"]);

    let list: Value = serde_json::from_str(&t.ok(&["commands", "--json"])).unwrap();
    let list = &list["result"];
    let hooks = list["hooks"].as_array().unwrap();
    let mut files = BTreeSet::new();
    for hook in hooks {
        let calls = hook["calls"].as_array().unwrap();
        assert!(!calls.is_empty(), "no program in {hook}");
        assert_eq!(missing(hook["command"].as_str().unwrap()), None, "{hook}");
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
        "\"$slop\" worker watch-gone || true\n",
    );
    mode(home.join("broken.sh"), 0o700);
    for (call, wrong) in [
        ("~/.local/bin/slop hook stat", "ikarus hook stat is unknown"),
        (
            "~/.local/bin/slop workspace check --gone",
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
            "gone-program state; ~/.local/bin/slop hook state",
            "gone-program does not exist",
        ),
        (
            "[ -z \"$a\" ] || a=$(/opt/gone/program \"$a\") 2>&1\nexit 0",
            "/opt/gone/program does not exist",
        ),
        ("\"$tool\" state", "a program stands in quotes"),
    ] {
        assert_eq!(missing(text).as_deref(), Some(wrong));
    }
}
