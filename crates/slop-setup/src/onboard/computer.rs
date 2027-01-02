//! The whole set-up in one run. Each part that cannot be done names itself and the next one runs.

use super::*;
use crate::{
    doctor::{self, Step},
    units,
};
use slop_core::hosts::{self, Part};
use std::collections::BTreeMap;

const AGAIN: &str = "ikarus onboard";
/// The first line of the settings that the set-up itself wrote.
const OURS: &str = "# What is special about this computer. `host` and `hosts.json` win over this table when they exist.";

/// The set-up wrote the settings of this computer, so it may add a line there without a question.
pub(super) fn ours(paths: &Paths) -> bool {
    std::fs::read_to_string(paths.config().join("config.toml"))
        .is_ok_and(|text| text.starts_with(OURS))
}

/// Ikarus writes through no link, and without these folders nothing else can work.
fn linked(home: &Path, paths: &Paths) -> io::Result<()> {
    let folders = [paths.config(), paths.data(), paths.state()];
    let mut all = folders.iter().flat_map(|dir| dir.ancestors());
    if let Some(dir) = all.find(|dir| dir.is_symlink()) {
        let real = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
        let advice = if home.starts_with(dir) {
            let home = home.canonicalize().unwrap_or_else(|_| home.to_owned());
            format!("Set the home folder of this login to {}", home.display())
        } else {
            "Put a real folder there".into()
        };
        return Err(io::Error::other(format!(
            "{} is a link to {}. Ikarus writes only into real folders. {advice}, then run {AGAIN} again.",
            dir.display(),
            real.display()
        )));
    }
    Ok(())
}

fn own_name() -> String {
    let name = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .or_else(|| {
            doctor::probe("/bin/hostname", &[])
                .map(|out| String::from_utf8_lossy(&out).into_owned())
        })
        .unwrap_or_default();
    let name: String = name
        .trim()
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(32)
        .collect();
    match name.trim_matches('-') {
        "" => "local".into(),
        name => name.into(),
    }
}

/// Writes the file with what is special about this computer, when nothing says it yet.
fn describe(home: &Path, paths: &Paths, steps: &mut Vec<Step>) -> io::Result<String> {
    let (dir, shown) = (paths.config(), paths.config_shown());
    let known = crate::config::bots::local(home);
    // Without its own file each answer comes from the settings.
    let named = |file: &str, e: io::Error| {
        let there = dir.join(file).symlink_metadata().is_ok();
        let file = if there { file } else { "config.toml" };
        io::Error::new(e.kind(), format!("{shown}/{file}: {e}"))
    };
    let groups =
        |part| hosts::read(&dir.join("hosts.json"), part).map_err(|e| named("hosts.json", e));
    let listed = !groups(Part::AgentHosts)?.is_empty() || !groups(Part::Bots)?.is_empty();
    if let Ok(name) = &known
        && listed
    {
        return Ok(format!(
            "{name}, named in {}",
            crate::config::named_in(paths)
        ));
    }
    let name = match known {
        Ok(name) => name,
        Err(e) if e.kind() == io::ErrorKind::NotFound => own_name(),
        Err(e) => return Err(named("host", e)),
    };
    let old = home.join(".config/slopmeister/hosts.json");
    if old.exists() {
        steps.push(Step {
            text: format!(
                "Take over the computers of your older setup in {}.",
                old.display()
            ),
            how: "ikarus onboard --adopt-existing".into(),
        });
        return Ok(format!("{name}, older setup found"));
    }
    let table = format!("[computer]\nname = \"{name}\"\ngroups = [\"agent_hosts\", \"bots\"]\n");
    let (file, inventory) = (dir.join("config.toml"), dir.join("hosts.json"));
    let here = |path: &Path| path.symlink_metadata().is_ok();
    // Files that are there stay, and the groups of a computer are its owner's choice.
    let missing = if here(&inventory) && !here(&dir.join("host")) {
        Some((
            "host",
            "Write the name that hosts.json gives this computer into",
            name.clone(),
        ))
    } else if here(&inventory) {
        Some((
            "hosts.json",
            "Name this computer in the groups agent_hosts and bots of",
            name.clone(),
        ))
    } else if here(&file) || here(&dir.join("host")) {
        Some((
            "config.toml",
            "Add these lines to",
            table.trim_end().replace('\n', "\n   "),
        ))
    } else {
        None
    };
    if let Some((place, text, how)) = missing {
        steps.push(Step {
            text: format!("{text} {shown}/{place}. The timers need it."),
            how,
        });
        return Ok(format!("{name}, your files in {shown} stay as they are"));
    }
    let text = format!("{OURS}\n{table}");
    install::atomic(&file, text.as_bytes(), None)?;
    Ok(format!(
        "{name}, named in {}",
        crate::config::named_in(paths)
    ))
}

