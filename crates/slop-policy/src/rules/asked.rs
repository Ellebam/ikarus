//! Who has to agree to a command, as the delivered rules say it. Only the page with all commands asks here.

use super::{Action, SOURCE, parse};
use slop_core::api::{Unavailable, names};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Yes {
    /// An allowed command runs at once.
    Nobody,
    /// The person has to order it.
    Person,
    Refused,
    /// Some of its words or options have a rule of their own.
    Depends,
    /// No rule names it, so the agent program follows its own setting.
    Program,
}

/// The strictest rule that covers each command, which starts with its program. Ours may have either name.
pub fn asked(commands: &[String]) -> Result<Vec<Yes>, Unavailable> {
    by(SOURCE, commands)
}

fn by(source: &str, commands: &[String]) -> Result<Vec<Yes>, Unavailable> {
    let policy = parse(source)?;
    let rules: Vec<_> = policy
        .entries()
        .flat_map(|(prefix, rule)| {
            names::both(prefix)
                .into_iter()
                .map(move |prefix| (prefix, rule))
        })
        .collect();
    let below = |long: &str, short: &str| {
        long.strip_prefix(short)
            .is_some_and(|rest| rest.starts_with(' '))
    };
    let one = |command: &String| {
        let mut found = Yes::Program;
        for (prefix, rule) in &rules {
            if prefix == command || below(command, prefix) {
                let options = [
                    &rule.allow_unless,
                    &rule.ask_when,
                    &rule.deny_tokens,
                    &rule.refuse_without_review,
                ];
                let now = match rule.decision {
                    Action::Deny => Yes::Refused,
                    _ if options.iter().any(|list| list.is_some()) => Yes::Depends,
                    Action::NeedsIntent => Yes::Person,
                    Action::Allow => Yes::Nobody,
                };
                found = match (found, now) {
                    (Yes::Refused, _) | (_, Yes::Refused) => Yes::Refused,
                    (Yes::Program, now) => now,
                    (old, now) if old == now => now,
                    _ => Yes::Depends,
                };
            } else if below(prefix, command) {
                found = match found {
                    Yes::Refused => Yes::Refused,
                    _ => Yes::Depends,
                };
            }
        }
        found
    };
    Ok(commands.iter().map(one).collect())
}

#[test]
fn each_command_has_the_answer_of_its_rule() {
    for (command, yes) in [
        ("ikarus action jira-read", Yes::Nobody),
        ("/usr/bin/orca-ide terminal list", Yes::Nobody),
        ("/usr/bin/orca-ide terminal send", Yes::Person),
        ("/usr/bin/orca-ide terminal", Yes::Depends),
        ("/usr/bin/orca-ide terminal sen", Yes::Program),
        ("op read", Yes::Refused),
        ("glab variable get", Yes::Refused),
        ("glab variable", Yes::Depends),
        ("op desktop", Yes::Person),
        ("op run", Yes::Depends),
        ("gh pr merge", Yes::Depends),
        ("ikarus launch", Yes::Program),
    ] {
        assert_eq!(asked(&[command.to_owned()]).unwrap(), [yes], "{command}");
    }
}

#[test]
fn of_two_rules_the_strict_one_counts() {
    let rule = |prefix: &str, decision: &str| {
        format!(
            "[[command]]\nprefixes = [\"{prefix}\"]\ndecision = \"{decision}\"\nwhy = \"Demo.\"\n"
        )
    };
    for (short, long, command, yes) in [
        ("allow", "needs_intent", "demo read all", Yes::Depends),
        ("allow", "allow", "demo read all", Yes::Nobody),
        ("allow", "deny", "demo read all", Yes::Refused),
        ("deny", "allow", "demo read all", Yes::Refused),
        ("deny", "allow", "demo read", Yes::Refused),
        ("allow", "deny", "demo read", Yes::Depends),
    ] {
        let source = format!(
            "{SOURCE}\n{}{}",
            rule("demo read", short),
            rule("demo read all", long)
        );
        let found = by(&source, &[command.to_owned()]).unwrap();
        assert_eq!(found, [yes], "{short} {long} {command}");
    }
}
