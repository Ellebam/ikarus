//! Compares an answer with the recorded one. `[...]` in a recorded text stands for any text.

use regex::Regex;
use serde_json::Value;
use std::{path::Path, sync::LazyLock};

const REST: &str = "[...]";

/// Puts fixed words in the place of paths and random values.
pub fn fixed(text: &str, home: &Path) -> String {
    static NUMBERS: LazyLock<[(Regex, &str); 2]> = LazyLock::new(|| {
        let uuid = r"\b[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\b";
        [(uuid, "<uuid>"), (r"\b[0-9a-f]{32,64}\b", "<hex>")]
            .map(|(rule, word)| (Regex::new(rule).unwrap(), word))
    });
    let home = home.to_str().unwrap();
    let text = text.trim_end().replace(home, "<home>");
    NUMBERS.iter().fold(text, |text, (rule, word)| {
        rule.replace_all(&text, *word).into_owned()
    })
}

/// Whether the answer is the recorded one. The order of the keys in JSON does not count.
pub fn same(recorded: &str, actual: &str) -> bool {
    match (json(recorded), json(actual)) {
        (Some(recorded), Some(actual)) => values(&recorded, &actual),
        (None, _) => text(recorded, actual),
        (Some(_), None) => false,
    }
}

fn json(text: &str) -> Option<Value> {
    serde_json::from_str(text)
        .ok()
        .filter(|v: &Value| v.is_object() || v.is_array())
}

fn text(recorded: &str, actual: &str) -> bool {
    let parts: Vec<_> = recorded.split(REST).map(regex::escape).collect();
    Regex::new(&format!(r"(?s)\A{}\z", parts.join(".*")))
        .unwrap()
        .is_match(actual)
}

fn values(recorded: &Value, actual: &Value) -> bool {
    match (recorded, actual) {
        (Value::String(recorded), Value::String(actual)) => text(recorded, actual),
        (Value::String(recorded), _) => recorded == REST,
        (Value::Array(recorded), Value::Array(actual)) => {
            recorded.len() == actual.len() && recorded.iter().zip(actual).all(|(r, a)| values(r, a))
        }
        (Value::Object(recorded), Value::Object(actual)) => {
            let known = recorded.iter().filter(|(key, _)| *key != REST);
            let open = recorded.contains_key(REST);
            (open || recorded.len() == actual.len())
                && known
                    .into_iter()
                    .all(|(key, r)| actual.get(key).is_some_and(|a| values(r, a)))
        }
        _ => recorded == actual,
    }
}

#[test]
fn only_a_marked_part_may_differ() {
    for (recorded, actual, equal) in [
        ("one", "one", true),
        ("one", "one two", false),
        ("one[...]", "one\ntwo", true),
        ("o.e", "one", false),
        (r#"{"a":1,"b":"x"}"#, r#"{"b":"x","a":1}"#, true),
        (r#"{"a":1}"#, r#"{"a":2}"#, false),
        (r#"{"a":1}"#, r#"{"a":1,"b":2}"#, false),
        (r#"{"a":1,"[...]":""}"#, r#"{"a":1,"b":2}"#, true),
        (r#"{"a":1,"[...]":""}"#, r#"{"b":2}"#, false),
        (r#"{"a":"[...]"}"#, r#"{"a":[1]}"#, true),
        (r#"{"a":"x"}"#, r#"{"a":null}"#, false),
        ("[1,2]", "[1]", false),
        ("[]", "", false),
    ] {
        assert_eq!(same(recorded, actual), equal, "{recorded} {actual}");
    }
    let raw = "/h/a 00000000-0000-0000-0000-000000000001 0123456789abcdef0123456789abcdef\n";
    assert_eq!(fixed(raw, Path::new("/h")), "<home>/a <uuid> <hex>");
}
