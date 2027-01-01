use super::*;
use std::{
    collections::BTreeSet,
    os::unix::fs::{PermissionsExt, symlink},
    panic::{AssertUnwindSafe, catch_unwind},
};

fn executable(file: &Path) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    slop_testkit::api::write_program(file, "#!/bin/sh\necho \"$1\"\n", 0o700);
}

#[test]
fn primary_calendar_and_runtime_pause() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap().join("a & b");
    for (name, day, date) in [
        ("weekly", 1, "Mon *-*-* 08:00:00"),
        ("starlog", 0, "Sun *-*-* 20:30:00"),
    ] {
        let unit = WORKSTATION
            .iter()
            .find(|u| u.args == ["node", "schedule", name])
            .unwrap();
        let linux = systemd(unit);
        assert!(linux[1].1.contains(date));
        assert!(linux[0].1.contains(&format!("node schedule {name}")));
        let xml = plist(unit, home.to_str().unwrap());
        assert!(xml.contains(&format!("<key>Weekday</key><integer>{day}</integer>")));
        assert!(xml.contains("a &amp; b/.local/bin"));
        let time = if day == 1 { (8, 0) } else { (20, 30) };
        assert!(xml.contains(&format!(
            "<key>Hour</key><integer>{}</integer><key>Minute</key><integer>{}</integer>",
            time.0, time.1
        )));
        assert!(xml.contains(&format!("<string>schedule</string><string>{name}</string>")));
        let run = || schedule::prepare(&home, name).unwrap();
        assert!(run().is_none());
        let cfg = home.join(".config/slopmeister");
        std::fs::create_dir_all(&cfg).unwrap();
        let file = cfg.join(format!("{name}.json"));
        std::fs::write(
            &file,
            r#"{"plot":"example","repository":"~/","checkout":"~/"}"#,
        )
        .unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(schedule::prepare(&home, name).is_err());
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        let command = run().unwrap();
        assert_eq!(command.get_current_dir().unwrap(), home);
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args[0], "launch");
        assert_eq!(args[1], home);
        assert!(
            args[3]
                .to_str()
                .unwrap()
                .starts_with(&format!("example-{name}-"))
        );
        let planet = home.join(".config/ikarus/overlay/plots/example");
        crate::install::parents(&planet, true).unwrap();
        let text = "[plot]\nbase = \"freeform\"\ndisplay-name = \"The Example\"\n";
        std::fs::write(planet.join("plot.toml"), text).unwrap();
        let named = run().unwrap();
        let task = named.get_args().nth(3).unwrap().to_str().unwrap();
        assert!(task.starts_with(&format!("the-example-{name}-")), "{task}");
        std::fs::remove_dir_all(home.join(".config/ikarus")).unwrap();
        if name == "weekly" {
            assert_eq!(args[4..], ["--weekly-update", "--tool", "claude"]);
        } else {
            assert_eq!(args.len(), 4);
        }
        for folder in [cfg, home.join(".config/ikarus")] {
            std::fs::create_dir_all(&folder).unwrap();
            let marker = folder.join(format!("{name}-paused"));
            std::fs::write(&marker, "").unwrap();
            assert!(run().is_none());
            std::fs::remove_file(&marker).unwrap();
            symlink("missing", &marker).unwrap();
            assert!(run().is_none());
            std::fs::remove_file(marker).unwrap();
            assert!(run().is_some());
        }
        for bad in [
            r#"{"plot":"-bad","repository":"~/","checkout":"~/"}"#,
            r#"{"plot":"valid","checkout":"~/","repository":"relative"}"#,
            r#"{"plot":"valid","repository":"~/","checkout":"~/","extra":1}"#,
            &" ".repeat(8193),
        ] {
            std::fs::write(&file, bad).unwrap();
            assert!(schedule::prepare(&home, name).is_err());
        }
        std::fs::remove_file(&file).unwrap();
        symlink("missing", &file).unwrap();
        assert!(schedule::prepare(&home, name).is_err());
        assert!(schedule::prepare(&home, "../job").is_err());
    }
}

