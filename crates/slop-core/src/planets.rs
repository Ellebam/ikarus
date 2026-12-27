//! The names that a person reads for the planets, by planet key. The key stays the name in every other place.
use crate::validate::is_slug;
use regex::Regex;
use std::{
    collections::BTreeMap,
    io,
    sync::{LazyLock, OnceLock},
};

pub type Names = BTreeMap<String, String>;

/// Reads the planet files of this computer. The program sets it at the start, because the crate that knows the shipped planets is not below every reader.
pub static SOURCE: OnceLock<fn() -> io::Result<Names>> = OnceLock::new();

/// The folder of each shipped planet, with its declaration or nothing for a base.
pub type Shipped = BTreeMap<&'static str, &'static [u8]>;

/// The shipped planets, which a launch reads beside the private ones. Set like `SOURCE`.
pub static SHIPPED: OnceLock<fn() -> Shipped> = OnceLock::new();

/// The display names in the planet files of this computer.
pub fn installed() -> io::Result<Names> {
    SOURCE.get().map_or_else(|| Ok(Names::new()), |read| read())
}

static VISIBLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\P{C}{1,40}$").unwrap());

/// 1 to 40 visible characters without a space at the ends.
pub fn visible(name: &str) -> bool {
    name == name.trim() && VISIBLE.is_match(name)
}

/// Two names with the same result read the same, in capitals too, because the map writes capitals.
fn same(name: &str) -> String {
    name.to_lowercase().to_uppercase().to_lowercase()
}

/// Why these names cannot stand side by side. `key` says whether a word is the key of a planet.
pub fn clash(names: &Names, key: impl Fn(&str) -> bool) -> Option<String> {
    let mut seen = BTreeMap::new();
    for (planet, name) in names {
        let same = same(name);
        if let Some(first) = seen.insert(same.clone(), planet) {
            return Some(format!(
                "the planets {first:?} and {planet:?} have the same display name {name:?}."
            ));
        }
        if same != *planet && key(&same) {
            return Some(format!(
                "the display name {name:?} of planet {planet:?} is the key of the planet {same:?}."
            ));
        }
    }
    None
}

/// The first part of a new worker name. "The Garden" gives `the-garden`.
/// A name with other letters than a to z has no such spelling, so the key stays.
pub fn spelling(key: &str, name: Option<&str>) -> String {
    let Some(name) = name else {
        return key.into();
    };
    if name.chars().any(|c| !c.is_ascii() && c.is_alphanumeric()) {
        return key.into();
    }
    let words = name.split(|c: char| !c.is_ascii_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    let start = words.join("-").to_ascii_lowercase();
    if is_slug(&start, 64) {
        start
    } else {
        key.into()
    }
}

/// Whether the worker belongs to the planet by its name alone, in the spelling of the key or of the
/// display name. Only for a worker whose saved state is gone.
pub fn owns(key: &str, name: Option<&str>, worker: &str) -> bool {
    [key, &spelling(key, name)].iter().any(|start| {
        worker
            .strip_prefix(*start)
            .is_some_and(|rest| rest.starts_with('-'))
    })
}

#[test]
fn a_worker_name_starts_with_the_display_name() {
    for (name, start) in [
        (Some("The Garden"), "the-garden"),
        (Some("R&D / Lab 2"), "r-d-lab-2"),
        (Some("Café"), "garden"),
        (Some("!!!"), "garden"),
        (None, "garden"),
    ] {
        assert_eq!(spelling("garden", name), start, "{name:?}");
    }
    for worker in ["garden-1-a", "the-garden-1-a"] {
        assert!(owns("garden", Some("The Garden"), worker));
    }
    // A key without a display name stays exact, also with hyphens that no spelling has.
    assert_eq!(spelling("green--house", None), "green--house");
    assert!(!owns("garden", None, "the-garden-1-a"));
    assert!(!owns("garden", Some("The Garden"), "gardens-1-a"));
}
