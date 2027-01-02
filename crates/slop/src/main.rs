mod api;
mod list;
mod remote;
mod table;
mod way;

use clap::{Arg, ArgAction, Command};
use slop_core::api::On;
use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

/// The sentence about the old word for the notes in this place. Help names no other old word, the list names all.
fn alias(at: &[&str]) -> Option<String> {
    let mut rows = slop_core::api::OLD.iter();
    let (_, old, new) =
        rows.find(|(path, old, _)| *path == at && old.trim_start_matches('-') == "cellar")?;
    Some(format!("{old} is a permanent alias for {new}."))
}

/// The sentence that names the new word when the call starts with an old one that goes.
fn renamed(words: &[String]) -> Option<String> {
    let word = words.iter().find(|w| !matches!(&***w, "--json" | "help"))?;
    slop_core::api::GOING.iter().find(|row| row.0 == word)?;
    let mut rows = slop_core::api::OLD.iter();
    let (_, old, new) = rows.find(|(at, old, _)| at.is_empty() && old == word)?;
    Some(format!("`ikarus {old}` is now `ikarus {new}`"))
}

/// The allocator of musl holds one lock for all threads, which stalls parallel reads.
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn add(parent: &mut Command, path: &'static [&'static str], from: &slop_core::api::Command) {
    let name = path[0];
    if parent.find_subcommand(name).is_none() {
        let next = std::mem::take(parent).subcommand(Command::new(name).subcommand_required(true));
        *parent = next;
    }
    let node = parent.find_subcommand_mut(name).unwrap();
    if path.len() > 1 {
        return add(node, &path[1..], from);
    }
    let slot = from.path == ["slot", "up"];
    let page = from.path == ["login", "run"];
    let help = match from.on {
        On::Any => from.help.to_owned(),
        On::Linux => format!("{}. Works only on Linux.", from.help.trim_end_matches('.')),
    };
    let mut command = std::mem::take(node).about(help).subcommand_required(false);
    // These reports take flags only.
    if !matches!(from.path, ["commands"] | ["flow"]) {
        command = command.arg(
            Arg::new("operands")
                .num_args(0..)
                .trailing_var_arg(page)
                .allow_hyphen_values(page)
                .value_parser(clap::value_parser!(OsString)),
        );
    }
    let after = match *from.path {
        // The group gets its second name later.
        ["cellar", "search"] => Some(
            "Finds notes by words, in German and English. Each line of the answer is\n  \
             <path>:<line>  <date>  <text>\n\
             with the best note first. It searches the notes of your own planet and the shared ones.\n\
             --field adds the notes of one of the operator's own projects. A bot with several\n\
             planets names one of them there, for each question.",
        ),
        ["action", "jira-read"] => Some(
            "Supported options (see docs/service-actions.md):\n  \
             --backlog [--start N] [--limit N]\n  \
             --issue KEY [--related [links,children,parent]]\n  \
             --issues KEY,KEY,...\n  \
             --transitions KEY\n  \
             --find [--text T] [--summary T] [--project KEY] [--component NAME] [--label NAME]\n         \
             [--status-category todo|in-progress|done] [--assignee me|none|USER]\n         \
             [--sprint ID|open] [--epic KEY] [--parent KEY] [--board ID] [--filter ID]\n         \
             [--keys KEY,...] [--linked-to KEY]\n         \
             [--order updated|created|priority|rank|key] [--start N] [--limit N]\n  \
             --projects [--start N] [--limit N]\n  \
             --boards [--project KEY] [--name T] [--start N] [--limit N]\n  \
             --sprints BOARD_ID [--state active|future|closed] [--start N] [--limit N]\n  \
             --permissions PROJECT_KEY",
        ),
        ["action", "confluence-read"] => Some(
            "Supported options (see docs/service-actions.md):\n  \
             --page PAGE_ID_OR_URL\n  \
             --latest-edited\n  \
             --search TEXT [--start N] [--limit N]\n  \
             --title TEXT [--start N] [--limit N]\n  \
             --spaces [--start N] [--limit N]\n  \
             --pages-in-space SPACE [--start N] [--limit N]\n  \
             --children PAGE_ID [--start N] [--limit N]\n  \
             --permissions PAGE_ID",
        ),
        ["op", "metadata"] => Some("Supported options:\n  --vault NAME [--search TEXT]"),
        ["hologram", "build"] => Some(slop_tools::api::BLOCKS),
        ["action", "asc-read"] => Some(
            "Supported options (see docs/service-actions-asc.md), N from 1 to 50:\n  \
             --builds [--limit N]\n  \
             --feedback [--limit N]\n  \
             --releases [--limit N]",
        ),
        ["action", write] => slop_secrets::api::forms(write)
            .map(|forms| {
                format!("A shell cannot write. Give one of these forms to the tool run of {write}, one array entry in args for each word or value.\n{forms}\nThe launcher starts that tool with --native. --native --check tests its settings and --check READ ASK tests the forms with fake programs.")
            })
            .map(|text| &*text.leak()),
        _ => None,
    };
    if let Some(after) = after.map(str::to_owned).or_else(|| alias(from.path)) {
        command = command.after_help(after);
    }
    if from.path == ["launch"] || slot {
        command = command.arg(
            Arg::new("native")
                .last(true)
                .num_args(0..)
                .allow_hyphen_values(true),
        );
    }
    let forwarded = if slot {
        slop_session::api::LAUNCH_FLAGS
    } else {
        &[]
    };
    for &(flag, arity, help) in from.flags.iter().chain(forwarded) {
        let action = if arity == 0 {
            ArgAction::SetTrue
        } else {
            ArgAction::Append
        };
        let mut arg = Arg::new(flag)
            .long(flag)
            .action(action)
            .num_args(arity)
            .help(help);
        for &(_, old, new) in slop_core::api::OLD.iter().filter(|row| row.0 == from.path) {
            if let (Some(old), Some(new)) = (old.strip_prefix("--"), new.strip_prefix("--"))
                && old == flag
            {
                arg = arg.long(new).alias(old).value_name(new);
            }
        }
        command = command.arg(arg);
    }
    *node = command;
}

