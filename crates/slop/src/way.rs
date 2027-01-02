//! The way from `ikarus` to the commands of the app. A terminal of Ikarus has it, and one of no app when Ikarus is on
//! this computer. In a terminal of Orca nothing here answers.

use crate::list;
use slop_core::api::{
    OLD,
    app::{
        self, App, Place,
        words::{self, Owner},
    },
    names,
};
use std::{ffi::OsString, os::unix::process::CommandExt, process::ExitCode};

/// The process that handed a call to the app. A handed call keeps its number, so a second pass is seen.
/// The app takes this mark and the next one away when it starts (`typed.ts`), so nothing that it starts has them.
const HOP: &str = "IKARUS_APP_HOP";
/// Lets the help of the app name the command that was typed.
const TYPED: &str = "IKARUS_TYPED";

#[derive(Debug, PartialEq)]
enum Step {
    /// The words are ours, also when they are wrong.
    Ours,
    /// The app gets the words from this one on.
    Hand(usize),
    /// A wrong word or a wrong order, with the sentence that names the right one.
    Say(String),
}
use Step::{Hand, Ours, Say};

fn step(words: &[&str], place: Place) -> Step {
    let option = |word: &&str| word.starts_with('-');
    let Some(&first) = words.first() else {
        return Ours;
    };
    let mut plain = words.iter().copied().filter(|word| !option(word));
    let (named, second) = (plain.next().unwrap_or_default(), plain.next());
    if first == words::APP {
        return match words[1..] {
            [] | ["--help" | "-h" | "--version" | "-v"] => Hand(1),
            [next, ..] if option(&next) => order(words),
            _ => split(&words[1..]).map_or(Hand(1), |name| first_the_words(true, &name)),
        };
    }
    if option(&first) {
        let app = named == words::APP
            || words::of_app_first(named) && words::owner(named, second) == Owner::App
            || has(&all(), named, second) && words::owner(named, second) == Owner::App;
        return if app && place == Place::Inside {
            order(words)
        } else {
            Ours
        };
    }
    let shared = words::SHARED.iter().any(|row| row.0 == first)
        || words::SHORT.iter().any(|row| row.0 == first);
    if place == Place::Outside {
        // What this program knew before keeps its meaning.
        let next = words.get(1).copied().filter(|word| !option(word));
        let new = shared
            && next.is_some()
            && words::owner(first, next) == Owner::App
            && has(&all(), first, next);
        let old = shared || OLD.iter().any(|row| row.0.is_empty() && row.1 == first);
        if old && !new {
            return Ours;
        }
    }
    if first == "browser"
        && place == Place::Inside
        && let Some(word) = second
        && (["start", "run", "code", "close"].contains(&word)
            || ["fill", "check"].contains(&word) && words.contains(&"--step"))
    {
        return Say(format!(
            "`ikarus browser` is the browser of the app here. The sign-in is `ikarus login {word}`."
        ));
    }
    if first == "help"
        && place == Place::Inside
        && let Some(word) = second
    {
        let third = plain.next();
        let whole = third.filter(|_| has(&all(), word, third));
        if words::owner(word, whole) == Owner::App
            && (word == words::APP || words::of_app_first(word))
            || whole.is_some() && words::long(word, whole.unwrap_or_default()).is_some()
        {
            let words: Vec<_> = [Some(word), whole].into_iter().flatten().collect();
            return Say(format!("`ikarus {} --help` explains it.", words.join(" ")));
        }
    }
    // The app has no such word, and our own commands of the group stand there.
    if second == Some("help") && words::SHARED.iter().any(|row| row.0 == first) {
        return Ours;
    }
    if shared {
        let next = words.get(1).copied().filter(|word| !option(word));
        let wrong = next.filter(|_| !has(&all(), first, next));
        let group = || {
            let mut below = all();
            below.retain(|name| name.split(' ').next() == Some(first));
            below
                .into_iter()
                .filter_map(|name| name.split(' ').nth(1).map(str::to_owned))
        };
        if let Some(right) = wrong.and_then(|word| words::meant(word, group())) {
            return unknown(
                &format!("{first} {}", wrong.unwrap_or_default()),
                &format!("{first} {right}"),
            );
        }
    }
    if words::owner(first, second) == Owner::Ours {
        return Ours;
    }
    if let Some(name) = split(words) {
        return first_the_words(false, &name);
    }
    if !shared && !words::of_app_first(first) {
        let firsts = all()
            .into_iter()
            .filter_map(|name| name.split(' ').next().map(str::to_owned))
            .chain([words::APP.to_owned()]);
        if let Some(right) = words::meant(first, firsts) {
            return unknown(first, &right);
        }
    }
    Hand(0)
}

