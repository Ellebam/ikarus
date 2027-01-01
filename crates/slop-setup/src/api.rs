use slop_core::api::{doctor::Check, paths::Paths, units::Unit};

pub use crate::COMMANDS;
pub const CHECKS: &[Check] = &[];
pub const UNITS: &[Unit] = &[];

use clap::ArgMatches;
use std::process::ExitCode;

pub type Module = (
    &'static [&'static [slop_core::Command]],
    &'static [Check],
    &'static [Unit],
);

pub fn run(command: &[&str], matches: &ArgMatches, modules: &[Module]) -> Option<ExitCode> {
    let result = match command {
        ["update"] => crate::update::run(matches),
        ["install", "clean"] => crate::config::home()
            .and_then(|home| crate::install::clean::run(&home, matches.get_flag("apply"))),
        ["node", "gc" | "server-gc"] => crate::gc::run(command[1] == "server-gc"),
        ["node", "schedule"] => crate::units::schedule::run(matches),
        ["node", "units"] => crate::units::run(modules, matches.get_flag("check")),
        ["onboard"] => crate::onboard::run(matches, modules),
        ["doctor"] => crate::doctor::run(matches, modules),
        ["install"] | ["install", "drift"] => crate::install::run(matches, command.len() == 2),
        ["config", "check" | "show"] => crate::config::run(command[1] == "show"),
        ["check"] | ["quality"] => crate::check::run(matches, modules, command[0] == "check"),
        ["fork", name @ ("import" | "verify" | "check")] => crate::fork::run(matches, name),
        ["render"] => crate::render::overlay::run(matches),
        _ => return None,
    };
    let code = if result.is_ok() { 0 } else { 1 };
    let message = result.unwrap_or_else(|e| e.to_string());
    if matches.get_flag("json") {
        println!(
            "{}",
            serde_json::json!({"v":1,"ok":code==0,"exit_code":code,"command":command.join(" "),"message":message})
        );
    } else if code == 0 {
        println!("{message}");
    } else {
        eprintln!("{message}");
    }
    Some(ExitCode::from(code))
}

pub use crate::install::delivered as hooks;

pub fn workspace_tree(
    paths: &Paths,
    release: &slop_core::api::release::Digest,
) -> std::io::Result<std::path::PathBuf> {
    crate::render::workspace::produce(paths, release)
}

/// The planets that this program brings.
pub fn shipped_planets() -> slop_core::api::planets::Shipped {
    crate::render::workspace::shipped()
}

/// The display names in the planet files of this computer.
pub fn planet_names() -> std::io::Result<slop_core::api::planets::Names> {
    crate::render::names::read(&Paths::new(&crate::config::home()?)?)
}
