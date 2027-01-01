use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[
    Command {
        path: &["node", "units"],
        help: "Install the timers and services of this computer.",
        on: On::Any,
        flags: &[("check", 0, "Compare and change nothing")],
    },
    Command {
        path: &["node", "schedule"],
        help: "Start a weekly job, `weekly` or `starlog`. A timer calls it.",
        on: On::Any,
        flags: &[],
    },
];

use crate::{api::Module, config, install, quality::read};
use slop_core::{
    hosts,
    paths::Paths,
    process,
    units::{Account, Schedule, ServerRole, Unit},
};
use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

fn service(program: &str, args: &[&str]) -> io::Result<i32> {
    let output = process::run(
        std::process::Command::new(program).args(args),
        Duration::from_secs(5),
        65536,
    )?;
    if output.code == 124 {
        return Err(io::Error::other("service control timed out"));
    }
    Ok(output.code)
}

/// Whether the timers of this login can be set up for a home.
pub(crate) enum Session {
    Ready,
    /// systemd does not answer for this login.
    Missing,
    /// The home is not the one of this login, for example in a test.
    Foreign,
}

pub(crate) fn session(home: &Path) -> io::Result<Session> {
    let output = process::run(
        std::process::Command::new("/usr/bin/systemctl").args(["--user", "show-environment"]),
        Duration::from_secs(5),
        1024 * 1024,
    );
    Ok(match output {
        Ok(output) if output.code == 0 => owner(home, &String::from_utf8_lossy(&output.stdout)),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => Session::Missing,
    })
}

/// systemd starts the timers in its own home, so files in another home would change the jobs of the real one.
fn owner(home: &Path, environment: &str) -> Session {
    let own = environment.lines().find_map(|l| l.strip_prefix("HOME="));
    // systemd quotes a value with a space.
    let own = own.map(|s| s.trim_start_matches('$').trim_matches('\''));
    match own.map(|s| Path::new(s).canonicalize()) {
        Some(Ok(own)) if home.canonicalize().is_ok_and(|home| home == own) => Session::Ready,
        _ => Session::Foreign,
    }
}

fn success(code: i32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!("service control failed ({code})")))
    }
}

/// The name that the same unit had before the change to Ikarus.
pub(crate) fn former_name(name: &str) -> String {
    let mut rest = name.strip_prefix("ikarus-").unwrap_or(name).to_owned();
    for (new, old) in [
        ("starlog", "glean"),
        ("mainframe", "cellar"),
        ("holodeck", "grove"),
    ] {
        rest = rest.replace(new, old);
    }
    format!("slop-{rest}")
}

/// False when launchd still knows the job after the last wait.
fn unload_mac(
    job: &str,
    mut call: impl FnMut(&[&str]) -> io::Result<i32>,
    mut wait: impl FnMut(Duration),
) -> io::Result<bool> {
    success(call(&["bootout", job])?)?;
    for ms in [25, 50, 100, 200, 400, 800, 1000, 1000] {
        wait(Duration::from_millis(ms));
        match call(&["print", job])? {
            113 => return Ok(true),
            code => success(code)?,
        }
    }
    Ok(false)
}

fn reload_mac(
    label: &str,
    path: &str,
    changed: bool,
    mut call: impl FnMut(&[&str]) -> io::Result<i32>,
    wait: impl FnMut(Duration),
) -> io::Result<()> {
    let domain = format!("gui/{}", rustix::process::getuid().as_raw());
    let job = format!("{domain}/{label}");
    match call(&["print", &job])? {
        113 => return success(call(&["bootstrap", &domain, path])?),
        0 => (),
        code => return success(code),
    }
    if !changed {
        return Ok(());
    }
    if unload_mac(&job, &mut call, wait)? {
        return success(call(&["bootstrap", &domain, path])?);
    }
    Err(io::Error::other(format!(
        "launchd did not stop {label} in time. Start it again with: launchctl bootstrap {domain} {}",
        crate::update::shell_arg(Path::new(path))
    )))
}

fn validate(unit: &Unit) -> io::Result<()> {
    if !crate::render::safe_name(unit.name)
        || !unit.name.starts_with("ikarus-")
        || unit.args.is_empty()
        || !unit.args.iter().all(|arg| crate::render::safe_name(arg))
        || matches!(unit.schedule, Schedule::EverySeconds(0))
        || matches!(unit.schedule,Schedule::Daily(hours) if hours.is_empty() || hours.iter().any(|h|*h>23))
    {
        return Err(io::Error::other("invalid service declaration"));
    }
    Ok(())
}