const CELLAR: Unit = Unit {
    name: "ikarus-mainframe",
    args: &["cellar", "sweep", "--kind", "scheduled"],
    part: hosts::Part::AgentHosts,
    feature: "core",
    account: Account::Agent,
    schedule: Schedule::Daily(&[8, 20]),
};

#[test]
fn mac_cellar_is_verify_only() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let base = home.join("Library/LaunchAgents");
    std::fs::create_dir_all(&base).unwrap();
    let file = base.join("local.vault-commit.plist");
    let text = plist(&CELLAR, home.to_str().unwrap());
    assert!(text.contains("VaultCommit.app") && !text.contains("ikarus-mainframe"));
    std::fs::write(&file, &text).unwrap();
    let helper = home.join(".vault-git/bin/vault-commit.sh");
    let app = home.join(".vault-git/VaultCommit.app/Contents/MacOS/applet");
    let check = || {
        inspect::plan(&home, &[&CELLAR], true, true, true)
            .err()
            .unwrap()
            .to_string()
    };
    let missing = check();
    assert!(missing.contains("applet") && missing.contains("vault-commit.sh"));
    for subdir in [
        ".vault-git",
        ".vault-git/bin",
        ".vault-git/VaultCommit.app",
        ".vault-git/VaultCommit.app/Contents",
        ".vault-git/VaultCommit.app/Contents/MacOS",
    ] {
        let dir = home.join(subdir);
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    executable(&app);
    executable(&helper);
    let script = include_str!("../../../../assets/plots/vault/bin/vault-commit.sh");
    std::fs::write(&helper, script.replace("cellar", "mainframe")).unwrap();
    assert!(check().contains("drifted helper"));
    std::fs::write(&helper, script).unwrap();
    assert!(inspect::plan(&home, &[&CELLAR], true, true, true).is_ok());
    let jobs = inspect::plan(&home, &[&CELLAR], true, false, false).unwrap();
    apply(&home, &jobs, true, |_, args| match args {
        ["print", label] if label.ends_with("/slop-cellar") => Ok(113),
        ["print", label] if label.ends_with("/local.vault-commit") => Ok(0),
        _ => panic!("unexpected applet change {args:?}"),
    })
    .unwrap();
    assert_eq!(std::fs::read_dir(&base).unwrap().count(), 1);
    std::fs::remove_file(&app).unwrap();
    symlink(&helper, &app).unwrap();
    assert!(check().contains("applet"));
    std::fs::write(&helper, format!("echo unsafe\n{script}")).unwrap();
    assert!(check().contains("vault-commit.sh"));
    std::fs::write(&helper, script).unwrap();
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o666)).unwrap();
    assert!(check().contains("vault-commit.sh"));
    std::fs::write(base.join("slop-cellar.plist"), "old").unwrap();
    std::fs::write(&file, "wrong").unwrap();
    let errors = check();
    assert!(errors.contains("duplicate") && errors.contains("drift"));
    assert!(inspect::plan(&home, &[&CELLAR], true, false, true).is_err());
    assert_eq!(std::fs::read_to_string(file).unwrap(), "wrong");
    assert_eq!(std::fs::read_to_string(helper).unwrap(), script);
}

#[test]
fn launchd_log_paths() {
    for unit in WORKSTATION {
        let xml = plist(unit, "/Users/a & <b>");
        for (key, suffix) in [("StandardOutPath", "out"), ("StandardErrorPath", "err")] {
            let expected = format!(
                "<key>{key}</key><string>/Users/a &amp; &lt;b&gt;/Library/Logs/{}.{suffix}</string>",
                unit.name
            );
            assert!(xml.contains(&expected), "{expected}");
        }
    }
}