/// The commands of a group in one line.
fn names(group: &Command) -> Option<String> {
    let names: Vec<_> = group.get_subcommands().map(Command::get_name).collect();
    let added = way::added(group.get_name()).unwrap_or_default();
    // Agents look here for the way to read mail, which comes from the app.
    let more = match group.get_name() {
        "mail" if added.is_empty() => format!(
            ". Read your mail with `{} orchestration check --run <own Run>`",
            slop_core::api::app::current().command()
        ),
        "mail" => ". Read your mail with `ikarus mail check --run <own Run>`".to_owned(),
        _ => String::new(),
    };
    (!names.is_empty()).then(|| format!("Commands: {}{added}{more}", names.join(", ")))
}

/// The last group that the words name, without options.
fn deepest<'a>(root: &'a Command, words: &[String]) -> &'a Command {
    let mut group = root;
    for word in words.iter().filter(|w| !w.starts_with('-')) {
        match group.find_subcommand(word) {
            Some(found) => group = found,
            None => break,
        }
    }
    group
}

fn cli() -> Command {
    let mut root = Command::new("slop")
        .version(env!("SLOP_VERSION"))
        .subcommand_required(true)
        .arg(
            Arg::new("json")
                .long("json")
                .help("Print the answer as JSON")
                .global(true)
                .action(ArgAction::SetTrue),
        );
    for &(groups, _, _) in api::MODULES {
        for &group in groups {
            for command in group {
                add(&mut root, command.path, command);
            }
        }
    }
    // Agents read the first help only, so it names the commands of every group.
    for group in root.get_subcommands_mut() {
        // Existing workspace declarations use the original command and flag IDs.
        for &(_, old, new) in slop_core::api::OLD.iter().filter(|row| row.0.is_empty()) {
            if [old, new].contains(&group.get_name()) {
                *group = std::mem::take(group).name(new).alias(old);
            }
        }
        if group.get_name() == "mainframe" {
            *group = std::mem::take(group)
                .long_about("mainframe manages shared notes and their history.")
                .after_help(alias(&[]).unwrap_or_default());
        }
        if let Some(names) = names(group) {
            let about = match group.get_about() {
                Some(help) => format!("{help} {names}"),
                None => names,
            };
            *group = std::mem::take(group).about(about);
        }
    }
    let (remote, help) = list::INNER[0];
    let mut after = alias(&[]).unwrap_or_default();
    if slop_core::api::app::behind().is_some() {
        after.push_str("\nEach command of the app works here too, such as `ikarus terminal list`. `ikarus app --help` shows them.");
    }
    root.subcommand(Command::new(remote).about(help))
        .after_help(after)
        .name(slop_core::api::names::called())
}

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args_os().collect();
    let name = Path::new(&args[0]).file_name().and_then(|s| s.to_str());
    if let Some(name) = name.filter(|name| list::PROGRAMS.iter().any(|row| row.0 == *name)) {
        let word = args.get(1).and_then(|s| s.to_str()).unwrap_or_default();
        let Some((now, replaces)) = list::program(name, word) else {
            return ExitCode::from(2);
        };
        args.splice(1..1 + usize::from(replaces), now.iter().map(OsString::from));
    }
    if let Some(code) = way::go(&args[1..]) {
        return code;
    }
    if let Some(code) = slop_cellar::api::run(&args[1..]) {
        return code;
    }
    if args.get(1).is_some_and(|a| a == "--json")
        && args.get(2).is_some_and(|a| a == "op" || a == "action")
    {
        args.remove(1);
    }
    let action_help = args.get(1).is_some_and(|a| a == "action")
        && args.get(2).is_some_and(|a| a != "op")
        && (matches!(args.get(3..), Some([h]) if h == "--help" || h == "-h")
            || matches!(
                args.get(3..),
                Some([p, _, h]) if p == "--plot" && (h == "--help" || h == "-h")
            ));
    if let Some("op" | "action") = args.get(1).and_then(|s| s.to_str())
        && args.len() > 2
        && args[2] != "--help"
        && args[2] != "-h"
        && !action_help
    {
        if args[1] == "action" && args[2] == "op" {
            eprintln!("ARGUMENTS_NOT_SUPPORTED");
            return ExitCode::from(2);
        }
        let (name, rest) = if args[1] == "op" {
            ("op", &args[2..])
        } else {
            (args[2].to_str().unwrap_or_default(), &args[3..])
        };
        return ExitCode::from(
            slop_secrets::api::run(name, rest, slop_session::api::approval).unwrap_or(78),
        );
    }
    if args.len() == 2 && args[1] == "__inbox" {
        return match slop_session::api::bootstrap() {
            Ok(()) => ExitCode::SUCCESS,
            Err((code, error)) => {
                eprintln!("{error}");
                ExitCode::from(code)
            }
        };
    }
    let words: Vec<String> = args[1..]
        .iter()
        .map_while(|a| a.to_str().map(str::to_owned))
        .collect();
    // Programs read the answer on standard output, so the sentence stands beside it.
    if let Some(note) = renamed(&words) {
        // A closed standard error must not stop the work.
        let _ = writeln!(std::io::stderr(), "{note}");
    }
    let mut root = cli();
    let parsed = root.try_get_matches_from_mut(args).unwrap_or_else(|e| {
        if e.kind() == clap::error::ErrorKind::InvalidSubcommand
            && let Some(names) = names(deepest(&root, &words))
        {
            let _ = e.print();
            eprintln!("\n{names}");
            std::process::exit(e.exit_code());
        }
        e.exit()
    });
    let mut matches = &parsed;
    let mut path = Vec::new();
    while let Some((name, child)) = matches.subcommand() {
        path.push(name);
        matches = child;
    }
    if path == ["remote-stdio"] {
        return remote::dispatch();
    }
    if path == ["commands"] {
        return list::run(&root, parsed.get_flag("json"), matches.get_flag("table"));
    }
    let _ = slop_core::api::planets::SOURCE.set(slop_setup::api::planet_names);
    let _ = slop_core::api::planets::SHIPPED.set(slop_setup::api::shipped_planets);
    if let Some(code) = slop_serve::api::run(&path, matches, env!("SLOP_REVISION")) {
        return code;
    }
    if let Some(code) = slop_tools::api::run(&path, matches) {
        return code;
    }
    if let Some(code) = slop_session::api::run(&path, matches, slop_setup::api::workspace_tree) {
        return code;
    }
    if let Some(code) = slop_spine::api::run(
        &path,
        matches,
        slop_session::api::submit_proof,
        slop_session::api::replace_review_question,
    ) {
        if path == ["spine", "gate"] {
            slop_session::api::flow_event();
        }
        return code;
    }
    if let Some(code) = slop_policy::api::run(&path, matches) {
        return code;
    }
    if let Some(code) = slop_setup::api::run(&path, matches, api::MODULES) {
        return code;
    }
    let name = path.join(" ");
    let raw =
        matches!(path[0], "hook" | "op" | "receive" | "collect") || name == "mainframe obsidian";
    if parsed.get_flag("json") && !raw {
        println!(
            "{}",
            serde_json::json!({"v":1,"ok":false,"exit_code":78,"error":"unavailable","command":name})
        );
    } else {
        eprintln!("ikarus {name} is unavailable in this build");
    }
    ExitCode::from(78)
}

#[test]
fn command_tree_is_consistent() {
    cli().debug_assert();
}