mod render;
use render::{plist, systemd};

mod former;
mod inspect;
use former::{Former, Idle, Manager};
pub(crate) mod schedule;

fn apply(
    home: &Path,
    jobs: &[inspect::Job],
    mac: bool,
    mut call: impl FnMut(&str, &[&str]) -> io::Result<i32>,
) -> io::Result<()> {
    // Removing a file does not unload the old schedule.
    let mut duplicates = vec![];
    for name in jobs.iter().filter_map(|j| j.conflict) {
        let manager = Manager { mac, user: true };
        if manager.loaded(name, &format!("{name}.timer"), &mut call)? {
            duplicates.push(format!("{name}: duplicate loaded schedule"));
        }
    }
    if !duplicates.is_empty() {
        return Err(io::Error::other(duplicates.join("\n")));
    }
    for job in jobs {
        let manager = Manager {
            mac,
            user: job.user,
        };
        let link = if mac || !job.user || job.off {
            None
        } else {
            job.link_first(home)?
        };
        for change in &job.changes {
            install::atomic(
                &change.path,
                change.text.as_bytes(),
                change.before.as_deref(),
            )?;
        }
        if job.off {
            if !job.changes.is_empty() {
                success(manager.ctl(&["daemon-reload"], &mut call)?)?;
            }
        } else if let Err(error) = former::start(home, job, manager, &mut call) {
            if let Some(link) = link {
                let _ = std::fs::remove_file(link);
            }
            // Otherwise a retry can mistake an old active job for the new schedule.
            for change in job.changes.iter().rev() {
                if let Err(restore) = change.restore() {
                    return Err(io::Error::other(format!(
                        "{error}, could not restore {}: {restore}",
                        change.path.display()
                    )));
                }
            }
            return Err(error);
        }
        if let Some(old) = &job.former {
            old.retire(manager, &mut call)?;
        }
    }
    Ok(())
}

fn activate(
    home: &Path,
    job: &inspect::Job,
    manager: Manager,
    call: &mut impl FnMut(&str, &[&str]) -> io::Result<i32>,
) -> io::Result<()> {
    let changed = !job.changes.is_empty();
    if manager.mac {
        let path = home.join("Library/LaunchAgents").join(&job.target);
        reload_mac(
            job.label,
            &path.to_string_lossy(),
            changed,
            |args| call("/bin/launchctl", args),
            std::thread::sleep,
        )?;
    } else {
        let mut ctl = |args: &[&str]| manager.ctl(args, call);
        let target = &job.target;
        if changed {
            success(ctl(&["daemon-reload"])?)?;
        }
        if changed || ctl(&["is-enabled", target])? != 0 {
            success(ctl(&["enable", target])?)?;
        }
        if changed {
            success(ctl(&["restart", target])?)?;
        } else if ctl(&["is-active", target])? != 0 {
            success(ctl(&["start", target])?)?;
        }
    }
    Ok(())
}