#[test]
fn apply_only_changes_affected_jobs() {
    for mac in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap().join("a & <b>");
        let units = WORKSTATION.iter().collect::<Vec<_>>();
        let plan = || inspect::plan(&home, &units, mac, false, false).unwrap();
        let err = apply(&home, &plan(), mac, |_, _| Ok(0)).unwrap_err();
        assert!(err.to_string().contains("duplicate loaded schedule"));
        assert!(!home.join("Library").exists() && !home.join(".config").exists());
        let mut starts = 0;
        apply(&home, &plan(), mac, |_, args| match args {
            ["print", _] => Ok(113),
            ["--user", "is-active", _] => Ok(4),
            ["bootstrap", ..] | ["--user", "restart", _] => {
                starts += 1;
                Ok(0)
            }
            ["--user", "daemon-reload"] | ["--user", "enable", _] => Ok(0),
            _ => panic!("{args:?}"),
        })
        .unwrap();
        assert_eq!(starts, 3);
        inspect::plan(&home, &units, mac, true, false).unwrap();
        apply(&home, &plan(), mac, |_, args| match args {
            ["print", label] if label.contains("/local.") || label.contains("/slop-") => Ok(113),
            ["--user", "is-active", name] if name.starts_with("slop") => Ok(4),
            ["print", _] | ["--user", "is-enabled" | "is-active", _] => Ok(0),
            _ => panic!("unexpected mutation {args:?}"),
        })
        .unwrap();
        let stale = inspect::plan(&home, &[units[0], units[0]], mac, true, true)
            .err()
            .unwrap()
            .to_string();
        assert!(
            stale.contains("duplicate unit declaration")
                && stale.contains("ikarus-weekly")
                && stale.contains("ikarus-starlog")
        );
        if mac {
            for unit in &units {
                let path = home.join(format!("Library/LaunchAgents/{}.plist", unit.name));
                let xml = std::fs::read_to_string(&path).unwrap();
                assert_eq!(xml, plist(unit, home.to_str().unwrap()));
                std::fs::write(&path, xml.replace(".err</string>", ".out</string>")).unwrap();
                let error = inspect::plan(&home, &units, true, true, false)
                    .err()
                    .unwrap();
                assert!(
                    error
                        .to_string()
                        .contains(&format!("{}.plist: unit drift", unit.name))
                );
                std::fs::write(path, xml).unwrap();
            }
        } else {
            std::fs::write(
                home.join(".config/systemd/user/ikarus-meter.service"),
                "changed",
            )
            .unwrap();
            let jobs = plan();
            assert_eq!(jobs[0].changes.len(), 1);
            let mut restarted = vec![];
            apply(&home, &jobs, false, |_, args| match args {
                ["--user", "is-active", name] if name.starts_with("slop") => Ok(4),
                ["--user", "restart", name] => {
                    restarted.push(name.to_string());
                    Ok(0)
                }
                _ => Ok(0),
            })
            .unwrap();
            assert_eq!(restarted, ["ikarus-meter.timer"]);
        }
    }
}

#[test]
fn failed_activation_keeps_changes_visible_for_retry() {
    for mac in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let units = [&WORKSTATION[0]];
        let plan = || inspect::plan(&home, &units, mac, false, false).unwrap();
        let first = &plan()[0].changes[0].path;
        std::fs::create_dir_all(first.parent().unwrap()).unwrap();
        std::fs::write(first, "old schedule").unwrap();
        let err = apply(&home, &plan(), mac, |_, args| match args {
            ["print", label] if !label.ends_with("/ikarus-meter") => Ok(113),
            ["--user", "is-active", name] if name.starts_with("slop") => Ok(4),
            ["print", _] => Ok(0),
            ["bootout", _] | ["--user", "daemon-reload"] => Ok(1),
            _ => panic!("{args:?}"),
        })
        .unwrap_err();
        assert!(err.to_string().contains("service control failed"));
        assert_eq!(std::fs::read_to_string(first).unwrap(), "old schedule");
        assert!(inspect::plan(&home, &units, mac, true, false).is_err());
        let retry = plan();
        assert_eq!(retry[0].changes.len(), if mac { 1 } else { 2 });
        let mut loaded = false;
        apply(&home, &retry, mac, |_, args| match args {
            ["print", _] => Ok(113),
            ["--user", "is-active", name] if name.starts_with("slop") => Ok(4),
            ["bootstrap", ..] | ["--user", "restart", _] => {
                loaded = true;
                Ok(0)
            }
            ["--user", "daemon-reload"] | ["--user", "enable", _] => Ok(0),
            _ => panic!("{args:?}"),
        })
        .unwrap();
        assert!(loaded);
        inspect::plan(&home, &units, mac, true, false).unwrap();
    }
}

