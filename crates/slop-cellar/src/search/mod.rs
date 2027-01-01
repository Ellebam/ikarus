//! One question over the notes that the asking planet may read. No other note is opened or listed.
use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[Command {
    path: &["cellar", "search"],
    help: "Find notes by words, the best note first.",
    on: On::Any,
    flags: &[("field", 1, "One more project whose notes are searched")],
}];

mod notes;
mod planet;
mod rank;

use crate::repo::{Error, Result, fail, usage};
use slop_core::{
    config::{Config, Source},
    paths::Paths,
};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

/// Folders with the notes of everybody.
const SHARED: &[&str] = &["knowledge", "_system"];

fn words(args: &[&str]) -> Result<(Option<String>, Vec<String>)> {
    let wrong = || {
        Error(
            2,
            "give words to search for, and only --field <name> as an option".into(),
        )
    };
    let (mut field, mut text, mut args) = (None, Vec::new(), args.iter());
    while let Some(arg) = args.next() {
        match *arg {
            "--" => text.extend(args.by_ref().copied()),
            "--field" if field.is_none() => {
                field = Some(args.next().ok_or_else(wrong)?.to_string());
            }
            word if word.starts_with('-') => return Err(wrong()),
            word => text.push(word),
        }
    }
    let terms = rank::terms(&text);
    if terms.is_empty() {
        return Err(wrong());
    }
    Ok((field, terms))
}

/// Whether `root` is a part of the configured or of other notes, where a closed field could have the look of a shared
/// folder.
fn inside(root: &Path, configured: &Path) -> bool {
    root.ancestors().skip(1).any(|p| {
        let shared = || SHARED.iter().any(|d| p.join(d).is_dir());
        p == configured
            || p.join("fields/_INDEX.md").exists()
            || root.starts_with(p.join("fields")) && shared()
    })
}

/// Whether a question may look at this place. Each folder on the way to it counts, from the top, because a link below
/// a closed field leads to other notes but tells what is in the field.
fn allowed(place: &Path, configured: &Path) -> bool {
    let configured = crate::repo::resolved(configured);
    let open = |p: &Path| {
        crate::repo::resolved(p).is_ok_and(|p| !inside(&p, configured.as_deref().unwrap_or(&p)))
    };
    std::path::absolute(place).is_ok_and(|p| {
        let mut steps: Vec<_> = p.ancestors().collect();
        steps.reverse();
        steps.into_iter().all(open)
    })
}

pub(crate) fn run(paths: &Paths, args: &[&str]) -> Result<String> {
    let (field, terms) = words(args)?;
    let place = std::env::var("SLOP_CELLAR").ok();
    let config = Config::load(paths, place.as_deref().map(|v| ("SLOP_CELLAR", v)))?;
    let root = config.get("paths.cellar").and_then(|v| v.as_str());
    let root = PathBuf::from(root.ok_or_else(usage)?);
    let unset = config.source("paths.cellar") == Some(Source::Default);
    let off = config.get("features.mainframe").and_then(|v| v.as_bool()) == Some(false);
    if off || unset && !root.try_exists()? {
        return Ok("the mainframe is off, go on without notes\n".into());
    }
    let configured = Config::load(paths, None::<(&str, &str)>)?;
    let configured = configured.get("paths.cellar").and_then(|v| v.as_str());
    let configured = Path::new(configured.ok_or_else(usage)?);
    // The same words whether such a place exists or not, so this comes before the look at it.
    if !allowed(&root, configured) {
        return Err(fail(
            "this place cannot be searched, give the main folder of the notes",
        ));
    }
    let root = crate::repo::existing(&root, paths)?;
    root.read_dir()
        .map_err(|_| fail("cannot read the folder of the notes"))?;
    let home = std::env::var_os("HOME").ok_or_else(usage)?;
    let (asker, changed) = match planet::asking(paths, Path::new(&home), &std::env::current_dir()?)
    {
        Ok(asker) => (Some(asker), None),
        Err(changed) => (None, changed),
    };
    let known = asker.is_some();
    let planet::Asker { planets, all } = asker.unwrap_or_default();
    let project = known && field.iter().any(|name| planet::open(&root).contains(name));
    if let Some(name) = &field
        && !(project || planets.contains(name) || all && planet::exists(paths, &root, name))
    {
        // The same words for a closed, an unlisted and a missing field.
        let why = changed.map_or(String::new(), |why| format!(", {why}"));
        return Err(fail(&format!("this field is not open here{why}")));
    }
    let mut fields: Vec<_> = field.iter().collect();
    // A named planet stands alone, so that two clients never meet in one answer.
    if let [only] = &planets[..]
        && (project || field.is_none())
        && !fields.contains(&only)
    {
        fields.push(only);
    }
    let mut dirs: Vec<_> = SHARED.iter().map(|d| d.to_string()).collect();
    dirs.extend(fields.iter().map(|name| format!("fields/{name}")));
    let (notes, unread) = notes::read(&root, &dirs);
    if unread > 0 {
        let mut err = std::io::stderr();
        let plural = if unread == 1 {
            "note or folder"
        } else {
            "notes or folders"
        };
        let _ = writeln!(err, "{unread} {plural} could not be read");
    }
    let mut out = rank::answer(&notes, &terms);
    if out.is_empty() {
        out.push_str("no note found, try other words\n");
    }
    if fields.is_empty() {
        let why = changed.as_deref().unwrap_or(if known {
            "name one planet or project with --field <name>"
        } else {
            "because this folder belongs to no planet"
        });
        out.push_str(&format!("only the shared notes were searched, {why}\n"));
    }
    Ok(out)
}
