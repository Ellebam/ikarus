use slop_core::api::app::words::{self, Owner};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::Path,
    process::Command,
};

/// Stands among the options of a command that takes more words, such as a path.
const WORDS: &str = "[operands]";

/// The options of every command, and the words that lead to it, from the list that the program prints.
fn known() -> HashMap<String, BTreeSet<String>> {
    let out = Command::new(env!("CARGO_BIN_EXE_slop"))
        .args(["commands", "--json"])
        .output()
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
    let rows = |name: &str| list["result"][name].as_array().unwrap();
    let mut known = HashMap::new();
    for command in rows("commands") {
        let words: Vec<_> = command["words"]
            .as_array()
            .unwrap()
            .iter()
            .map(text)
            .collect();
        let mut options: BTreeSet<_> = ["--json", "--help"].map(str::to_owned).into();
        options.extend(
            command["options"]
                .as_array()
                .unwrap()
                .iter()
                .map(|o| text(&o["name"])),
        );
        // Some commands read their options themselves and name them in the text below their help.
        // A text in backticks there calls another command.
        for part in text(&command["more"]).split('`').step_by(2) {
            let words = part.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            options.extend(words.filter(|w| w.starts_with("--")).map(str::to_owned));
        }
        let help = Command::new(env!("CARGO_BIN_EXE_slop"))
            .arg("help")
            .args(&words)
            .output()
            .unwrap();
        if String::from_utf8(help.stdout).unwrap().contains(WORDS) {
            options.insert(WORDS.to_owned());
        }
        known.insert(words.join(" "), options);
    }
    // A word that goes is no longer shown anywhere but in its own table.
    for row in rows("old").iter().filter(|row| row["after"].is_null()) {
        let (old, now) = (text(&row["old"]), text(&row["now"]));
        match (old.split_once(" --"), now.split_once(" --")) {
            (Some((command, option)), Some(_)) => {
                known
                    .get_mut(command)
                    .unwrap()
                    .insert(format!("--{option}"));
            }
            _ => {
                let more: Vec<_> = known
                    .iter()
                    .filter_map(|(k, v)| Some((k.strip_prefix(&format!("{now} "))?, v)))
                    .map(|(rest, v)| (format!("{old} {rest}"), v.clone()))
                    .collect();
                known.extend(more);
            }
        }
    }
    for row in rows("inner") {
        known.insert(text(&row["words"]), BTreeSet::new());
    }
    known
}

