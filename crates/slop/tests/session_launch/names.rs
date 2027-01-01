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

/// Only a terminal of Ikarus gets the names that the commands of the app have there.
#[test]
fn a_worker_knows_the_commands_of_the_app_that_it_starts_in() {
    let orca = "Bash(/usr/bin/orca-ide orchestration check *)";
    let [_, ikarus] = slop_core::api::app::all() else {
        panic!("two apps")
    };
    let bin = Path::new(ikarus.program()).parent().unwrap();
    // A server has its program anywhere, so its data folder names it. Each test home has its own one.
    let data = ikarus.data(Path::new("/"));
    let folder = Path::new(if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".config"
    })
    .join(data.file_name().unwrap());
    let cases = [
        ("slopmeister-plain", "ORCA_CLI_BIN_DIR", None, false),
        (
            "slopmeister-orca",
            "ORCA_CLI_BIN_DIR",
            Some(Path::new("/usr/bin")),
            false,
        ),
        ("slopmeister-ikarus", "ORCA_CLI_BIN_DIR", Some(bin), true),
        (
            "slopmeister-server",
            "ORCA_USER_DATA_PATH",
            Some(&*folder),
            true,
        ),
    ];
    let check = |(name, variable, dir, new): (&str, &'static str, Option<&Path>, bool)| {
        let mut t = World::new(name);
        if let Some(dir) = dir {
            // A whole path stays as it is.
            let dir = t.home.join(dir);
            t.env.insert(variable, path(&dir).into());
        }
        if variable == "ORCA_USER_DATA_PATH" {
            t.env.insert("ORCA_CLI_BIN_DIR", "/srv/server/bin".into());
        }
        let reply = start(&mut t, name, &[]);
        assert_eq!(reply["ok"], true, "{name} {reply}");
        let access = read(t.ws.join(".claude/access-settings.json"));
        let allowed = access["permissions"]["allow"].as_array().unwrap();
        assert!(allowed.contains(&json!(orca)), "{name}");
        let codex = text(t.ws.join(".codex/rules/permissions.rules"));
        let judge = access["autoMode"]["soft_deny"].to_string();
        for command in [
            "ikarus orchestration check",
            "ikarus app orchestration check",
            "ikarus mail check",
        ] {
            let rule = json!(format!("Bash({command} *)"));
            assert_eq!(allowed.contains(&rule), new, "{name} {command}");
            let words = json!(command.split(' ').collect::<Vec<_>>());
            let rule = format!("pattern={words}, decision=\"allow\"")
                .replace(',', ", ")
                .replace(",  ", ", ");
            assert_eq!(codex.contains(&rule), new, "{name} {rule}");
        }
        assert_eq!(judge.contains("ikarus terminal send"), new, "{name}");
        assert_eq!(codex.contains("ikarus\", \"app\""), new, "{name}");
        // A guarded command is known by the path of the pinned program too.
        let names = judge.split(", ");
        let pinned =
            names.filter(|n| n.contains("/releases/") && n.ends_with("slop terminal send"));
        assert_eq!(pinned.count() == 1, new, "{name}");
        fs::remove_file(t.state.join("live")).unwrap();
    };
    std::thread::scope(|scope| {
        let check = &check;
        for case in cases {
            scope.spawn(move || check(case));
        }
    });
}

/// On a Mac the program sees the link that started it, here the file itself has that place.
#[test]
fn the_guards_work_under_each_name_of_the_installed_program() {
    let t = World::new("slopmeister-guard-names");
    let home = t.root.join("installed");
    let [orca, ikarus] = slop_core::api::app::all() else {
        panic!("two apps")
    };
    let rules =
        slop_policy::api::render(slop_policy::api::Tool::Agy, slop_policy::rules::SOURCE).unwrap();
    let settings = home.join(slop_policy::hooks::AGY_SETTINGS);
    put(&settings, rules);
    fs::set_permissions(&settings, fs::Permissions::from_mode(0o600)).unwrap();
    let release = home.join(".local/share/slop/releases/x/slop");
    let folder = home.join(".local/bin");
    for file in [&release, &folder.join("slop"), &folder.join("ikarus")] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_slop"), file).unwrap();
    }
    let ask = |program: &Path, app: &slop_core::api::app::App, command: &str| {
        let event =
            json!({"cwd":home,"toolCall":{"name":"run_command","args":{"CommandLine":command}}});
        let mut child = Command::new(program)
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .env(
                "ORCA_CLI_BIN_DIR",
                Path::new(app.program()).parent().unwrap(),
            )
            .args(["hook", "agy-guard"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(event.to_string().as_bytes()).unwrap();
        drop(input);
        let out = child.wait_with_output().unwrap();
        let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
        answer["decision"] == "allow"
    };
    for program in [&release, &folder.join("slop"), &folder.join("ikarus")] {
        for app in [orca, ikarus] {
            assert!(
                ask(program, app, "echo hello"),
                "{} {}",
                program.display(),
                app.name
            );
        }
        for name in ["slop", "ikarus"] {
            for file in [folder.join(name), program.with_file_name(name)] {
                let command = format!("{} terminal send --text x", file.display());
                assert!(
                    !ask(program, ikarus, &command),
                    "{} {command}",
                    program.display()
                );
            }
        }
    }
}
