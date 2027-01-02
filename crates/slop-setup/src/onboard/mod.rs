use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[Command {
    path: &["onboard"],
    help: "Set up this computer and list what only you can do. Repeat it at any time.",
    on: On::Any,
    flags: &[
        ("headless", 0, "Ask nothing"),
        (
            "adopt-existing",
            0,
            "Take over the settings of an older setup",
        ),
        (
            "step",
            1,
            "Do only this step, `bots`, `browser`, `install`, `service` or `service-off`",
        ),
        (
            "from",
            1,
            "Server package on this computer, with --step service",
        ),
        (
            "checksum",
            1,
            "SHA-256 that the package must have, with --from",
        ),
        ("bot", 2, "Name of a bot and its planet, repeatable"),
    ],
}];

use crate::{api::Module, config, install, render};
use slop_core::{paths::Paths, process};
use std::{
    io::{self, IsTerminal, Write},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::Duration,
};

const PROFILE: &str = ".local/state/slopmeister/browsers/agent";
const CHROME: &str = if cfg!(target_os = "macos") {
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
} else {
    "/opt/google/chrome/chrome"
};

pub(crate) fn browser(home: &Path, apply: bool) -> io::Result<()> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    if !data.is_absolute() || install::parents(&data, false).is_err() {
        return Err(io::Error::other(
            "set XDG_DATA_HOME to an absolute directory without links",
        ));
    }
    let page = data.join("slopmeister/playwright/node_modules/@playwright/cli/playwright-cli.js");
    if !page.is_file() {
        return Err(io::Error::other(
            "run task browser:install for the pinned page tool",
        ));
    }
    if !Path::new(CHROME).is_file() {
        return Err(io::Error::other("install Google Chrome"));
    }
    let profile = home.join(PROFILE);
    install::parents(&profile, apply)?;
    if !profile.symlink_metadata().is_ok_and(|m| {
        m.is_dir() && m.mode() & 0o777 == 0o700 && m.uid() == rustix::process::getuid().as_raw()
    }) {
        return Err(io::Error::other(
            "run ikarus onboard --step browser with a private profile directory",
        ));
    }
    if apply {
        let mut chrome = std::process::Command::new(CHROME);
        chrome
            .env_clear()
            .env("HOME", home)
            .arg(format!("--user-data-dir={}", profile.display()))
            .args([
                "--headless",
                "--disable-sync",
                "--disable-background-networking",
                "--no-first-run",
                "--dump-dom",
                "data:text/html,<p>slop-ready</p>",
            ]);
        let result = process::run(&mut chrome, Duration::from_secs(30), 65536)?;
        if result.code != 0
            || !String::from_utf8_lossy(&result.stdout).contains("<p>slop-ready</p>")
        {
            return Err(io::Error::other("browser smoke failed, check Chrome"));
        }
    }
    if !profile.join("Default/Preferences").is_file() {
        return Err(io::Error::other(
            "open the agent profile with ikarus onboard --step browser",
        ));
    }
    Ok(())
}

mod adopt;
mod bots;
mod computer;
mod notes;
mod service;
use bots::job;

pub(crate) fn ask(text: &str) -> io::Result<String> {
    Ok(answer(text)?.unwrap_or_default())
}

/// What the person wrote, or none when the input ended without a word.
fn answer(text: &str) -> io::Result<Option<String>> {
    eprint!("{text} ");
    io::stderr().flush()?;
    let mut line = String::new();
    let read = io::stdin().read_line(&mut line)?;
    Ok((read > 0).then(|| line.trim().into()))
}

/// Where the files for the home and the templates of the bots come from.
struct Source {
    /// A rendered checkout. Otherwise the program brings all files.
    checkout: Option<PathBuf>,
    files: install::Distribution,
}

impl Source {
    fn find(home: &Path, results: &mut Vec<String>) -> io::Result<Self> {
        let root = std::env::current_dir()?;
        let checkout = install::sure_checkout(&root).then_some(root);
        if let Some(root) = &checkout {
            results.push(render::run(root, false)?);
        }
        let files = Self::files(home, checkout.as_deref())?;
        Ok(Self { checkout, files })
    }

    fn files(home: &Path, checkout: Option<&Path>) -> io::Result<install::Distribution> {
        match checkout {
            Some(root) => install::Distribution::resolve(home, root, None),
            None => install::Distribution::bundled(home),
        }
    }
}

