//! The names that a command of the app has in Ikarus. A start in Orca never comes here.

use super::{Action, Policy, Rule, SOURCE, parse};
use slop_core::api::{
    Unavailable,
    app::{self, App, words},
    names::NAMES,
};
use std::path::Path;

/// The ways to start this program that a rule has to know, each under its first name.
pub fn programs(home: &Path, binary: Option<&Path>) -> Result<Vec<String>, Unavailable> {
    let text = |path: &Path| path.to_str().map(str::to_owned).ok_or(Unavailable);
    let mut list = vec!["slop".to_owned()];
    if let Some(binary) = binary {
        // A rule stands once under the first name and covers the other one.
        list.push(if binary.file_name().is_some_and(|name| name == NAMES[1]) {
            text(&binary.with_file_name(NAMES[0]))?
        } else {
            text(binary)?
        });
    }
    list.push(text(&home.join(".local/bin/slop"))?);
    list.push("~/.local/bin/slop".to_owned());
    Ok(list)
}

/// Whether an allowed rule names a command and not only our program or one of an app.
pub(super) fn narrow(rule: &Rule) -> bool {
    let opens =
        rule.decision == Action::Allow || rule.allow_unless.is_some() || rule.terminal_input;
    !opens || !rule.prefixes().any(words::bare)
}

/// The command of Orca in this rule, with the system that its path belongs to.
fn command(prefix: &str) -> Option<(usize, &str)> {
    let (program, command) = prefix.split_once(' ')?;
    let system = app::orca().programs().iter().position(|p| *p == program)?;
    // An option alone is no command, so it gets no other name.
    (!command.split(' ').any(|word| word.starts_with('-'))).then_some((system, command))
}

/// These rules for a terminal of `app`. Each rule about a command of Orca also names the app's own program and every
/// form behind `ikarus`. An allowed rule takes only the short name of this program, the others take its paths too.
pub fn named(source: &str, app: &App, programs: &[String]) -> Result<String, Unavailable> {
    if app.programs() == app::orca().programs() {
        return Ok(source.to_owned());
    }
    let mut table: toml::Table = source.parse().map_err(|_| Unavailable)?;
    let policy: Policy = toml::from_str(source).map_err(|_| Unavailable)?;
    let rows = table.get_mut("command").and_then(toml::Value::as_array_mut);
    for (row, rule) in rows.ok_or(Unavailable)?.iter_mut().zip(&policy.command) {
        let ours = if rule.decision == Action::Allow {
            &programs[..1]
        } else {
            programs
        };
        let mut list: Vec<String> = rule.prefixes().map(str::to_owned).collect();
        for (system, command) in rule.prefixes().filter_map(command) {
            list.push(format!("{} {command}", app.programs()[system]));
            list.extend(ours.iter().flat_map(|own| words::forms(own, command)));
        }
        if list.len() == rule.prefixes().count() {
            continue;
        }
        let mut seen = std::collections::HashSet::new();
        list.retain(|prefix| seen.insert(prefix.clone()));
        let row = row.as_table_mut().ok_or(Unavailable)?;
        row.remove("prefix");
        row.insert("prefixes".into(), list.into());
    }
    toml::to_string(&table).map_err(|_| Unavailable)
}

/// The rules of this program as they stand in the terminal of this call.
pub(crate) fn here(home: &Path) -> Result<Policy, Unavailable> {
    if std::ptr::eq(app::current(), app::orca()) {
        return parse(SOURCE);
    }
    // On a Mac this is the link that started the program.
    let binary = std::env::current_exe()
        .map(|file| file.canonicalize().unwrap_or(file))
        .ok();
    parse(&named(
        SOURCE,
        app::current(),
        &programs(home, binary.as_deref())?,
    )?)
}