#[test]
fn every_job_and_its_log_has_a_new_name() {
    for unit in WORKSTATION {
        let xml = plist(unit, "/Users/demo");
        let text = systemd(unit).into_iter().map(|(name, text)| name + &text);
        let all = format!("{xml}{}", text.collect::<String>())
            .replace(".local/share/slop/current/slop", "");
        assert!(!all.contains("slop") && !all.contains("glean"), "{all}");
        for end in ["out", "err"] {
            assert!(xml.contains(&format!("/Library/Logs/{}.{end}<", unit.name)));
        }
    }
    let names = WORKSTATION.iter().map(|u| u.name).collect::<Vec<_>>();
    assert_eq!(names, ["ikarus-meter", "ikarus-weekly", "ikarus-starlog"]);
    let old = names.into_iter().map(former_name).collect::<Vec<_>>();
    assert_eq!(old, ["slop-meter", "slop-weekly", "slop-glean"]);
}

const COLLECT: Unit = Unit {
    name: "ikarus-collect",
    args: &["collect", "--continuous"],
    part: hosts::Part::Ikarus,
    feature: "serve",
    account: Account::Agent,
    schedule: Schedule::Continuous,
};

/// Knows which jobs are loaded, like launchd and systemd, and refuses the call with the number `broken` or stops the program there.
struct Services {
    base: PathBuf,
    loaded: BTreeSet<String>,
    calls: usize,
    broken: usize,
    kill: bool,
    changed: bool,
    dead: Option<&'static str>,
}

impl Services {
    fn call(&mut self, args: &[&str]) -> i32 {
        self.calls += 1;
        if self.calls == self.broken {
            assert!(!self.kill, "stopped here");
            return 1;
        }
        let args = args.strip_prefix(&["--user"]).unwrap_or(args);
        let name = args.last().unwrap().rsplit('/').next().unwrap();
        let name = name.trim_end_matches(".plist").to_owned();
        let query = matches!(args[0], "print" | "is-active" | "is-enabled");
        self.changed |= !query;
        let there = self.loaded.contains(&name);
        let file = self.base.join(&name).exists();
        match args[0] {
            "print" if !there => return 113,
            "is-active" if !there => return 3,
            "is-enabled" | "enable" | "disable" if !file => return 1,
            "reset-failed" => return 1,
            "bootout" if !there => return 3,
            "stop" if !there && !file => return 5,
            "bootout" | "stop" => drop(self.loaded.remove(&name)),
            "bootstrap" | "restart" | "start" if self.dead == Some(name.as_str()) => (),
            "bootstrap" | "restart" | "start" => drop(self.loaded.insert(name)),
            _ => (),
        }
        0
    }
}

/// A home of the time before Ikarus with its loaded jobs.
fn old_home(home: &Path, units: &[&Unit], mac: bool) -> Services {
    let base = home.join(if mac {
        "Library/LaunchAgents"
    } else {
        ".config/systemd/user"
    });
    let mut loaded = BTreeSet::new();
    for unit in units {
        let old = former_name(unit.name);
        let kind = match (mac, unit.schedule) {
            (true, _) => "",
            (_, Schedule::Continuous) => ".service",
            _ => ".timer",
        };
        loaded.insert(format!("{old}{kind}"));
        for file in inspect::files(&old, mac) {
            if file.ends_with(".timer") && kind == ".service"
                || file.starts_with("default") && kind == ".timer"
            {
                continue;
            }
            let path = base.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "old").unwrap();
        }
    }
    Services {
        base,
        loaded,
        calls: 0,
        broken: 0,
        kill: false,
        changed: false,
        dead: None,
    }
}

