//! One question over the notes that the asking planet may read. No other note is opened or listed.
use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[Command {
    path: &["cellar", "search"],
    help: "Find notes by words, the best note first.",
    on: On::Any,
    flags: &[("field", 1, "One more project whose notes are searched")],
}];

mod index;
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
    let configured = crate::repo::resolved(Path::new(configured.ok_or_else(usage)?));
    // The same words whether such a place exists or not, so this comes before the look at it.
    if !crate::repo::resolved(&root)
        .is_ok_and(|root| !inside(&root, configured.as_deref().unwrap_or(&root)))
    {
        return Err(fail(
            "this place cannot be searched, give the main folder of the notes",
        ));
    }
    let root = crate::repo::existing(&root, paths)?;
    root.read_dir()
        .map_err(|_| fail("cannot read the folder of the notes"))?;
    let planet = planet::asking(&std::env::current_dir()?);
    let open = |name: &String| {
        planet.is_some() && (Some(name) == planet.as_ref() || planet::open(&root).contains(name))
    };
    if let Some(name) = &field
        && !open(name)
    {
        // The same words for a closed, an unlisted and a missing field.
        return Err(fail("this field is not open here"));
    }
    let mut sets = vec![(
        "shared.json".to_owned(),
        SHARED.iter().map(|d| d.to_string()).collect(),
    )];
    let mut fields: Vec<_> = planet.iter().chain(&field).collect();
    fields.dedup();
    for name in fields {
        sets.push((format!("field-{name}.json"), vec![format!("fields/{name}")]));
    }
    let store = index::Store::open(&paths.state().join("search"), &root);
    let (mut notes, mut unread, mut unsaved) = (Vec::new(), 0, None);
    for (file, dirs) in &sets {
        let found = index::refresh(&store, file, &root, dirs);
        notes.extend(found.notes);
        unread += found.unread;
        unsaved = unsaved.or(found.unsaved);
    }
    let mut err = std::io::stderr();
    if unread > 0 {
        let plural = if unread == 1 {
            "note or folder"
        } else {
            "notes or folders"
        };
        let _ = writeln!(err, "{unread} {plural} could not be read");
    }
    if let Some(cause) = unsaved {
        let _ = writeln!(err, "the index could not be saved: {cause}");
    }
    let mut out = rank::answer(&notes, &terms);
    if out.is_empty() {
        out.push_str("no note found, try other words\n");
    }
    if planet.is_none() {
        out.push_str(
            "only the shared notes were searched, because this folder belongs to no planet\n",
        );
    }
    Ok(out)
}
