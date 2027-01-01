mod change;
mod copy;
mod settings;

use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[Command {
    path: &["cellar", "place"],
    help: "Print the folder of the notes, or make, take or move them into the named one.",
    on: On::Any,
    flags: &[],
}];

use crate::repo::{Error, Result, fail, usage};
use slop_core::{config::Config, paths::Paths};
use std::{
    env,
    path::{Path, PathBuf},
};

pub(crate) const OFF: &str = "the mainframe is off, go on without notes\n";

/// Whether the notes are switched off for this computer or for the worker of this folder.
pub(crate) fn is_off(paths: &Paths) -> Result<bool> {
    // The variable only closes here. It opens nothing, because anybody can set it.
    let own = env::var_os("SLOPMEISTER_SESSION_WORKSPACE").map(PathBuf::from);
    let mut folders = env::current_dir().ok().into_iter().chain(own);
    let worker = folders.any(|folder| crate::search::without_notes(&folder));
    Ok(worker || !Config::load(paths, None::<(&str, &str)>)?.mainframe())
}

/// What a command answers while the notes are switched off. No other setting is read for it.
pub(crate) fn off(paths: &Paths, cmd: &str, args: &[&str]) -> Result<Option<String>> {
    if !is_off(paths)? {
        return Ok(None);
    }
    let names = args.iter().skip_while(|a| **a != "--").skip(1).copied();
    let names = names.collect::<Vec<_>>().join(", ");
    let kept = if names.is_empty() {
        "Name your text in your report and go on".into()
    } else {
        format!("Your text stays in {names}. Name it in your report and go on")
    };
    let writes = match cmd {
        "commit" | "adopt" => true,
        "todos" => args.contains(&"--apply"),
        "questions" => args.contains(&"--out"),
        _ => false,
    };
    match cmd {
        _ if writes => Err(Error(
            1,
            format!("the mainframe is off, nothing was saved. {kept}"),
        )),
        "init" => Err(fail("the mainframe is off, nothing was made")),
        "place" if !args.is_empty() => Err(fail("the mainframe is off, nothing was moved")),
        _ => Ok(Some(OFF.into())),
    }
}

/// The folder that the agents of this computer use, or another one for them.
pub(crate) fn run(home: &Path, paths: &Paths, args: &[&str]) -> Result<String> {
    match args {
        [] => {}
        [folder] if !folder.starts_with('-') => return change::run(home, paths, folder),
        _ => return Err(usage()),
    }
    let folder = match env::var_os("SLOPMEISTER_VAULT") {
        Some(folder) => PathBuf::from(folder),
        None => home.join(".slopmeister/vault"),
    };
    Ok(if folder.is_dir() {
        format!("{}\n", folder.display())
    } else {
        OFF.into()
    })
}
