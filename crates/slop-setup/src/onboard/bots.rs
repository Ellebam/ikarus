use super::*;
use crate::{config::bots, quality::read};
use serde::Serialize;
use slop_core::hosts;

#[derive(Serialize)]
struct Entry<'a> {
    name: &'a str,
    host: String,
    role: String,
    plots: Vec<String>,
    skills: Vec<String>,
    tool: String,
    model: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    effort: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    worktrees: Vec<String>,
    job: String,
}

fn list(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn prompt(interactive: bool, label: &str, default: &str) -> io::Result<String> {
    if interactive {
        let response = ask(&format!("{label} [{default}]"))?;
        if !response.is_empty() {
            return Ok(response);
        }
    }
    Ok(default.to_string())
}

const QUESTION: &str = "Do you want bots? A bot is an agent that stays, hands out work and reports to you. Everything works without one too. [y/N]";
const AGAIN: &str = "Please answer yes or no. Do you want bots? [y/N]";
pub(super) const LATER: &str = "none. To add one later, run ikarus onboard --bot NAME PLANETS";

/// What the set-up does about bots.
pub(super) enum Choice {
    /// Work with the ones that are there or wanted.
    Have,
    /// Ask for their names.
    Name,
    /// Go on without, with the line for the person.
    Without(String),
}

/// A bot of the list, a bot of the app or a computer for bots beside this one.
fn known(home: &Path, paths: &Paths) -> io::Result<bool> {
    let list = bots::path(&bots::overlay(home)?)?;
    if list.try_exists()? {
        // A list that cannot be read counts, and its own step names the fault.
        let text = String::from_utf8_lossy(&read(&list, false)?).into_owned();
        let empty = text.parse::<toml::Table>().is_ok_and(|table| {
            table
                .get("bots")
                .is_none_or(|rows| rows.as_array().is_some_and(Vec::is_empty))
        });
        if !empty {
            return Ok(true);
        }
    }
    let (homes, refused) = install::skills::bots(home)?;
    if !homes.is_empty() || !refused.is_empty() {
        return Ok(true);
    }
    let own = bots::local(home).ok();
    let hosts = hosts::read(&paths.config().join("hosts.json"), hosts::Part::Bots)?;
    Ok(hosts.iter().any(|host| Some(host) != own.as_ref()))
}

/// Asks once, and only while nothing says whether there are bots.
pub(super) fn choice(home: &Path, wanted: bool, interactive: bool) -> io::Result<Choice> {
    let paths = Paths::new(home)?;
    let config = crate::config::load(home)?;
    if wanted || known(home, &paths)? {
        return Ok(Choice::Have);
    }
    if !config.bots() {
        return Ok(Choice::Without(LATER.into()));
    }
    if interactive {
        for question in [QUESTION, AGAIN] {
            let Some(text) = answer(question)? else {
                break;
            };
            match text.to_lowercase().as_str() {
                "y" | "yes" => return Ok(Choice::Name),
                "" | "n" | "no" => return without(&paths).map(Choice::Without),
                _ => {}
            }
        }
        return Ok(Choice::Without(open()));
    }
    // Nobody agreed to a new line in the settings of a person.
    if computer::ours(&paths) {
        set(&paths, false)?;
    }
    Ok(Choice::Without(format!(
        "{LATER}\n  Nobody was at the keyboard, so no bot was set up"
    )))
}

/// The line for a person who gave no answer. The question stays open.
pub(super) fn open() -> String {
    format!("{LATER}\n  There was no clear answer, so nothing was saved. The next run asks again")
}

pub(super) fn without(paths: &Paths) -> io::Result<String> {
    set(paths, false)?;
    Ok(LATER.into())
}

pub(super) fn set(paths: &Paths, on: bool) -> io::Result<()> {
    install::sweep(&paths.config(), false)?;
    slop_core::config::set(paths, "features", "bots", on.into())
}

/// The name of this computer, and whether it still has to be written.
fn alias(home: &Path, interactive: bool) -> io::Result<(String, bool)> {
    match bots::local(home) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            let alias = prompt(interactive, "Local host alias?", "local")?;
            if !bots::valid_host(&alias) {
                return Err(io::Error::other("invalid local host alias"));
            }
            Ok((alias, true))
        }
        result => result.map(|alias| (alias, false)),
    }
}

fn name(home: &Path, alias: &str) -> io::Result<()> {
    install::atomic(
        &Paths::new(home)?.config().join("host"),
        alias.as_bytes(),
        None,
    )
}