/// Every command behind `ikarus`, ours and those of the app.
fn all() -> Vec<String> {
    let ours = list::tables().map(|command| command.path.join(" "));
    ours.chain(words::of_app()).collect()
}

fn has(names: &[String], first: &str, second: Option<&str>) -> bool {
    names.iter().any(|name| {
        let mut words = name.split(' ');
        words.next() == Some(first) && words.next() == second
    })
}

fn unknown(wrong: &str, right: &str) -> Step {
    Say(format!(
        "There is no `ikarus {wrong}`. Did you mean `ikarus {right}`?"
    ))
}

/// Every name that the app takes, also the short ones of its browser.
fn of_app() -> Vec<String> {
    let short = words::commands().filter_map(|name| name.strip_prefix("browser "));
    let long = words::commands().chain(short).map(str::to_owned);
    long.chain(words::of_app()).collect()
}

/// The command whose words have an option between them. A command of the app has one spelling behind `ikarus`.
fn split(words: &[&str]) -> Option<String> {
    let at = words.iter().position(|word| word.starts_with('-'))?;
    let (lead, rest) = words.split_at(at);
    let typed = of_app().into_iter().filter(|name| {
        let name: Vec<_> = name.split(' ').collect();
        let mut rest = rest.iter();
        name.len() > at
            && name.starts_with(lead)
            && name[at..].iter().all(|word| rest.any(|next| next == word))
    });
    // The first of the longest ones, because a shorter command can begin with the same words.
    typed.min_by_key(|name| std::cmp::Reverse(name.split(' ').count()))
}

/// The words at the start that name a command or a group. Any other word can be private text.
fn shown(words: &[&str]) -> String {
    let names: Vec<_> = all().into_iter().chain(of_app()).collect();
    let known = |words: &[&str]| {
        names.iter().any(|name| {
            let mut name = name.split(' ');
            words.iter().all(|word| name.next() == Some(word))
        })
    };
    let count = (1..=words.len())
        .take_while(|n| known(&words[..*n]))
        .count();
    words[..count].join(" ")
}

fn first_the_words(app: bool, command: &str) -> Step {
    let app = if app { "app " } else { "" };
    Say(format!(
        "The command comes first and its options after it: `ikarus {app}{command} [options]`."
    ))
}

/// A rule reads a command from its start, so an option before the word would hide it. The values of options stand among
/// the words, so the longest command counts.
fn order(words: &[&str]) -> Step {
    let plain: Vec<_> = words
        .iter()
        .copied()
        .filter(|word| !word.starts_with('-'))
        .collect();
    let app = plain.first() == Some(&words::APP);
    let plain = &plain[usize::from(app)..];
    let found = (0..plain.len()).map(|at| shown(&plain[at..]));
    let longest = found
        .rev()
        .max_by_key(|name| name.split_whitespace().count());
    let named = longest.filter(|name| !name.is_empty());
    first_the_words(app, named.as_deref().unwrap_or("<command>"))
}

/// Why this session must not use the names of the app behind `ikarus`. No rule of it would hold a refused command back.
fn unruled(app: &App, place: Place, old: &str) -> String {
    let instead = match place {
        Place::Inside => format!("Use `{old}`."),
        Place::Outside => format!("Start it again in a terminal of {}.", app.name),
    };
    format!(
        "The rules of this session do not know the commands of the app behind `ikarus`, because it began before or in Orca. {instead}"
    )
}

/// Becomes the command of the app. It comes back only with a sentence about what stopped it.
fn hand(app: &App, place: Place, args: &[OsString], words: &[&str]) -> String {
    let long = match words {
        [first, second, ..] => words::long(first, second),
        _ => None,
    };
    let old = format!("{} {}", app.command(), long.unwrap_or_else(|| shown(words)));
    let old = old.trim_end();
    if !names::app_known() {
        return unruled(app, place, old);
    }
    let program = app::stand_in().unwrap_or_else(|| app.program().into());
    let numbers = [std::process::id(), std::os::unix::process::parent_id()];
    let hop = std::env::var(HOP).ok().and_then(|text| text.parse().ok());
    if hop.is_some_and(|hop| numbers.contains(&hop)) {
        return format!(
            "The command of {} leads back to `ikarus`, so this call ends here. Install {0} again.",
            app.name
        );
    }
    let mut command = app.start(&program);
    if args.is_empty() {
        command.arg("--help");
    }
    let error = command
        .args(args)
        .env(HOP, numbers[0].to_string())
        .env(TYPED, "1")
        .exec();
    format!(
        "The command of {} did not start from {}: {error}. Use `{old}` in its terminal.",
        app.name,
        program.to_string_lossy()
    )
}