#[test]
fn a_change_of_names_that_stops_anywhere_is_finished_by_the_next_run() {
    let units = [&WORKSTATION[2], &COLLECT];
    for (mac, kill) in [(false, false), (false, true), (true, false), (true, true)] {
        for broken in 1.. {
            let dir = tempfile::tempdir().unwrap();
            let home = dir.path().canonicalize().unwrap();
            let mut services = old_home(&home, &units, mac);
            let run = |services: &mut Services| {
                let jobs = inspect::plan(&home, &units, mac, false, false).unwrap();
                apply(&home, &jobs, mac, |_, args| Ok(services.call(args)))
            };
            (services.broken, services.kill) = (broken, kill);
            let first = catch_unwind(AssertUnwindSafe(|| run(&mut services)));
            let reached = services.calls >= broken;
            services.broken = 0;
            for unit in units {
                let old = former_name(unit.name);
                let has = |name: &str| {
                    let names = [
                        name.into(),
                        format!("{name}.timer"),
                        format!("{name}.service"),
                    ];
                    names.iter().any(|name| services.loaded.contains(name))
                };
                // Only a service waits for the next run, and only when nothing could start it again.
                assert!(
                    has(unit.name) || has(&old) || kill && unit.name == COLLECT.name,
                    "{} at {broken}: {first:?}",
                    unit.name
                );
                // A new job without its file would run beside the old one, and nothing would name it.
                let file = inspect::files(unit.name, mac)
                    .iter()
                    .any(|file| services.base.join(file).exists());
                assert!(!has(unit.name) || file, "{} at {broken}", unit.name);
                let check = inspect::plan(&home, &units, mac, true, false).err();
                assert!(
                    !has(&old) || check.unwrap().to_string().contains(&old),
                    "{old} at {broken}"
                );
            }
            finished(&home, &units, &mut services, mac);
            if !reached {
                first.unwrap().unwrap();
                assert!(broken > 10);
                break;
            }
        }
    }
}

/// One more run leaves only new jobs and a clean check. The run after it changes nothing.
fn finished(home: &Path, units: &[&Unit], services: &mut Services, mac: bool) {
    let run = |services: &mut Services| {
        let jobs = inspect::plan(home, units, mac, false, false).unwrap();
        apply(home, &jobs, mac, |_, args| Ok(services.call(args))).unwrap();
    };
    run(services);
    inspect::plan(home, units, mac, true, false).unwrap();
    assert_eq!(services.loaded.len(), units.len(), "{:?}", services.loaded);
    assert!(services.loaded.iter().all(|job| job.starts_with("ikarus-")));
    for unit in units {
        for file in inspect::files(&former_name(unit.name), mac) {
            assert!(!inspect::present(&services.base.join(&file)), "{file}");
        }
    }
    services.changed = false;
    run(services);
    assert!(!services.changed);
}

#[test]
fn a_change_of_names_that_stops_between_two_files_is_finished_by_the_next_run() {
    for unit in [&WORKSTATION[2], &COLLECT] {
        for mac in [false, true] {
            for gone in 0..=inspect::files("any", mac).len() {
                let dir = tempfile::tempdir().unwrap();
                let home = dir.path().canonicalize().unwrap();
                let mut services = old_home(&home, &[unit], mac);
                services.loaded.clear();
                for file in &inspect::files(&former_name(unit.name), mac)[..gone] {
                    let _ = std::fs::remove_file(services.base.join(file));
                }
                finished(&home, &[unit], &mut services, mac);
            }
        }
    }
}