/// Checks every call of this program in an example. It never runs one.
fn check(example: &str, known: &HashMap<String, BTreeSet<String>>) -> Result<(), String> {
    let first: Vec<_> = example.split_whitespace().take(2).collect();
    if matches!(first[..], ["repository", "add" | "status"]) {
        return Err("use ikarus workspace before repository".into());
    }
    let quotes = ['[', ']', '.', ',', '(', ')', '"', '\'', ';', ':'];
    let tokens: Vec<_> = example.split_whitespace().collect();
    let mut seen = 0;
    for (i, token) in tokens.iter().enumerate() {
        if i < seen {
            continue;
        }
        let program = token.trim_start_matches("$(").trim_matches(quotes);
        let path = program.rsplit_once('/').map_or("", |(path, _)| path);
        if !matches!(program.rsplit('/').next(), Some("ikarus" | "slop"))
            || path.ends_with("crates")
            || i > 0 && matches!(tokens[i - 1], "-p" | "--bin" | "--test" | "-I")
        {
            continue;
        }
        // A version or a placeholder follows the name in other texts.
        let start =
            |w: &&str| w.starts_with(|c: char| c.is_ascii_lowercase()) || w.starts_with("--");
        if !tokens.get(i + 1).is_some_and(start) {
            continue;
        }
        let word = |at: usize| tokens.get(at).map_or("", |word| word.trim_matches(quotes));
        let named = usize::from(word(i + 1) == "app");
        let (first, second) = (word(i + 1 + named), word(i + 2 + named));
        if named > 0 || words::owner(first, Some(second)) == Owner::App {
            // The app has its own list. Which options its commands take is not in there.
            let names: Vec<_> = if named > 0 {
                words::commands().map(str::to_owned).collect()
            } else {
                words::of_app().collect()
            };
            let call = tokens[i + 1 + named..]
                .iter()
                .map(|word| word.trim_matches(quotes));
            let call = call.collect::<Vec<_>>().join(" ") + " ";
            if !(names
                .iter()
                .any(|name| call.starts_with(&format!("{name} ")))
                || named > 0 && ["--help", "<words>"].contains(&first))
            {
                return Err(format!(
                    "unknown command of the app: ikarus {}",
                    call.trim()
                ));
            }
            continue;
        }
        let mut name = String::new();
        let mut options = None;
        let mut help = false;
        for (at, raw) in tokens.iter().enumerate().skip(i + 1) {
            seen = at + 1;
            if matches!(*raw, "--" | "|" | "||" | "&&" | ";") || raw.starts_with('>') {
                break;
            }
            let word = raw.trim_matches(quotes);
            let option = word.split('=').next().unwrap();
            if let Some(options) = options {
                let options: &BTreeSet<String> = options;
                if option.starts_with("--") && !options.contains(option) {
                    return Err(format!("unknown option {option} for ikarus {name}"));
                }
                if !option.starts_with("--") && (help || !options.contains(WORDS)) {
                    return Err(format!("{word} is one word too many for ikarus {name}"));
                }
            } else if matches!(word, "--json" | "help") {
                help |= word == "help";
                continue;
            } else if name.is_empty() && matches!(word, "--version" | "--help") {
                break;
            } else {
                name = format!("{name} {word}").trim().to_owned();
            }
            // A longer command wins, as `install drift` over `install`.
            let longer = tokens
                .get(at + 1)
                .map(|next| format!("{name} {}", next.trim_matches(quotes)));
            if options.is_none() && !longer.is_some_and(|name| known.contains_key(&name)) {
                options = known.get(&name);
            }
            let group = || known.keys().any(|k| k.starts_with(&format!("{name} ")));
            if options.is_none() && !group() {
                return Err(format!("unknown command ikarus {name}"));
            }
            if raw.ends_with([';', ')']) {
                break;
            }
        }
    }
    Ok(())
}