pub(crate) fn run(args: &clap::ArgMatches, modules: &[Module]) -> io::Result<String> {
    let home = config::home()?;
    if args.get_flag("adopt-existing") {
        return adopt::run(&home, args);
    }
    let step = args.get_one::<String>("step").map_or("all", String::as_str);
    let package = match (
        args.get_one::<String>("from"),
        args.get_one::<String>("checksum"),
    ) {
        (Some(file), Some(sum)) if step == "service" => Some((Path::new(file), sum.as_str())),
        (None, None) => None,
        _ => {
            return Err(io::Error::other(
                "a package needs --step service --from FILE --checksum SHA256",
            ));
        }
    };
    let interactive =
        !args.get_flag("headless") && io::stdin().is_terminal() && !args.get_flag("json");
    let wanted = args
        .get_many::<String>("bot")
        .map(|values| values.collect::<Vec<_>>())
        .unwrap_or_default();
    match step {
        "all" => computer::all(&home, &wanted, interactive, modules),
        "service" => service::Service::new(&home).set_up(package),
        "service-off" => service::Service::new(&home).take_away(),
        "browser" => browser(&home, true).map(|()| "agent-browser: ok".into()),
        "bots" | "install" => {
            let mut results = vec![];
            // The texts for the home follow the settings, so the answer about bots comes first.
            let choice = match step {
                "bots" => Some(bots::choice(&home, !wanted.is_empty(), interactive)?),
                _ => None,
            };
            let mut source = Source::find(&home, &mut results)?;
            let mut checks = vec![];
            if let Some(choice) = choice {
                match declare(&home, &mut source, &wanted, choice, interactive)? {
                    Ok(rows) => checks = rows,
                    Err(without) => results.push(format!("Bots: {without}")),
                }
            }
            if interactive {
                eprintln!("{}", source.files.preview(&home)?);
            }
            results.push(source.files.apply(&home, interactive)?);
            if !checks.is_empty() {
                results.push("After bot creation repeat ikarus install.".into());
                results.extend(checks);
            }
            Ok(results.join("\n"))
        }
        _ => Err(io::Error::other("unknown onboarding step")),
    }
}

/// Adds the wanted bots to the list of bots and says how each one comes to life. Without bots it gives the line that
/// says so as the error.
fn declare(
    home: &Path,
    source: &mut Source,
    wanted: &[&String],
    choice: bots::Choice,
    interactive: bool,
) -> io::Result<Result<Vec<String>, String>> {
    if let bots::Choice::Without(text) = choice {
        return Ok(Err(text));
    }
    let unpacked;
    let root = match &source.checkout {
        Some(root) => root.clone(),
        None => {
            unpacked = tempfile::tempdir()?;
            let root = unpacked.path().canonicalize()?;
            render::workspace::unpack(&root)?;
            root
        }
    };
    let add = |name: &str, plots: &str, ask| job(home, &root, &source.files.dist, name, plots, ask);
    let paths = Paths::new(home)?;
    for [name, plots] in wanted.as_chunks::<2>().0 {
        add(name, plots, false)?;
    }
    if matches!(choice, bots::Choice::Name) {
        let mut some = false;
        loop {
            let name = answer(
                "Which bot should manage planets? Use Dispatcher for the main bot. Enter to finish.",
            )?;
            let plots = match name.as_deref() {
                Some("") => break,
                Some(_) => answer(
                    "Which planets? A planet is a project that Ikarus knows. Separate names with commas.",
                )?,
                None => None,
            };
            let (Some(name), Some(plots)) = (name, plots) else {
                if some {
                    break;
                }
                return Ok(Err(bots::open()));
            };
            add(&name, &plots, true)?;
            some = true;
        }
        if !some {
            let without = bots::without(&paths)?;
            source.files = Source::files(home, source.checkout.as_deref())?;
            return Ok(Err(without));
        }
    }
    // A person who wrote no bots by hand keeps that until they want one.
    let wants = !wanted.is_empty() || matches!(choice, bots::Choice::Name);
    if !config::load(home)?.bots() && (wants || computer::ours(&paths)) {
        bots::set(&paths, true)?;
    }
    source.files = Source::files(home, source.checkout.as_deref())?;
    bots::instructions(home, &root, interactive).map(Ok)
}

#[test]
fn jobs_use_the_checkout_templates_at_runtime() {
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let dist = home.join("dist");
    fs::create_dir_all(dist.join("claude/plots")).unwrap();
    fs::create_dir_all(home.join("plots/test")).unwrap();
    fs::create_dir_all(home.join("plots/home")).unwrap();
    fs::create_dir_all(dist.join("claude/skills")).unwrap();
    fs::write(home.join("plots/test/plot.toml"), "[plot]").unwrap();
    fs::write(home.join("plots/home/global.md"), "rules").unwrap();
    fs::write(dist.join("claude/plots/test.md"), "test").unwrap();
    let templates = home.join("plots/home/orca/bots");
    fs::create_dir_all(&templates).unwrap();
    fs::write(
        templates.join("lead.md"),
        "+++\nplots=[]\n+++\n\n# Lead on call",
    )
    .unwrap();
    fs::write(templates.join("bot.md"), "shared wording").unwrap();
    job(&home, &home, &dist, "Support", "test", false).unwrap();
    let job_path = Paths::new(&home)
        .unwrap()
        .overlay()
        .join("bots/Support/SOUL.md");
    let text = fs::read_to_string(job_path).unwrap();
    assert!(text.contains("Support on call") && !text.contains("shared wording"));
    let manifest = config::bots::load(&home, &home).unwrap().unwrap();
    assert!(manifest.bots[0].soul.contains("shared wording"));
    fs::write(templates.join("lead.md"), "incomplete").unwrap();
    assert!(job(&home, &home, &dist, "Other", "test", false).is_err());
}