#[test]
fn an_old_job_stays_when_the_new_one_does_not_load() {
    for (mac, unit, new) in [
        (false, &WORKSTATION[2], "ikarus-starlog.timer"),
        (true, &WORKSTATION[2], "ikarus-starlog"),
        (false, &COLLECT, "ikarus-collect.service"),
        (true, &COLLECT, "ikarus-collect"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let mut services = old_home(&home, &[unit], mac);
        let before = services.loaded.clone();
        services.dead = Some(new);
        let jobs = inspect::plan(&home, &[unit], mac, false, false).unwrap();
        let error = apply(&home, &jobs, mac, |_, args| Ok(services.call(args))).unwrap_err();
        assert!(error.to_string().contains("did not start"), "{error}");
        assert_eq!(services.loaded, before);
        let old = former_name(unit.name);
        for file in inspect::files(&old, mac) {
            let kept = services.base.join(&file).exists();
            let part = file.starts_with("default") || file.ends_with(".timer");
            assert!(kept || part, "{file}");
        }
    }
}

#[test]
fn own_settings_and_a_mask_of_an_old_unit_stop_the_change() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let units = [&WORKSTATION[1]];
    let services = old_home(&home, &units, false);
    let refused = || {
        let plan = inspect::plan(&home, &units, false, false, false);
        plan.err().map(|e| e.to_string())
    };
    assert_eq!(refused(), None);
    let own = services.base.join("slop-weekly.service.d");
    std::fs::create_dir(&own).unwrap();
    assert!(refused().unwrap().contains("ikarus-weekly.service.d"));
    std::fs::remove_dir(own).unwrap();
    let timer = services.base.join("slop-weekly.timer");
    std::fs::remove_file(&timer).unwrap();
    symlink("/dev/null", &timer).unwrap();
    assert!(refused().unwrap().contains("systemctl mask"));
}

#[test]
fn an_old_job_that_is_switched_off_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    for mac in [false, true] {
        let named = || inspect::switched_off(&home, [&WORKSTATION[1]].into_iter(), mac).join(" ");
        assert_eq!(named(), "");
        old_home(&home, &[&WORKSTATION[1]], mac);
        let named = named();
        assert!(named.contains("slop-weekly.") && named.contains("switched off here"));
    }
}

#[test]
fn a_recap_set_up_under_the_old_name_keeps_its_settings_and_its_pause() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let folders = [".config/ikarus", ".config/slopmeister"].map(|f| home.join(f));
    let plot = |name: &str| {
        let command = schedule::prepare(&home, name).unwrap()?;
        Some(
            command
                .get_args()
                .nth(3)
                .unwrap()
                .to_owned()
                .into_string()
                .unwrap(),
        )
    };
    // The last file is the first choice.
    for (n, (folder, file)) in [(1, "glean"), (1, "starlog"), (0, "glean"), (0, "starlog")]
        .into_iter()
        .enumerate()
    {
        std::fs::create_dir_all(&folders[folder]).unwrap();
        let path = folders[folder].join(format!("{file}.json"));
        let text = format!(r#"{{"plot":"example{n}","repository":"~/","checkout":"~/"}}"#);
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let session = plot("starlog").unwrap();
        assert!(
            session.starts_with(&format!("example{n}-starlog-")),
            "{session}"
        );
        // The same session name keeps the old and the new timer from starting two workers.
        assert_eq!(plot("glean").unwrap(), session);
    }
    for folder in folders {
        for name in ["starlog", "glean"] {
            let marker = folder.join(format!("{name}-paused"));
            std::fs::write(&marker, "").unwrap();
            assert!(plot("starlog").is_none() && plot("glean").is_none());
            std::fs::remove_file(marker).unwrap();
        }
    }
}

#[test]
fn timers_belong_to_the_home_of_the_login() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap().join("a b");
    std::fs::create_dir(&home).unwrap();
    let ready = |line: &str| matches!(owner(&home, line), Session::Ready);
    assert!(ready(&format!("LANG=C\nHOME={}\n", home.display())));
    assert!(ready(&format!("HOME=$'{}'\n", home.display())));
    assert!(!ready(&format!("HOME={}\n", dir.path().display())));
    assert!(!ready("LANG=C\n"));
}