#[test]
fn every_command_in_a_text_is_in_the_list() {
    let known = known();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut todo: Vec<_> = [
        "assets",
        "docs",
        "evals",
        "host",
        "README.md",
        "CONTRIBUTING.md",
    ]
    .map(|name| root.join(name))
    .into();
    let mut errors = Vec::new();
    let mut count = 0;
    while let Some(path) = todo.pop() {
        if path.is_dir() {
            todo.extend(fs::read_dir(path).unwrap().map(|e| e.unwrap().path()));
        } else if let Some(kind @ ("md" | "toml" | "sh")) =
            path.extension().and_then(|s| s.to_str())
        {
            let mut fence = kind != "md";
            for (i, line) in fs::read_to_string(&path).unwrap().lines().enumerate() {
                if line.trim_start().starts_with("```") {
                    fence = !fence;
                    continue;
                }
                let code = line.split('`').enumerate();
                for (_, example) in code.filter(|(n, _)| fence || n % 2 == 1) {
                    count += 1;
                    // The guide to 2.0.0 tells how to end a desktop of 1.2.0, which still had that command.
                    if path.ends_with("docs/releases.md") && example.starts_with("ikarus desktop") {
                        continue;
                    }
                    // Its guide to 1.2.0 names the command of that time, and the page lists each old word once.
                    let past = path.ends_with("docs/releases.md")
                        || path.ends_with("docs/commands.md")
                            && line.starts_with("| `ikarus browser` |");
                    if past && example.starts_with("ikarus browser") {
                        continue;
                    }
                    if let Err(reason) = check(example, &known) {
                        errors.push(format!("{}:{}: {reason}", path.display(), i + 1));
                    }
                }
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    assert!(count > 1000, "only {count} examples");
    for good in [
        "ikarus board pickup --once 5",
        "ikarus --json install drift",
        "ikarus cellar status --porcelain",
        "ikarus doctor --cellar",
        "ikarus action jira-read --issue DEMO-1",
        "cargo run -p slop -- anything",
        "ikarus launch demo work -- --anything",
        "ikarus help install drift",
        "ikarus help op run",
        "ikarus commands --json >list.json",
        "ikarus terminal list --json",
        "ikarus app terminal list",
        "ikarus app --help",
        "ikarus mail check --run <own Run>",
        "ikarus worker start",
    ] {
        assert_eq!(check(good, &known), Ok(()), "{good}");
    }
    for bad in [
        "ikarus board missing",
        "ikarus render && ikarus missing",
        "ikarus render | slop missing",
        "ikarus --json missing",
        "~/.local/bin/slop install --missing",
        "ikarus install drift --all",
        "ikarus board pickup --missing",
        "ikarus cellar missing",
        "ikarus action jira-write --transitions DEMO-1",
        "ikarus help install drfit",
        "ikarus help spine gate now",
        "ikarus commands mail",
        "ikarus browser close <state>",
        "repository add /demo",
        "ikarus terminal lst",
        "ikarus app terminal",
        "ikarus app deliver",
        "ikarus mail chek",
        "ikarus worker begin",
    ] {
        assert!(check(bad, &known).is_err(), "{bad}");
    }
}

/// Places that keep the old command word: file, part of the line, reason. Everything else shows `ikarus`.
const KEEP: &[(&str, &str, &str)] = &[
    // The installed file keeps its name, and other programs or saved files hold this path.
    (
        "crates/slop-session/src/clients/trust.rs",
        "/pinned/slop hook ",
        HOOK,
    ),
    (
        "crates/slop-session/src/workspace/payload.rs",
        "slop hook",
        HOOK,
    ),
    (
        "crates/slop-setup/src/install/hooks.rs",
        "slop hook\"",
        HOOK,
    ),
    (
        "crates/slop-setup/src/install/hooks.rs",
        "/pinned/slop hook ",
        HOOK,
    ),
    // The second try of the two home guards.
    (
        "docs/commands.md",
        "hook guard`, `~/.local/bin/slop hook guard`",
        HOOK,
    ),
    (
        "docs/commands.md",
        "hook agy-guard`, `~/.local/bin/slop hook agy-guard`",
        HOOK,
    ),
    (
        "assets/home/orca/settings.json",
        "/current/slop\\\" dispatch ",
        PATH,
    ),
    (
        "assets/plots/vault/bin/vault-commit.sh",
        "/current/slop\" cellar sweep",
        PATH,
    ),
    (
        "crates/slop-setup/src/units/inspect.rs",
        "/current/slop\" cellar sweep",
        PATH,
    ),
    (
        "crates/slop-setup/src/units/mod.rs",
        "slop\\\" meter run",
        PATH,
    ),
    (
        "crates/slop-setup/src/update/mod.rs",
        "./slop install -- ",
        PATH,
    ),
    (
        "crates/slop-session/src/launch/live.rs",
        ".local/bin/slop --json worker",
        PATH,
    ),
    (
        "crates/slop-session/src/remote/mod.rs",
        ".local/bin/slop remote-stdio",
        PATH,
    ),
    // A running bot or worker reads these, and its own rules know only the old word.
    (
        "assets/home/claude/bot-housekeeping-hook.sh",
        "run slop redispatch bot",
        RUNNING,
    ),
    ("crates/slop-session/src/meter/mod.rs", "| slop {}", RUNNING),
    (
        "crates/slop-serve/src/board/actions.rs",
        "slop deliver --push-only",
        BOARD,
    ),
    (
        "assets/skills/workstation/SKILL.md",
        "`slop install drift`",
        RUNNING,
    ),
    (
        "crates/slop-setup/src/doctor/host.rs",
        "run slop install",
        "the second name is missing there, so only the first one works",
    ),
    // Both words stay allowed or blocked, and old records hold the old one.
    ("crates/slop-core/src/names.rs", "slop deliver", RULE),
    ("crates/slop-core/src/names.rs", "slop --json deliver", RULE),
    ("assets/permissions.toml", "slop action ", RULE),
    ("assets/home/codex/rules/default.rules", "[\"slop\", ", RULE),
    (
        "crates/slop-session/src/clients/policy.rs",
        "slop deliver",
        RULE,
    ),
    (
        "crates/slop-session/src/clients/policy.rs",
        "slop --json deliver",
        RULE,
    ),
    (
        "crates/slop-session/src/workspace/permissions.rs",
        "slop\", \"",
        RULE,
    ),
    ("crates/slop-setup/src/render/bots.rs", "slop {cmd}", RULE),
    (
        "crates/slop-session/src/worker/command.rs",
        "\"slop review run\"",
        "a status value that other programs compare",
    ),
    (
        "crates/slop-transcripts/src/reader/timing/events.rs",
        "(\"slop\", [",
        "reads commands of old sessions",
    ),
    (
        "crates/slop-setup/src/update/mod.rs",
        "slop {public}",
        "the signing label",
    ),
    // Guides.
    ("docs/testing-rust.md", "/release/slop --version", PATH),
    ("docs/testing-rust.md", "Run `slop --version` there", PATH),
    ("docs/testing-rust.md", "/current/slop\" --version", PATH),
    ("docs/home-install.md", "~/.local/bin/slop --version", PATH),
    ("docs/testing-sessions.md", "~/.local/bin/slop worker", PATH),
    ("docs/permissions.md", "`slop deliver`", RULE),
    ("docs/home-install.md", "`slop install`", FIRST),
    (
        "docs/home-install.md",
        "`slop install .local/bin/ikarus`",
        FIRST,
    ),
    (
        "docs/home-install.md",
        "`slop install --rollback .local/bin/ikarus`",
        FIRST,
    ),
    ("docs/home-install.md", "`slop doctor`", FIRST),
    // The current parts of the release guide.
    ("docs/releases.md", "whose own `slop update` cannot", OLDER),
    ("docs/releases.md", "    slop --version", OLDER),
    (
        "docs/releases.md",
        "older installed version runs `slop update --signed` or `slop update --to` itself, run `slop install .local/bin/ikarus` afterwards",
        OLDER,
    ),
    ("docs/releases.md", "    ~/.local/bin/slop --version", PATH),
    (
        "docs/releases.md",
        "move that program away and run `~/.local/bin/slop install .local/bin/ikarus`",
        PATH,
    ),
    ("docs/releases.md", "Then run `./slop install` with", PATH),
    ("docs/releases.md", "./slop install --diff", PATH),
    (
        "docs/releases.md",
        "return from there with `slop update --rollback`",
        OLDER,
    ),
    (
        "docs/releases.md",
        "Back on the new version, `slop install` restores the link",
        FIRST,
    ),
    // Task files. Only the list item that a task runs itself, not a text in it.
    ("taskfiles/check.yml", "      - target/debug/slop ", PATH),
    ("taskfiles/render.yml", "      - slop ", CALL),
    ("taskfiles/session.yml", "      - slop ", CALL),
    ("taskfiles/vault.yml", "      - slop ", CALL),
    ("taskfiles/workstation.yml", "      - slop ", CALL),
];
const HOOK: &str = "installed hook command, compared or hashed as it is";
const PATH: &str = "a path to the installed file, which keeps its name";
const RUNNING: &str = "sent to a running bot or worker";
const BOARD: &str = "stored with a board question, compared at pickup and run by a running worker";
const RULE: &str = "a rule for the old word, which still works";
const FIRST: &str = "the second name can be missing there or lead to another program";
const OLDER: &str = "an older version knows only the first name";
const CALL: &str = "the task runs it itself, and the second name can be missing on that computer";

#[test]
fn texts_show_the_new_command() {
    let help = Command::new(env!("CARGO_BIN_EXE_slop"))
        .arg("--help")
        .output()
        .unwrap();
    let names: Vec<_> = String::from_utf8(help.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("  "))
        .filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()))
        .map(|line| line.split_whitespace().next().unwrap().to_owned())
        .chain(["cellar".to_owned()])
        .collect();
    assert!(names.iter().any(|name| name == "launch"), "{names:?}");
    let old = regex::Regex::new(&format!(
        r#"\bslop\b"?(?:\.to_owned\(\)|\.into\(\))?(?:[^A-Za-z0-9/.\n-]{{1,12}}(?:--[a-z]|(?:{}|program)\b)| \{{)"#,
        names.join("|")
    ))
    .unwrap();
    // Match agent programs in context. A TLS client and client data retain their meanings.
    let stale = regex::Regex::new(concat!(
        r"(?i)\b(client (settings|instructions|arguments|output|effort)|both clients|",
        r"customer (work|traces|data|permissions)|",
        r"before harvest closes|merge, harvest( and release|, secret action))\b"
    ))
    .unwrap();
    for text in [
        "run slop install",
        "`slop --version`",
        "the slop program is missing",
        "vec![\"slop\".to_owned(), \"launch\"]",
    ] {
        assert!(old.is_match(text), "{text}");
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut todo: Vec<_> = [
        "assets",
        "docs",
        "host",
        "taskfiles",
        "Taskfile.yml",
        "README.md",
        "CONTRIBUTING.md",
    ]
    .map(|name| root.join(name))
    .into();
    for part in fs::read_dir(root.join("crates")).unwrap() {
        todo.push(part.unwrap().path().join("src"));
    }
    let (mut used, mut errors) = (vec![false; KEEP.len()], Vec::new());
    while let Some(path) = todo.pop() {
        if path.is_dir() {
            if !path.ends_with("node_modules") {
                todo.extend(fs::read_dir(path).unwrap().map(|e| e.unwrap().path()));
            }
            continue;
        }
        // Tests hold old commands as input.
        if path.ends_with("tests.rs") || path.to_str().unwrap().ends_with(".test.mjs") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let name = path.strip_prefix(&root).unwrap().to_str().unwrap();
        // The notes of an old release name the command of their time.
        let mut notes = 0..0;
        if name == "docs/releases.md" {
            let [from, to] = ["## Upgrading to 1.2.0", "## Publishing"].map(|head| {
                let at = text.lines().position(|line| line == head);
                at.unwrap_or_else(|| panic!("{name}: the heading \"{head}\" is missing"))
            });
            assert!(
                from < to,
                "{name}: the old notes must stand before \"## Publishing\""
            );
            notes = from..to;
        }
        for (i, line) in text.lines().enumerate() {
            if notes.contains(&i) {
                continue;
            }
            if let Some(found) = stale.find(line) {
                errors.push(format!(
                    "{name}:{}: outdated wording: {}",
                    i + 1,
                    found.as_str()
                ));
            }
            for found in old.find_iter(line) {
                // `cargo test -p slop` names the crate.
                if line[..found.start()].ends_with("-p ") {
                    continue;
                }
                let kept = KEEP.iter().position(|(file, part, _)| {
                    *file == name
                        && line
                            .match_indices(part)
                            .any(|(at, _)| at < found.end() && found.start() < at + part.len())
                });
                match kept {
                    Some(n) => used[n] = true,
                    None => errors.push(format!("{name}:{}: {}", i + 1, found.as_str())),
                }
            }
        }
    }
    errors.sort();
    for ((file, part, reason), _) in KEEP.iter().zip(used).filter(|(_, used)| !used) {
        errors.push(format!(
            "{file}: {part} is gone, take out its entry ({reason})"
        ));
    }
    assert!(
        errors.is_empty(),
        "use current names here:\n{}",
        errors.join("\n")
    );
}

struct Kept {
    files: Option<regex::Regex>,
    part: Option<(String, String)>,
    texts: Vec<(regex::Regex, std::cell::Cell<bool>)>,
}

fn keep_list(source: &str) -> Vec<Kept> {
    let list: toml::Table = toml::from_str(source).unwrap();
    let entries = list["keep"].as_array().unwrap();
    assert!(list.len() == 1 && !entries.is_empty());
    entries
        .iter()
        .map(|entry| {
            let entry = entry.as_table().unwrap();
            let known = ["name", "reason", "texts", "files", "from", "to"];
            assert!(entry.keys().all(|k| known.contains(&k.as_str())), "{entry}");
            let get = |key: &str| entry.get(key).map(|v| v.as_str().unwrap().to_owned());
            for key in ["name", "reason"] {
                assert!(get(key).is_some_and(|s| !s.trim().is_empty()), "{entry}");
            }
            assert_eq!(get("from").is_some(), get("to").is_some(), "{entry}");
            let texts = entry["texts"].as_array().unwrap();
            assert!(!texts.is_empty(), "{entry}");
            Kept {
                files: get("files").map(|s| regex::Regex::new(&s).unwrap()),
                part: get("from").zip(get("to")),
                texts: texts
                    .iter()
                    .map(|s| {
                        (
                            regex::Regex::new(s.as_str().unwrap()).unwrap(),
                            false.into(),
                        )
                    })
                    .collect(),
            }
        })
        .collect()
}

/// Every place of the old name in one file, its path included, that no entry of the list covers.
fn old_names(word: &str, path: &str, text: &str, list: &[Kept]) -> Vec<String> {
    let old = regex::Regex::new(word).unwrap();
    let mut inside = vec![false; list.len()];
    let mut found = vec![];
    for (number, line) in std::iter::once(path).chain(text.lines()).enumerate() {
        for (inside, entry) in inside.iter_mut().zip(list) {
            if let Some((from, to)) = &entry.part {
                *inside = number > 0 && line != to && (*inside || line == from);
            }
        }
        for hit in old.find_iter(line) {
            let mut kept = false;
            for (inside, entry) in inside.iter().zip(list) {
                if entry.files.as_ref().is_some_and(|f| !f.is_match(path))
                    || entry.part.is_some() && !inside
                {
                    continue;
                }
                for (text, used) in &entry.texts {
                    if text
                        .find_iter(line)
                        .any(|m| m.start() <= hit.start() && hit.end() <= m.end())
                    {
                        used.set(true);
                        kept = true;
                    }
                }
            }
            if !kept {
                found.push(format!("{path}:{number}: {}", line.trim()));
            }
        }
    }
    // Without its last line a part would reach to the end of the file and allow too much.
    for (inside, entry) in inside.iter().zip(list) {
        if let Some((from, to)) = &entry.part
            && *inside
            && entry.files.as_ref().is_none_or(|f| f.is_match(path))
        {
            found.push(format!("{path}: \"{to}\" does not stand after \"{from}\""));
        }
    }
    found
}

const PROJECT: &str = "(?i)slop[-_ ]?meister";
const PAGE_SERVER: &str = "(?i)grove";

/// Reads every file of the repository. `names` is the list of the places that may keep the old name.
fn stands_only_in(names: &str, old: &str, new: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // The build copy of cargo-mutants has no repository, so Git names no file there.
    if !root.join(".git").exists() {
        eprintln!("not checked: this copy has no Git repository");
        return;
    }
    let source = fs::read_to_string(root.join(names)).unwrap();
    let list = keep_list(&source);
    let out = Command::new("git")
        .args(["ls-files", "-z", "-t", "-co", "--exclude-standard"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success());
    let files = String::from_utf8(out.stdout).unwrap();
    let mut found = vec![];
    for file in files.split_terminator('\0') {
        let (tag, path) = file.split_once(' ').unwrap();
        // S marks a file that the launcher covers with its delivered copy. The list itself has to name the old name.
        if tag == "S" || path == names {
            continue;
        }
        let Ok(meta) = root.join(path).symlink_metadata() else {
            continue; // deleted, but not yet committed
        };
        // A picture has no text to read, but its file name counts.
        let bytes = if meta.is_file() {
            fs::read(root.join(path)).unwrap()
        } else {
            vec![]
        };
        found.extend(old_names(
            old,
            path,
            std::str::from_utf8(&bytes).unwrap_or(""),
            &list,
        ));
    }
    assert!(
        found.is_empty(),
        "{} places show the old name. Write {new}, or add an entry with a reason to {names}:\n{}",
        found.len(),
        found.join("\n")
    );
    let unused: Vec<_> = list
        .iter()
        .flat_map(|entry| &entry.texts)
        .filter(|(_, used)| !used.get())
        .map(|(text, _)| text.as_str())
        .collect();
    assert!(unused.is_empty(), "no longer needed: {unused:?}");
}

#[test]
fn old_name_stands_only_in_the_keep_list() {
    stands_only_in("fixtures/old-name.toml", PROJECT, "Ikarus");
}

#[test]
fn old_name_of_the_page_server_stands_only_in_the_keep_list() {
    stands_only_in("fixtures/holodeck-name.toml", PAGE_SERVER, "Holodeck");
}

#[test]
fn a_new_text_with_the_old_name_of_the_page_server_is_found() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let list = keep_list(&fs::read_to_string(root.join("fixtures/holodeck-name.toml")).unwrap());
    for (path, text, count) in [
        ("docs/orca.md", "Publish the page to Grove.", 1),
        (
            "assets/skills/hologram/SKILL.md",
            "Open Grove, then look.",
            1,
        ),
        (
            "crates/slop-tools/src/api.rs",
            "eprintln!(\"Grove, refused.\");",
            1,
        ),
        ("crates/slop-tools/src/api.rs", "\"grove: optional\"", 1),
        ("docs/releases.md", "- Grove has a new door.", 1),
        (
            "docs/releases.md",
            "- Large Grove pages now open on tablets.",
            1,
        ),
        ("docs/orca.md", "Call [\"serve\", \"grove\"].", 1),
        ("docs/orca.md", "Restart slop-serve-grove.", 1),
        (
            "docs/orca.md",
            "Settings are in `/etc/slopmeister/grove.json`.",
            0,
        ),
        (
            "docs/orca.md",
            "Grove reads `/etc/slopmeister/grove.json`.",
            1,
        ),
    ] {
        let found = old_names(PAGE_SERVER, path, text, &list);
        assert_eq!(found.len(), count, "{path}: {text}");
    }
}

#[test]
fn old_name_is_found_in_every_spelling_and_place() {
    let list = keep_list(
        "[[keep]]\nname = 'a'\nreason = 'b'\ntexts = ['old/slopmeister\\b']\n\
         [[keep]]\nname = 'c'\nreason = 'd'\nfiles = '^notes$'\nfrom = '## Old'\nto = '## New'\ntexts = ['Slopmeister']\n",
    );
    for (path, text, count) in [
        ("a", "Slopmeister refuses this", 1),
        ("a", "slop-meister, SLOP_MEISTER and Slop Meister", 3),
        ("a", "old/slopmeister", 0),
        ("a", "old/slopmeister by Slopmeister", 1),
        ("assets/slopmeister-hero.webp", "", 1),
        (
            "notes",
            "Slopmeister\n## Old\nSlopmeister\n## New\nSlopmeister",
            2,
        ),
        ("notes", "## Old\nSlopmeister\n## Later\nSlopmeister", 1),
        ("other", "## Old\nSlopmeister", 1),
    ] {
        let found = old_names(PROJECT, path, text, &list);
        assert_eq!(found.len(), count, "{path}: {text}");
    }
}

#[test]
fn the_script_check_reads_our_scripts_and_not_the_imported_ones() {
    let tasks = include_str!("../../../taskfiles/check.yml");
    let task = tasks.split_once("  lint:shell:\n").unwrap().1;
    let line = task.split_once("    cmds:\n      - ").unwrap().1;
    let line = line.lines().next().unwrap();
    let sandbox = slop_testkit::api::Sandbox::new(Path::new("/usr/bin/false")).unwrap();
    let repo = sandbox.home();
    let bin = repo.join("stand-in");
    fs::create_dir(&bin).unwrap();
    // It is red for a script with the word `wrong`, as the real one is for a fault.
    let stub = "#!/bin/sh\nshift 2\n! grep -l wrong \"$@\"\n";
    slop_testkit::api::write_program(&bin.join("shellcheck"), stub, 0o700);
    let run = |command: &str| {
        let mut cmd = Command::new("sh");
        cmd.current_dir(repo).args(["-c", command]);
        cmd.env("PATH", format!("{}:/usr/bin:/bin", bin.display()));
        cmd.output().unwrap()
    };
    assert!(run("git init -q").status.success());
    for (file, green) in [
        ("good.sh", true),
        ("orca/config/start.sh", true),
        ("orca-own/start.sh", false),
        ("tools/orca/start.sh", false),
        ("start.sh", false),
    ] {
        let path = repo.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, if file == "good.sh" { "right" } else { "wrong" }).unwrap();
        assert!(run(&format!("git add {file}")).status.success());
        let out = run(line);
        assert_eq!(out.status.success(), green, "{file} {out:?}");
        if !green {
            assert!(
                String::from_utf8_lossy(&out.stdout).contains(file),
                "{out:?}"
            );
            assert!(run(&format!("git rm -qf {file}")).status.success());
        }
    }
}
