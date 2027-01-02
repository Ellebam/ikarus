use slop_core::api::{Unavailable, doctor::Check, units::Unit};
use std::{ffi::OsString, path::Path};

pub use crate::{
    COMMANDS,
    rules::{Yes, asked},
};
pub const CHECKS: &[Check] = &[];
pub const UNITS: &[Unit] = &[];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask,
    Deny,
}

/// `workspace` is the session workspace and the SHA-256 of the deny list that the launcher wrote.
pub fn wrapped_command(argv: &[OsString], workspace: Option<(&Path, &str)>) -> Decision {
    let Some(words) = argv
        .iter()
        .map(|arg| arg.to_str())
        .collect::<Option<Vec<_>>>()
    else {
        return Decision::Deny;
    };
    crate::rules::wrapped(&words, workspace).unwrap_or(Decision::Deny)
}

// Keep the public name used by older callers.
pub use Tool as Client;

pub enum Tool {
    Claude,
    Codex,
    Agy,
    OpenCode,
}

pub fn render(tool: Tool, source: &str) -> Result<Vec<u8>, Unavailable> {
    let policy = crate::rules::parse(source)?;
    crate::render::render(tool, &policy)
}

pub fn run(command: &[&str], matches: &clap::ArgMatches) -> Option<std::process::ExitCode> {
    use std::process::ExitCode;
    if !COMMANDS
        .iter()
        .flat_map(|group| group.iter())
        .any(|entry| entry.path == command)
    {
        return None;
    }
    let args: Option<Vec<_>> = matches
        .get_many::<OsString>("operands")
        .into_iter()
        .flatten()
        .map(|arg| arg.to_str().map(str::to_owned))
        .collect();
    let Some(args) = args else {
        return Some(ExitCode::from(2));
    };
    let (status, reply) = match command {
        ["hook", name] => crate::hooks::run(name, &args),
        ["prompt", name] => crate::prompt::run(
            &std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_default(),
            name,
            &args,
        ),
        _ => return None,
    };
    if let Some(reply) = reply {
        println!("{reply}");
    }
    Some(ExitCode::from(status))
}