/// Turns the lines about files that stay as they are into steps.
fn kept(home: &Path, lines: &str, steps: &mut Vec<Step>) -> Vec<String> {
    let mut rest = vec![];
    let mut skipped: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let (mut edited, mut held) = (vec![], vec![]);
    for line in lines.lines() {
        if let Some(path) = line
            .strip_prefix("review merge ")
            .or_else(|| line.strip_prefix("review replacement "))
        {
            edited.push(path);
        } else if let Some(path) =
            line.strip_prefix("preserve edited file, confirm selected reset for ")
        {
            steps.push(Step {
                text: format!("~/{path} has text of yours and stays. Replace it only if you want the one of Ikarus."),
                how: format!("ikarus install --reset {path}"),
            });
        } else if let Some(path) = line.strip_prefix(install::HELD) {
            held.push(format!("~/{}", path.trim_start()));
        } else if let Some(path) = line.strip_prefix("preserve foreign ") {
            let path = path.strip_prefix("skill ").unwrap_or(path);
            steps.push(Step {
                text: format!("~/{path} is not from Ikarus and stays. Move it away if you want the one of Ikarus."),
                how: AGAIN.into(),
            });
        } else if let Some(path) =
            line.strip_prefix("preserve file with unsafe mode, first run chmod go-w on ")
        {
            steps.push(Step {
                text: format!("Others can write to ~/{path}, so it stays. Take that right away, then run {AGAIN} again."),
                how: format!("chmod go-w ~/{path}"),
            });
        } else if let Some((path, why)) =
            line.strip_prefix("skip ").and_then(|s| s.split_once(": "))
        {
            let link = home
                .join(path)
                .ancestors()
                .find(|dir| dir.starts_with(home) && dir.is_symlink())
                .and_then(|dir| dir.strip_prefix(home).ok())
                .map(|dir| format!("~/{} is a link", dir.display()));
            skipped
                .entry(link.unwrap_or_else(|| why.into()))
                .or_default()
                .push(path);
        } else if line.starts_with("On ") && line.contains(" bot create ") {
            steps.push(Step {
                text: format!("Create this bot, then run {AGAIN} again."),
                how: line.into(),
            });
        } else if line != "preserved edited files, review with install --diff" {
            rest.push(line.to_owned());
        }
    }
    if !held.is_empty() {
        let (stay, parts) = match held.len() {
            1 => ("was changed, so the file stays", "that part"),
            _ => ("was changed, so each file stays", "all these parts"),
        };
        steps.push(Step {
            text: format!("The part of Ikarus in {} {stay}. Replace {parts} only if you want the one of Ikarus.", held.join(", ")),
            how: "ikarus install".into(),
        });
    }
    if !edited.is_empty() {
        steps.push(Step {
            text: format!(
                "You or another program changed {}. Look at what Ikarus would add and take it over.",
                edited.iter().map(|path| format!("~/{path}")).collect::<Vec<_>>().join(", ")
            ),
            how: "ikarus install --diff, then the command that it prints".into(),
        });
    }
    for (why, files) in skipped {
        let link = why.ends_with(" is a link");
        steps.push(Step {
            text: format!("Not set up: ~/{}. The reason: {why}.", files.join(", ~/")),
            how: if link {
                format!("put a real folder there, then {AGAIN}")
            } else {
                format!("correct the file, then {AGAIN}")
            },
        });
    }
    rest
}

fn timers(home: &Path, modules: &[Module], steps: &mut Vec<Step>) -> io::Result<String> {
    if cfg!(target_os = "macos") {
        return Ok("on a Mac set them up with ikarus node units".into());
    }
    match units::session(home)? {
        units::Session::Foreign => {
            return Ok(format!(
                "left out, {} is not the home folder of this login",
                home.display()
            ));
        }
        units::Session::Missing => {
            steps.push(Step {
                text: format!("Let your login run timers, sign in again and run {AGAIN} again."),
                how: "sudo loginctl enable-linger \"$USER\"".into(),
            });
            return Ok("wait, systemd does not answer for this login".into());
        }
        units::Session::Ready => (),
    }
    let done = units::setup(modules, false, true)?;
    if !done.edited.is_empty() {
        steps.push(Step {
            text: format!(
                "You changed {} in ~/.config/systemd/user, so this timer stays as it is. Replace it only if you want the one of Ikarus.",
                done.edited.join(", ")
            ),
            how: "ikarus node units".into(),
        });
    }
    if !done.off.is_empty() {
        let names = done.off.join(" ");
        steps.push(Step {
            text: format!("You switched off {names}. That stays so until you switch it on."),
            how: format!("systemctl --user enable --now {names}"),
        });
    }
    if !done.masked.is_empty() {
        let names = done.masked.join(" ");
        steps.push(Step {
            text: format!("You masked {names}. That stays so until you switch it on."),
            how: format!("systemctl --user unmask {names} && {AGAIN}"),
        });
    }
    let mut text = format!("{} ready", done.count);
    if !done.idle.is_empty() {
        text.push_str(&format!(
            "\n  {} stays because you changed it, and does nothing while the notes are switched off",
            done.idle.join(", ")
        ));
    }
    for line in done.waiting {
        text.push_str(&format!("\n  {line}"));
    }
    Ok(text)
}