const fn weekly(name: &'static str, args: &'static [&'static str]) -> Unit {
    Unit {
        name,
        args,
        part: hosts::Part::Bots,
        feature: "core",
        account: Account::Agent,
        schedule: Schedule::Weekly,
    }
}

const WORKSTATION: &[Unit] = &[
    Unit {
        name: "ikarus-meter",
        args: &["meter", "run"],
        part: hosts::Part::AgentHosts,
        feature: "core",
        account: Account::Agent,
        schedule: Schedule::EverySeconds(120),
    },
    weekly("ikarus-weekly", &["node", "schedule", "weekly"]),
    weekly("ikarus-starlog", &["node", "schedule", "starlog"]),
];

/// Why a timer that is not there yet would only fail on this computer.
fn waits(home: &Path, unit: &Unit, orca: impl Fn() -> bool) -> io::Result<Option<String>> {
    let base = home.join(inspect::USER);
    let there = [unit.name.to_owned(), former_name(unit.name)]
        .iter()
        .flat_map(|name| inspect::files(name, false))
        .any(|file| inspect::present(&base.join(file)));
    if there {
        return Ok(None);
    }
    if unit.schedule == Schedule::Weekly {
        return Ok(schedule::missing(home, unit.args[2])?
            .map(|file| format!("its settings file {}", file.display())));
    }
    Ok((unit.name == "ikarus-meter" && !orca()).then(|| "Orca to run".into()))
}

/// Files of this job that a person changed. The texts of all releases differ only in these names and one line.
fn edited(home: &Path, unit: &Unit) -> io::Result<Vec<String>> {
    let base = home.join(inspect::USER);
    let plain = |text: &str| {
        text.replace("KillMode=process\n", "")
            .replace(" mainframe sweep", " cellar sweep")
            .replace(" schedule glean", " schedule starlog")
    };
    let mut found = vec![];
    for (name, text) in systemd(unit) {
        for name in [
            name.replacen(unit.name, &former_name(unit.name), 1),
            name.clone(),
        ] {
            match read(&base.join(&name), false) {
                Ok(data) if plain(&String::from_utf8_lossy(&data)) == plain(&text) => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                _ => found.push(name),
            }
        }
    }
    Ok(found)
}

pub(crate) fn run(modules: &[Module], check: bool) -> io::Result<String> {
    setup(modules, check, false).map(|done| format!("{} enabled units", done.count))
}

#[derive(Default)]
pub(crate) struct Done {
    pub count: usize,
    /// New timers that would only fail, each with what it waits for.
    pub waiting: Vec<String>,
    /// Files that a person changed.
    pub edited: Vec<String>,
    /// Jobs that a person switched off.
    pub off: Vec<String>,
    pub masked: Vec<String>,
    /// Changed timers of the notes that stay and do nothing, because the notes are switched off.
    pub idle: Vec<String>,
}

/// Whether the switch for the notes counts for this job.
fn notes(unit: &Unit) -> bool {
    unit.args.first() == Some(&"cellar")
}

/// Sets up the jobs. With `able` it leaves out new timers that would only fail and jobs that a person changed.
pub(crate) fn setup(modules: &[Module], check: bool, able: bool) -> io::Result<Done> {
    let home = config::home()?;
    let paths = Paths::new(&home)?;
    let cfg = config::load(&home)?;
    let mac = cfg!(target_os = "macos");
    let inventory = paths.config().join("hosts.json");
    let enabled = |feature: &str| {
        cfg.get(&format!("features.{feature}"))
            .and_then(|v| v.as_bool())
            == Some(true)
    };
    let local = |part| -> io::Result<bool> {
        let group = hosts::read(&inventory, part)?;
        Ok(!group.is_empty() && group.contains(&hosts::own(&paths.config().join("host"))?))
    };
    let agent = enabled("core") && local(hosts::Part::AgentHosts)?;
    let primary = agent && local(hosts::Part::Bots)?;
    let secondary = agent && !primary;
    let mut units = Vec::new();
    if agent {
        units.push(&WORKSTATION[0]);
        if primary {
            units.extend(&WORKSTATION[1..]);
        }
    }
    let mut unwanted = Vec::new();
    for unit in modules.iter().flat_map(|m| m.2) {
        if notes(unit) && !cfg.mainframe() {
            unwanted.push(unit);
            continue;
        }
        let server = unit.account != Account::Agent
            || !matches!(unit.part, hosts::Part::AgentHosts | hosts::Part::Bots);
        if (server && !enabled("serve"))
            || !enabled(unit.feature)
            || (mac && unit.name == "ikarus-drive-mainframe")
        {
            continue;
        }
        if local(unit.part)? {
            units.push(unit);
        }
    }
    let idle = if mac {
        Idle::default()
    } else {
        Idle::find(&home, &unwanted)?
    };
    let mut done = Done {
        idle: idle.edited.clone(),
        ..Done::default()
    };
    if able {
        let mut kept = vec![];
        for unit in units {
            let mine = edited(&home, unit)?;
            if !mine.is_empty() {
                let base = home.join(inspect::USER);
                let (masked, mine): (Vec<_>, Vec<_>) = mine.into_iter().partition(|name| {
                    std::fs::read_link(base.join(name)).is_ok_and(|to| to == Path::new("/dev/null"))
                });
                done.masked.extend(masked);
                done.edited.extend(mine);
                continue;
            }
            match waits(&home, unit, crate::doctor::orca_runs)? {
                Some(what) => done.waiting.push(format!("{} waits for {what}", unit.name)),
                None => kept.push(unit),
            }
        }
        units = kept;
    }
    let jobs = inspect::plan(&home, &units, mac, check, secondary);
    if check {
        let all = WORKSTATION.iter().chain(modules.iter().flat_map(|m| m.2));
        let off = all.filter(|unit| !units.iter().any(|on| on.name == unit.name));
        let mut errors = inspect::switched_off(&home, off, mac);
        errors.extend(idle.jobs.iter().map(|job| {
            format!(
                "{}: the mainframe is switched off, run ikarus node units",
                job.target
            )
        }));
        if !errors.is_empty() {
            errors.extend(jobs.err().map(|e| e.to_string()));
            return Err(io::Error::other(errors.join("\n")));
        }
    }
    let mut jobs = jobs?;
    for job in &mut jobs {
        job.off = able && !mac && job.user && job.is_off(&home);
    }
    if !check {
        if !mac && (jobs.iter().any(|job| job.user) || !idle.jobs.is_empty()) {
            match session(&home)? {
                Session::Ready => (),
                Session::Missing => {
                    return Err(io::Error::other(
                        "systemd does not answer for this login, sign in directly or run sudo loginctl enable-linger $USER",
                    ));
                }
                Session::Foreign => {
                    return Err(io::Error::other(format!(
                        "{} is not the home folder of this login, no timer was changed",
                        home.display()
                    )));
                }
            }
        }
        idle.withdraw(service)?;
        apply(&home, &jobs, mac, service)?;
    }
    let (off, on): (Vec<_>, Vec<_>) = jobs.into_iter().partition(|job| job.off);
    done.off = off.into_iter().map(|job| job.target).collect();
    done.count = on.len();
    Ok(done)
}

#[test]
fn a_job_that_does_not_stop_is_named_with_its_start_command() {
    let error = reload_mac("slop-demo", "/u/a b.plist", true, |_| Ok(0), |_| ())
        .unwrap_err()
        .to_string();
    let domain = format!("gui/{}", rustix::process::getuid().as_raw());
    assert!(
        error.contains("slop-demo")
            && error.contains(&format!("launchctl bootstrap {domain} '/u/a b.plist'")),
        "{error}"
    );
}

#[test]
fn bounded_reload_preserves_launchd_order() {
    let mut calls = vec![];
    let mut codes = [0, 0, 0, 0, 113, 0].into_iter();
    reload_mac(
        "slop-demo",
        "test",
        true,
        |args| {
            calls.push(args[0].to_owned());
            Ok(codes.next().unwrap())
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(
        calls,
        ["print", "bootout", "print", "print", "print", "bootstrap"]
    );
    calls.clear();
    reload_mac(
        "slop-demo",
        "test",
        false,
        |args| {
            calls.push(args[0].to_owned());
            Ok(0)
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(calls, ["print"]);
    assert!(
        reload_mac(
            "slop-demo",
            "test",
            true,
            |args| {
                assert_ne!(args[0], "bootstrap");
                Ok(0)
            },
            |_| {}
        )
        .unwrap_err()
        .to_string()
        .contains("did not stop")
    );
}

#[test]
fn supplied_timer_has_separate_service() {
    let unit = &WORKSTATION[0];
    let files = systemd(unit);
    assert!(files[0].1.contains("slop\" meter run"));
    assert!(files[0].1.contains("\nKillMode=process\n"));
    assert!(files[1].1.contains("OnUnitActiveSec=120"));
    let xml = plist(unit, "/a&b");
    assert!(xml.contains("/a&amp;b") && xml.contains("<integer>120</integer>"));
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "Run on the disposable Tart guest only"]
fn tart_twenty_reloads() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().canonicalize().unwrap().join("proof.plist");
    let label = format!("slop-proof-{}", std::process::id());
    let job = format!("gui/{}/{label}", rustix::process::getuid().as_raw());
    assert_eq!(service("launchctl", &["print", &job]).unwrap(), 113);
    let mut call = |args: &[&str]| service("launchctl", args);
    let result = (|| -> io::Result<()> {
        for n in 0..=20 {
            let duration = 30 + n / 2;
            let text = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Label</key><string>{label}</string><key>ProgramArguments</key><array><string>/bin/sleep</string><string>{duration}</string></array><key>KeepAlive</key><true/></dict></plist>"#
            );
            let before = std::fs::read(&path).ok();
            let changed = before.as_deref() != Some(text.as_bytes());
            if changed {
                install::atomic(&path, text.as_bytes(), before.as_deref())?;
            }
            assert_eq!(changed, n % 2 == 0);
            reload_mac(
                &label,
                path.to_str().unwrap(),
                changed,
                &mut call,
                std::thread::sleep,
            )?;
            success(call(&["print", &job])?)?;
        }
        Ok(())
    })();
    let cleanup = call(&["bootout", &job]);
    result.unwrap();
    success(cleanup.unwrap()).unwrap();
}

#[cfg(test)]
mod tests;
