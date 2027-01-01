//! The folder of the notes. A person is asked once for its place, and a place in use stays.

use super::*;
use crate::doctor::Step;
use slop_core::config::{self as settings, Source::Default};

const QUESTION: &str = "Where should your notes live?";
const GUIDE: &str = "https://github.com/Ellebam/ikarus/blob/main/docs/drive-access.md";
pub(super) const OFF: &str = "off, no agent gets a folder for notes. Your files stay as they are";

/// Lets the command of the notes do it, because only that one knows their history.
fn place(home: &Path, folder: &Path) -> io::Result<String> {
    let mut command = std::process::Command::new(std::env::current_exe()?);
    command.env("HOME", home).args(["mainframe", "place"]);
    // Many notes take their time.
    let out = process::run(command.arg(folder), Duration::from_secs(3600), 1 << 20)?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if out.code != 0 {
        let error = text(&out.stderr);
        return Err(io::Error::other(
            error.strip_prefix("ikarus: ").unwrap_or(&error).to_owned(),
        ));
    }
    // A move says there what running agents do.
    eprint!("{}", String::from_utf8_lossy(&out.stderr));
    Ok(text(&out.stdout).replace('\n', "\n  "))
}

/// Something is in the folder. One that cannot be read counts, so nobody takes it for a free one.
fn holds(folder: &Path) -> bool {
    match folder.read_dir() {
        Ok(mut entries) => entries.next().is_some(),
        Err(e) => e.kind() != io::ErrorKind::NotFound,
    }
}

/// The folder that Google Drive keeps the same, on a computer where it brings its own program.
fn mirrored(home: &Path, mac: bool) -> Option<PathBuf> {
    let drive = home.join("My Drive");
    (mac && drive.is_dir()).then(|| drive.join("Mainframe"))
}

/// Without a question the notes stay on the computer, because nobody agreed to send them to Google.
fn first_proposal(home: &Path, mac: bool, asked: bool) -> PathBuf {
    let drive = mirrored(home, mac).filter(|_| asked);
    drive.unwrap_or_else(|| home.join("Mainframe"))
}

/// The set-up wrote the settings of this computer, so it may write the place of the notes there too.
fn ours(paths: &Paths) -> bool {
    std::fs::read_to_string(paths.config().join("config.toml"))
        .is_ok_and(|text| text.starts_with(computer::OURS))
}

fn off(paths: &Paths) -> io::Result<String> {
    settings::set(paths, "features", "mainframe", false.into())?;
    Ok(format!(
        "{OFF}. To get notes later, set `mainframe = true` in {}/config.toml and run ikarus onboard",
        paths.config_shown()
    ))
}

pub(super) fn set_up(
    home: &Path,
    paths: &Paths,
    interactive: bool,
    steps: &mut Vec<Step>,
) -> io::Result<String> {
    let config = crate::config::load(home)?;
    if !config.mainframe() {
        return Ok(OFF.into());
    }
    let named = |name: &&&str| std::env::var_os(**name).is_some_and(|v| !v.is_empty());
    if let Some(name) = ["SLOPMEISTER_VAULT", "SLOP_CELLAR"].iter().find(named) {
        return Ok(format!(
            "{name} in your shell names the folder, this command leaves it alone"
        ));
    }
    let unfinished = paths.state().join("mainframe-place.json");
    if let Ok(bytes) = std::fs::read(unfinished)
        && let Ok(left) = serde_json::from_slice::<serde_json::Value>(&bytes)
        && let Some(folder) = left["to"].as_str()
    {
        return place(home, Path::new(folder));
    }
    let commands = PathBuf::from(
        config
            .get("paths.cellar")
            .and_then(|v| v.as_str())
            .unwrap_or_default(),
    );
    let link = home.join(".slopmeister/vault");
    let agents = link.canonicalize().unwrap_or(link);
    let proposal = match (holds(&agents), holds(&commands)) {
        (true, true) if commands.canonicalize().is_ok_and(|real| real == agents) => {
            return Ok(format!(
                "{}, this command leaves them alone",
                commands.display()
            ));
        }
        (true, true) => {
            steps.push(Step {
                text: format!(
                    "{} and {} both hold notes, and Ikarus never mixes them. Move the one that you do not want to another place, then name the other one.",
                    agents.display(),
                    commands.display()
                ),
                how: "ikarus mainframe place FOLDER".into(),
            });
            return Ok(format!(
                "agents use {} and the commands use {}, both stay as they are",
                agents.display(),
                commands.display()
            ));
        }
        (true, false) if !interactive => {
            steps.push(Step {
                text: format!(
                    "Agents have their notes in {}, but the history and the search look into {}. Let them use the same folder.",
                    agents.display(),
                    commands.display()
                ),
                how: format!("ikarus mainframe place {:?}", agents.display().to_string()),
            });
            return Ok(format!(
                "{}, this command leaves them alone",
                agents.display()
            ));
        }
        (true, false) => agents,
        (false, true) => commands,
        (false, false) if config.source("paths.cellar") != Some(Default) => commands,
        // Nobody agreed to a new line in the settings of a person, so their place counts.
        (false, false) if !interactive && !ours(paths) => commands,
        (false, false) => first_proposal(home, cfg!(target_os = "macos"), interactive),
    };
    if !interactive {
        return Ok(format!(
            "{}\n  Chosen without a question, nobody was asked. Another place: ikarus mainframe place FOLDER",
            place(home, &proposal)?
        ));
    }
    loop {
        let answer = ask(&format!(
            "{QUESTION} Enter takes {}. Or name a folder, `drive` for Google Drive, or `none`.",
            proposal.display()
        ))?;
        let folder = match answer.as_str() {
            "" => return place(home, &proposal),
            "none" => return off(paths),
            "drive" => match mirrored(home, cfg!(target_os = "macos")) {
                Some(folder) => folder,
                None => {
                    steps.push(Step {
                        text: "Connect Google Drive to this computer, then run ikarus onboard again and name its folder of notes.".into(),
                        how: format!("follow {GUIDE}"),
                    });
                    return Ok("wait for Google Drive, nothing was changed".into());
                }
            },
            // A bare name means a folder in the home.
            name => home.join(name.strip_prefix("~/").unwrap_or(name)),
        };
        match place(home, &folder) {
            Err(e) => eprintln!("{e}"),
            done => return done,
        }
    }
}

#[test]
fn a_mirrored_drive_is_proposed_on_a_mac_only() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(mirrored(home.path(), true), None);
    std::fs::create_dir(home.path().join("My Drive")).unwrap();
    let folder = home.path().join("My Drive/Mainframe");
    assert_eq!(mirrored(home.path(), true), Some(folder.clone()));
    assert_eq!(mirrored(home.path(), false), None);
    assert_eq!(first_proposal(home.path(), true, true), folder);
    let local = home.path().join("Mainframe");
    assert_eq!(first_proposal(home.path(), true, false), local);
}
