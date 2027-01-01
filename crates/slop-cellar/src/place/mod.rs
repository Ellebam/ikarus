use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[Command {
    path: &["cellar", "place"],
    help: "Print the folder of the notes, or that there is none.",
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
    let worker = env::current_dir().is_ok_and(|cwd| crate::search::without_notes(&cwd));
    Ok(worker || !Config::load(paths, None::<(&str, &str)>)?.mainframe())
}

/// What a command answers while the notes are switched off. No other setting is read for it.
pub(crate) fn off(paths: &Paths, cmd: &str, args: &[&str]) -> Result<Option<String>> {
    if !is_off(paths)? {
        return Ok(None);
    }
    let names = args.iter().skip_while(|a| **a != "--").skip(1).copied();
    match cmd {
        "commit" | "adopt" => Err(Error(
            1,
            format!(
                "the mainframe is off, nothing was saved. Your text stays in {}. Name it in your report and go on",
                names.collect::<Vec<_>>().join(", ")
            ),
        )),
        "init" => Err(fail("the mainframe is off, nothing was made")),
        _ => Ok(Some(OFF.into())),
    }
}

/// The folder that the agents of this computer use.
pub(crate) fn run(home: &Path, args: &[&str]) -> Result<String> {
    if !args.is_empty() {
        return Err(usage());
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