#[test]
fn only_a_new_timer_waits_for_what_it_needs() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let wait = |unit: &Unit, orca| waits(&home, unit, || orca).unwrap();
    let [meter, weekly, starlog] = WORKSTATION else {
        panic!("three jobs")
    };
    assert!(wait(meter, false).is_some() && wait(meter, true).is_none());
    assert!(wait(weekly, true).unwrap().contains("weekly.json"));
    let units = home.join(".config/systemd/user");
    std::fs::create_dir_all(&units).unwrap();
    // One has its new name, one its old name, and both stay as they are.
    std::fs::write(units.join("ikarus-meter.timer"), "").unwrap();
    std::fs::write(units.join("slop-weekly.timer"), "").unwrap();
    assert!(wait(meter, false).is_none() && wait(weekly, false).is_none());
    assert!(wait(starlog, true).is_some());
    std::fs::create_dir_all(home.join(".config/ikarus")).unwrap();
    std::fs::write(home.join(".config/ikarus/starlog.json"), "{}").unwrap();
    assert!(wait(starlog, true).is_none());
}

#[test]
fn a_timer_that_a_person_changed_is_told_from_an_old_one() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let dir = home.join(".config/systemd/user");
    for unit in WORKSTATION {
        assert!(edited(&home, unit).unwrap().is_empty(), "{}", unit.name);
        let old = former_name(unit.name);
        for (name, text) in systemd(unit) {
            // The files of 1.1.0 and 1.2.0.
            let text = text
                .replace("KillMode=process\n", "")
                .replace("schedule starlog", "schedule glean");
            let path = dir.join(name.replacen(unit.name, &old, 1));
            install::atomic(&path, text.as_bytes(), None).unwrap();
        }
        assert!(edited(&home, unit).unwrap().is_empty(), "{old}");
        let timer = format!("{old}.timer");
        let own = std::fs::read_to_string(dir.join(&timer)).unwrap() + "RandomizedDelaySec=60\n";
        std::fs::write(dir.join(&timer), own).unwrap();
        assert_eq!(edited(&home, unit).unwrap(), [timer]);
    }
}

#[test]
fn a_job_that_a_person_switched_off_stays_off() {
    let all: Vec<_> = WORKSTATION.iter().chain([&COLLECT]).collect();
    // The home is new, comes from a release with the old names, or has the files of today.
    for (old, killed) in [(false, true), (false, false), (true, false)] {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let mut services = old_home(&home, if old { &all } else { &[] }, false);
        let plan = || {
            let mut jobs = inspect::plan(&home, &all, false, false, false).unwrap();
            for job in &mut jobs {
                job.off = job.is_off(&home);
            }
            jobs
        };
        let link = |target: &str| {
            let kind = if target.ends_with(".timer") {
                "timers"
            } else {
                "default"
            };
            home.join(format!("{}/{kind}.target.wants/{target}", inspect::USER))
        };
        assert!(plan().iter().all(|job| !job.off));
        if killed {
            // A run that stops right after the link is finished by the next one.
            for job in plan() {
                assert!(job.link_first(&home).unwrap().is_some());
                assert!(job.link_first(&home).unwrap().is_none());
            }
            assert!(plan().iter().all(|job| !job.off && !job.changes.is_empty()));
        }
        if old {
            for file in all
                .iter()
                .flat_map(|unit| inspect::files(&former_name(unit.name), false))
            {
                if file.contains(".wants/") {
                    let _ = std::fs::remove_file(home.join(inspect::USER).join(file));
                }
            }
            services.loaded.clear();
            assert!(plan().iter().all(|job| job.off));
        }
        apply(&home, &plan(), false, |_, args| Ok(services.call(args))).unwrap();
        if !old {
            for job in plan() {
                let file = home.join(inspect::USER).join(&job.target);
                assert_eq!(std::fs::read_link(link(&job.target)).unwrap(), file);
                assert!(!job.off && job.changes.is_empty());
                // Like systemctl disable --now.
                std::fs::remove_file(link(&job.target)).unwrap();
                // A newer release brings other files.
                std::fs::write(file, "older").unwrap();
            }
            services.loaded.clear();
            assert!(plan().iter().all(|job| job.off && !job.changes.is_empty()));
            apply(&home, &plan(), false, |_, args| Ok(services.call(args))).unwrap();
        }
        // The files are of today, the old names are gone, and nothing starts again.
        for job in plan() {
            assert!(job.off && job.changes.is_empty() && !inspect::present(&link(&job.target)));
            assert!(
                !job.former
                    .unwrap()
                    .files(false)
                    .iter()
                    .any(|f| inspect::present(f))
            );
        }
        assert!(services.loaded.is_empty(), "{:?}", services.loaded);
    }
}

