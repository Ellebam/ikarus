//! The display names of the planets. Each computer reads them from its own planet files.
use crate::receive::snapshot::text;
use serde_json::Value;
pub(crate) use slop_core::api::planets::Names;
use slop_core::api::planets::{clash, installed, visible};
use std::sync::Mutex;

/// More planets than one computer has. The limit keeps a snapshot small.
const LIMIT: usize = 200;

/// The names of this computer. A file that cannot be read now keeps the last names, and the log says so once.
pub(crate) fn own() -> Names {
    static KEPT: Mutex<(Names, String)> = Mutex::new((Names::new(), String::new()));
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    match installed() {
        Ok(names) => *kept = (names, String::new()),
        Err(e) => {
            let why = e.to_string();
            if kept.1 != why {
                eprintln!("Cannot read the display names of the planets: {why}");
                kept.1 = why;
            }
        }
    }
    kept.0.clone()
}

/// The valid rows of a table from another computer or from the settings.
pub(crate) fn names(table: &Value) -> Names {
    let rows = table.as_object().into_iter().flatten();
    rows.filter(|(key, name)| super::ikarus::planet_key(key) && visible(text(name)))
        .take(LIMIT)
        .map(|(key, name)| (key.clone(), text(name).to_owned()))
        .collect()
}

/// One table from several sources, and every clash in words. The first source that names a planet wins,
/// so the order alone decides and never the time of a snapshot.
pub(crate) fn join<'a>(
    sources: impl IntoIterator<Item = (&'a str, Names)>,
) -> (Names, Vec<String>) {
    let mut all = Names::new();
    let mut from = std::collections::BTreeMap::new();
    let mut clashes = vec![];
    for (source, names) in sources {
        for (key, name) in names {
            if let Some(first) = all.get(&key) {
                if *first != name {
                    clashes.push(format!(
                        "planet {key:?} is {first:?} in {} and {name:?} in {source}. The first one shows.",
                        from[&key]
                    ));
                }
                continue;
            }
            let mut next = all.clone();
            next.insert(key.clone(), name.clone());
            if let Some(why) = clash(&next, |word| next.contains_key(word)) {
                clashes.push(format!(
                    "{source} names planet {key:?} {name:?}, which does not show, because {why}"
                ));
                continue;
            }
            all = next;
            from.insert(key, source);
        }
    }
    (all, clashes)
}

#[test]
fn the_order_of_the_sources_decides_and_every_clash_is_named() {
    let of = |rows: &[(&str, &str)]| -> Names {
        rows.iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect()
    };
    let (names, clashes) = join([
        ("alpha", of(&[("garden", "The Garden")])),
        (
            "beta",
            of(&[
                ("garden", "Old Garden"),
                ("shed", "THE GARDEN"),
                ("yard", "Yard"),
            ]),
        ),
        ("gamma", of(&[("yard", "Yard"), ("pond", "Yard")])),
    ]);
    assert_eq!(names, of(&[("garden", "The Garden"), ("yard", "Yard")]));
    assert_eq!(
        clashes,
        [
            "planet \"garden\" is \"The Garden\" in alpha and \"Old Garden\" in beta. The first one shows.",
            "beta names planet \"shed\" \"THE GARDEN\", which does not show, because the planets \"garden\" and \"shed\" have the same display name \"THE GARDEN\".",
            "gamma names planet \"pond\" \"Yard\", which does not show, because the display name \"Yard\" of planet \"pond\" is the key of the planet \"yard\".",
        ]
    );
}

#[test]
fn a_wrong_row_of_another_computer_is_left_out() {
    let table = serde_json::json!({"garden":"The Garden","Shed":"x","yard":" y","pond":7,"lake":"a\u{202e}b"});
    assert_eq!(names(&table).len(), 1);
    assert!(names(&Value::Null).is_empty());
}