/// Answers a call that is for the app. Nothing when the words are ours.
pub fn go(args: &[OsString]) -> Option<ExitCode> {
    let (app, place) = app::behind()?;
    let words: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
    let words: Vec<_> = words.iter().map(AsRef::as_ref).collect();
    let text = match step(&words, place) {
        Ours => return None,
        Hand(from) => {
            if names::app_known()
                && let [group, "--help" | "-h"] = words[..]
                && let Some((_, ours)) = words::SHARED.iter().find(|row| row.0 == group)
            {
                println!(
                    "`ikarus {group} help` explains {}, which are not of the app.\n",
                    ours.join(", ")
                );
            }
            hand(app, place, &args[from..], &words[from..])
        }
        Say(text) => text,
    };
    eprintln!("{text}");
    Some(ExitCode::from(2))
}

/// What the help of a group of ours says about the commands that the app adds to it.
pub fn added(group: &str) -> Option<String> {
    app::behind()?;
    let (_, _, ends) = words::SHORT.iter().find(|row| row.0 == group)?;
    Some(format!(", and of the app {}", ends.join(", ")))
}

#[test]
fn each_call_goes_its_way() {
    use Place::{Inside, Outside};
    let say = |text: &str| Say(text.to_owned());
    for (line, inside, outside) in [
        ("", Ours, Ours),
        ("--version", Ours, Ours),
        ("--help", Ours, Ours),
        ("deliver --cwd x", Ours, Ours),
        ("terminal list --json", Hand(0), Hand(0)),
        ("app terminal list", Hand(1), Hand(1)),
        ("app", Hand(1), Hand(1)),
        ("app --help", Hand(1), Hand(1)),
        ("app check", Hand(1), Hand(1)),
        ("check", Ours, Ours),
        ("mail check --run x", Hand(0), Hand(0)),
        ("mail send --to x", Ours, Ours),
        ("mail", Ours, Ours),
        ("worker start", Hand(0), Hand(0)),
        ("worker watch", Ours, Ours),
        ("account status", Ours, Ours),
        ("account --json status", Ours, Ours),
        ("account list", Hand(0), Hand(0)),
        ("account", Hand(0), Ours),
        ("serve", Hand(0), Ours),
        ("serve --port 0", Hand(0), Ours),
        ("serve board", Ours, Ours),
        ("workspace remove x", Ours, Ours),
        ("workspace cleanup preview", Hand(0), Hand(0)),
        ("browser check", Hand(0), Ours),
        ("browser snapshot", Hand(0), Ours),
        ("click --element x", Hand(0), Hand(0)),
        ("cellar search x", Ours, Ours),
        ("bloom build", Ours, Ours),
        ("something-new x", Hand(0), Hand(0)),
        ("app something-new", Hand(1), Hand(1)),
        ("--json deliver", Ours, Ours),
        ("--json account status", Ours, Ours),
        ("__inbox x", Ours, Ours),
        // Another group has a word like that, this one has not.
        ("workspace lst", Hand(0), Ours),
        // The value of an option is no wrong word.
        ("mail --to chek", Ours, Ours),
        ("workspace help", Ours, Ours),
        ("terminal help", Hand(0), Hand(0)),
        ("help account status", Ours, Ours),
        ("serve --port 0 --json", Hand(0), Ours),
        ("pair --json", Hand(0), Hand(0)),
        ("terminal --help", Hand(0), Hand(0)),
        ("terminal send --text list", Hand(0), Hand(0)),
    ] {
        let words: Vec<_> = line.split_whitespace().collect();
        assert_eq!(step(&words, Inside), inside, "{line} inside");
        assert_eq!(step(&words, Outside), outside, "{line} outside");
    }
    for (line, text) in [
        (
            "--json terminal send --text secret",
            "The command comes first and its options after it: `ikarus terminal send [options]`.",
        ),
        (
            "app --json terminal send",
            "The command comes first and its options after it: `ikarus app terminal send [options]`.",
        ),
        (
            "--json app terminal send",
            "The command comes first and its options after it: `ikarus app terminal send [options]`.",
        ),
        (
            "--json mail check",
            "The command comes first and its options after it: `ikarus mail check [options]`.",
        ),
        (
            "app --text secret terminal send",
            "The command comes first and its options after it: `ikarus app terminal send [options]`.",
        ),
        (
            "--json status secret",
            "The command comes first and its options after it: `ikarus status [options]`.",
        ),
        (
            "--title app secret",
            "The command comes first and its options after it: `ikarus app <command> [options]`.",
        ),
        (
            "app -V",
            "The command comes first and its options after it: `ikarus app <command> [options]`.",
        ),
        (
            "terminal --json send --text secret",
            "The command comes first and its options after it: `ikarus terminal send [options]`.",
        ),
        (
            "terminal --text secret send",
            "The command comes first and its options after it: `ikarus terminal send [options]`.",
        ),
        (
            "app terminal --json send",
            "The command comes first and its options after it: `ikarus app terminal send [options]`.",
        ),
        (
            "mail --json check",
            "The command comes first and its options after it: `ikarus mail check [options]`.",
        ),
        (
            "pair --json revoke",
            "The command comes first and its options after it: `ikarus pair revoke [options]`.",
        ),
        (
            "bot item --json set",
            "The command comes first and its options after it: `ikarus bot item set [options]`.",
        ),
        // A shorter command begins with the same words.
        (
            "workspace cleanup --json rules set",
            "The command comes first and its options after it: `ikarus workspace cleanup rules set [options]`.",
        ),
        (
            "app bot --json chats close",
            "The command comes first and its options after it: `ikarus app bot chats close [options]`.",
        ),
        (
            "tab --json close",
            "The command comes first and its options after it: `ikarus tab close [options]`.",
        ),
        ("help app", "`ikarus app --help` explains it."),
        ("help mail check", "`ikarus mail check --help` explains it."),
        (
            "ap status",
            "There is no `ikarus ap`. Did you mean `ikarus app`?",
        ),
        (
            "browser start x",
            "`ikarus browser` is the browser of the app here. The sign-in is `ikarus login start`.",
        ),
        (
            "browser fill --step 1",
            "`ikarus browser` is the browser of the app here. The sign-in is `ikarus login fill`.",
        ),
        ("help terminal", "`ikarus terminal --help` explains it."),
        (
            "mail chek",
            "There is no `ikarus mail chek`. Did you mean `ikarus mail check`?",
        ),
        (
            "workspace remov x",
            "There is no `ikarus workspace remov`. Did you mean `ikarus workspace remove`?",
        ),
        (
            "temrinal list",
            "There is no `ikarus temrinal`. Did you mean `ikarus terminal`?",
        ),
        (
            "delivr",
            "There is no `ikarus delivr`. Did you mean `ikarus deliver`?",
        ),
    ] {
        let words: Vec<_> = line.split_whitespace().collect();
        assert_eq!(step(&words, Inside), say(text), "{line}");
    }
}