#[test]
fn a_new_job_that_does_not_start_leaves_no_link() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let jobs = inspect::plan(&home, &[&WORKSTATION[0]], false, false, false).unwrap();
    let refuse = |_: &str, args: &[&str]| Ok(i32::from(args.contains(&"daemon-reload")));
    apply(&home, &jobs, false, |program, args| match args {
        ["--user", "is-active", _] => Ok(4),
        _ => refuse(program, args),
    })
    .unwrap_err();
    let mut left = inspect::files("ikarus-meter", false).into_iter();
    assert!(!left.any(|file| inspect::present(&home.join(inspect::USER).join(file))));
}

#[test]
fn the_switch_takes_only_untouched_timers_of_the_notes_away() {
    let base = |home: &Path| home.join(inspect::USER);
    let left = |home: &Path| {
        let mut files = inspect::files(CELLAR.name, false);
        files.extend(inspect::files(&former_name(CELLAR.name), false));
        files.retain(|f| inspect::present(&base(home).join(f)));
        files
    };
    let link = "timers.target.wants/ikarus-mainframe.timer";
    let timer = "ikarus-mainframe.timer";
    let installed = || {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let mut services = old_home(&home, &[], false);
        let jobs = inspect::plan(&home, &[&CELLAR], false, false, false).unwrap();
        apply(&home, &jobs, false, |_, args| Ok(services.call(args))).unwrap();
        assert!(left(&home).contains(&link.to_owned()) && services.loaded.contains(timer));
        (dir, home, services)
    };
    let off = |home: &Path, services: &mut Services| {
        let idle = Idle::find(home, &[&CELLAR]).unwrap();
        idle.withdraw(|_, args| Ok(services.call(args))).unwrap();
        idle.edited
    };

    let (_dir, home, mut services) = installed();
    assert!(off(&home, &mut services).is_empty());
    assert!(left(&home).is_empty() && services.loaded.is_empty());
    assert!(Idle::find(&home, &[&CELLAR]).unwrap().jobs.is_empty());

    // A run that stops between two files never leaves what looks like a person's own choice.
    let (_dir, home, _) = installed();
    let files = || {
        let mut files = Idle::find(&home, &[&CELLAR]).unwrap().jobs[0].files(false);
        files.retain(|f| inspect::present(f));
        files
    };
    for file in files().into_iter().rev() {
        let job = inspect::plan(&home, &[&CELLAR], false, false, false).unwrap();
        assert!(!job[0].is_off(&home), "before {}", file.display());
        std::fs::remove_file(file).unwrap();
    }

    let (_dir, home, mut services) = installed();
    std::fs::remove_file(base(&home).join(link)).unwrap();
    assert!(off(&home, &mut services).is_empty());
    assert!(
        left(&home).contains(&timer.to_owned()),
        "a stopped one stays"
    );

    let (_dir, home, mut services) = installed();
    let own = std::fs::read_to_string(base(&home).join(timer)).unwrap() + "RandomizedDelaySec=60\n";
    std::fs::write(base(&home).join(timer), own).unwrap();
    assert_eq!(off(&home, &mut services), [timer]);
    assert!(
        left(&home).contains(&link.to_owned()),
        "a changed one stays"
    );

    // A job from before the new names goes, too.
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let mut services = old_home(&home, &[&CELLAR], false);
    let old = former_name(CELLAR.name);
    for (name, text) in systemd(&CELLAR) {
        let name = name.replacen(CELLAR.name, &old, 1);
        std::fs::write(base(&home).join(name), text).unwrap();
    }
    assert!(services.loaded.contains("slop-cellar.timer"));
    assert!(off(&home, &mut services).is_empty());
    assert!(left(&home).is_empty() && services.loaded.is_empty());
}