pub(super) fn job(
    home: &Path,
    root: &Path,
    dist: &Path,
    name: &str,
    plots: &str,
    interactive: bool,
) -> io::Result<()> {
    if !bots::valid_name(name) {
        return Err(io::Error::other(
            "invalid bot name, use Dispatcher for the main bot",
        ));
    }
    let overlay = bots::overlay(home)?;
    let path = bots::path(&overlay)?;
    let plots = list(plots);
    let prior = if path.try_exists()? {
        Some(read(&path, false)?)
    } else {
        None
    };
    let header = "version = 1\nglobal = \"plots/home/global.md\"\nshared = \"plots/home/orca/bots/bot.md\"\n";
    let original = std::str::from_utf8(prior.as_deref().unwrap_or(header.as_bytes()))
        .map_err(io::Error::other)?;
    if prior.is_some() {
        let manifest = bots::parse(&overlay, root, original, None, true)?;
        if let Some(bot) = manifest.bots.iter().find(|b| b.name.get_ref() == name) {
            if bot.plots.iter().map(|s| s.get_ref()).eq(&plots) {
                return Ok(());
            }
            return Err(io::Error::other(
                "bot already declared, review its planets in bots.toml",
            ));
        }
    }
    for plot in &plots {
        if !bots::planet(&overlay, root, plot) {
            // The command goes into a shell, so it takes no other name over.
            let word = if slop_core::api::validate::is_slug(plot, 64) {
                plot
            } else {
                "NAME"
            };
            let make = Paths::declare_shown(&Paths::new(home)?.config_shown(), word);
            return Err(io::Error::other(format!(
                "There is no planet {}. A planet is a project that Ikarus knows. Make it with the next line and write in `plots/{word}/target.md` what it is about. Then set up the bot again.\n{make}",
                plot.escape_debug()
            )));
        }
    }
    let (local, new) = alias(home, interactive)?;
    let host = prompt(interactive, "Bot host?", &local)?;
    let role = prompt(
        interactive,
        "Role (manager or plot)?",
        if name == "Dispatcher" {
            "manager"
        } else {
            "plot"
        },
    )?;
    let skills = install::skills::inventory(home, dist)?
        .into_keys()
        .collect::<Vec<_>>()
        .join(",");
    let entry = Entry {
        name,
        host,
        role,
        plots,
        skills: list(&prompt(
            interactive,
            "Skills, separated by commas?",
            &skills,
        )?),
        tool: prompt(interactive, "Agent tool?", "claude")?,
        model: prompt(interactive, "Model?", "default")?,
        effort: prompt(interactive, "Effort, blank to inherit?", "")?,
        worktrees: list(&prompt(
            interactive,
            "Worktree selectors, separated by commas?",
            "",
        )?),
        job: format!("bots/{name}/SOUL.md"),
    };
    let templates = crate::render::workspace::source(root, Path::new("plots/home/orca/bots"));
    install::parents(&templates, false)?;
    let (file, default) = if name == "Dispatcher" {
        (
            "dispatcher.md",
            include_str!("../../../../assets/home/orca/bots/dispatcher.md"),
        )
    } else {
        (
            "lead.md",
            include_str!("../../../../assets/home/orca/bots/lead.md"),
        )
    };
    let template = if templates.try_exists()? {
        String::from_utf8(read(&templates.join(file), false)?).map_err(io::Error::other)?
    } else {
        default.to_string()
    };
    let assigned = if entry.plots.is_empty() {
        "none".into()
    } else {
        let names = crate::render::names::read(&Paths::new(home)?)?;
        let shown = entry.plots.iter().map(|key| match names.get(key) {
            Some(name) => format!("{name} (`{key}`)"),
            None => key.clone(),
        });
        shown.collect::<Vec<_>>().join(", ")
    };
    let body = template
        .split_once("\n+++\n\n")
        .ok_or_else(|| io::Error::other("missing bot template header"))?
        .1
        .replace("--managed-by bot:Lead", "--managed-by 'bot:Lead'")
        .replace("Lead", name);
    let extra = prompt(interactive, "Additional job text?", "")?;
    let text = format!("{body}\nManaged planets: {assigned}.\n{extra}\n");
    let job = overlay.join(&entry.job);
    install::parents(job.parent().unwrap(), false)?;
    let updated = format!(
        "{original}\n[[bots]]\n{}",
        toml::to_string(&entry).map_err(io::Error::other)?
    );
    bots::parse(&overlay, root, &updated, Some((&entry.job, &text)), true)?;
    if job.try_exists()? {
        if read(&job, false)? != text.as_bytes() {
            return Err(io::Error::other(
                "bot job already exists, review it before changing planets",
            ));
        }
    } else {
        install::atomic(&job, text.as_bytes(), None)?;
    }
    // Last but one, so that a step that fails leaves the computer without a new name.
    if new {
        self::name(home, &local)?;
    }
    install::atomic(&path, updated.as_bytes(), prior.as_deref())
}

pub(super) fn instructions(home: &Path, root: &Path, interactive: bool) -> io::Result<Vec<String>> {
    let Some(manifest) = bots::load(home, root)? else {
        return Ok(vec![]);
    };
    if interactive {
        let (local, new) = alias(home, true)?;
        if new {
            name(home, &local)?;
        }
    }
    let mut rows = vec![];
    let local = bots::local(home)?;
    for bot in manifest.bots {
        if bot.host != local {
            rows.push(format!(
                "On {} run ikarus install for {} and verify its chat there.",
                bot.host, bot.name
            ));
            continue;
        }
        let plots = bot
            .plots
            .iter()
            .map(|p| p.get_ref().as_str())
            .collect::<Vec<_>>()
            .join(", ");
        rows.push(format!(
            "{} on {}. To reset to roster defaults, run {} bot set --bot '{}' {}. In a new chat verify its job ({}) and planets [{}].",
            bot.name, bot.host, slop_core::app::orca().command(), bot.name, install::bots::defaults(&bot, true), bot.role, plots
        ));
    }
    Ok(rows)
}