#[test]
fn a_sentence_shows_the_command_and_no_other_word() {
    for (line, text) in [
        ("terminal send --text secret", "terminal send"),
        ("worker keep-open secret", "worker keep-open"),
        ("terminal /home/secret", "terminal"),
        ("terminal sEcret", "terminal"),
        ("terminal -x", "terminal"),
    ] {
        let words: Vec<_> = line.split_whitespace().collect();
        assert_eq!(shown(&words), text);
    }
}

#[test]
fn a_session_without_the_names_gets_a_way_that_works_where_it_stands() {
    let app = App::new("Second", "/opt/second/bin/second", "second", ".second/bots");
    for (place, end) in [
        (Place::Inside, "Use `second terminal send`."),
        (Place::Outside, "Start it again in a terminal of Second."),
    ] {
        assert!(unruled(&app, place, "second terminal send").ends_with(end));
    }
}

#[test]
fn a_command_of_ours_never_goes_to_the_app_unless_the_table_says_so() {
    for command in list::tables() {
        let words = command.path;
        let expected = match words::owner(words[0], words.get(1).copied()) {
            Owner::Ours => Ours,
            Owner::App => panic!("{words:?} belongs to the app"),
        };
        for place in [Place::Inside, Place::Outside] {
            if words[0] != "help" {
                assert_eq!(step(words, place), expected, "{words:?} {place:?}");
            }
        }
    }
}