pub(super) fn all(
    home: &Path,
    wanted: &[&String],
    interactive: bool,
    modules: &[Module],
) -> io::Result<String> {
    let paths = Paths::new(home)?;
    linked(home, &paths)?;
    let (mut steps, mut lines) = (vec![], vec![]);
    let mut faults: Vec<(String, String)> = vec![];
    let mut note = |name: &str, result: io::Result<String>| {
        let text = result.unwrap_or_else(|e| {
            let fault = e.to_string();
            match faults.iter_mut().find(|(_, known)| *known == fault) {
                Some((names, _)) => names.push_str(&format!(", {name}")),
                None => faults.push((name.into(), fault)),
            }
            format!("not done, {e}")
        });
        lines.push(format!("{name}: {text}"));
    };
    // Settings that nobody can read stop several parts, and all of them name that one cause.
    let computer = describe(home, &paths, &mut steps);
    let computer = computer.or_else(|e| crate::config::load(home).and(Err(e)));
    note("Computer", computer);
    // Files and timers follow the answers about the notes and the bots.
    let notes = notes::set_up(home, &paths, interactive, &mut steps);
    note("Notes", notes);
    let choice = bots::choice(home, !wanted.is_empty(), interactive);

    let mut results = vec![];
    match Source::find(home, &mut results) {
        Err(e) => note("Rules, hooks and skills", Err(e)),
        Ok(mut source) => {
            let checks =
                choice.and_then(|choice| declare(home, &mut source, wanted, choice, interactive));
            if interactive && let Ok(preview) = source.files.preview(home) {
                eprintln!("{preview}");
            }
            let files = source.files.onward(home, interactive);
            note(
                "Rules, hooks and skills",
                files.map(|text| {
                    results.extend(kept(home, &text, &mut steps));
                    if results.is_empty() {
                        return "no changes".into();
                    }
                    results.join("\n  ")
                }),
            );
            note(
                "Bots",
                checks.map(|bots| match bots {
                    Ok(rows) if rows.is_empty() => bots::LATER.into(),
                    Ok(rows) => rows.join("\n  "),
                    Err(without) => without,
                }),
            );
        }
    }
    note("Timers", timers(home, modules, &mut steps));
    // A profile that works stays untouched. A start of Chrome would change its files.
    let browser = browser(home, false).or_else(|_| browser(home, true));
    note(
        "Browser for sign-ins",
        Ok(browser.map_or_else(
            |e| {
                let e = e.to_string().replace(
                    "task browser:install",
                    "task browser:install in a copy of the repository",
                );
                format!("left out, optional, {e}")
            },
            |()| "ok".into(),
        )),
    );
    note("App", service::Service::new(home).keep());
    match doctor::needed(home) {
        Ok(needed) => {
            // What is missing comes before what can be improved.
            steps.splice(0..0, needed);
        }
        Err(e) => note("Tools and sign-ins", Err(e)),
    }

    let failed = !faults.is_empty();
    let faults = faults.into_iter().map(|(names, fault)| Step {
        text: format!("Not done: {names}. Repair the cause: {fault}"),
        how: format!("then {AGAIN}"),
    });
    steps.splice(0..0, faults);
    if steps.is_empty() {
        lines.push("Only you can do this (0): nothing is left.".into());
    } else {
        lines.push(format!(
            "\nDo the list below, then run {AGAIN} again. It changes only what is missing."
        ));
        lines.push(format!("Only you can do this ({}):", steps.len()));
        for (i, step) in steps.iter().enumerate() {
            lines.push(format!("{}. {}\n   {}", i + 1, step.text, step.how));
        }
    }
    let text = lines.join("\n");
    if failed {
        Err(io::Error::other(text))
    } else {
        Ok(text)
    }
}
