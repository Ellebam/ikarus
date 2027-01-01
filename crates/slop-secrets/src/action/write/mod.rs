use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[
    Command {
        path: &["action", "jira-write"],
        help: "Only through the agent tool's native integration",
        on: On::Any,
        flags: &[],
    },
    Command {
        path: &["action", "confluence-write"],
        help: "Only through the agent tool's native integration",
        on: On::Any,
        flags: &[],
    },
];

mod compare;
mod edit;
#[cfg(test)]
mod tests;

use super::{
    profile::{INVALID, hash, issue, number},
    transport::Result,
};
use regex::Regex;
use serde_json::{Value, json};
use slop_core::api::hex;
use std::sync::LazyLock;

static TIMESTAMP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}[+-]\d{4}$").unwrap());
static PROJECT_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[A-Z][A-Z0-9_]{0,254}$").unwrap());
static FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^(?:description|environment|customfield_[0-9]{1,10})$").unwrap());
const RESPONSE: &str = "RESPONSE_INVALID";
const CHANGED: &str = "CONTENT_CHANGED";
const SELECTOR: &str = "SELECTOR_UNAVAILABLE";
const TITLE: &str = "TITLE_DIFFERS: the page or ticket has another title, nothing was sent";
const NO_TEXT: &str = "FIELD_IS_NOT_TEXT: this field holds no text now, nothing was sent";
const INCOMPLETE: &str = "WRITE_INCOMPLETE";
const READ_BACK: &[&str] = &[
    "same",
    "sent, but the text differs here, do not send it again",
    "sent, but it could not be read back, do not send it again",
];
const MAX_TARGETS: usize = 3;
const LIMIT: usize = 32768;

/// A reason to stop before anything was sent. Every other failure keeps its text to itself.
pub(super) fn stop(code: &str) -> Option<&'static str> {
    let own = [CHANGED, SELECTOR, TITLE, NO_TEXT];
    let all = own.iter().chain(edit::STOPS);
    all.copied().find(|&c| c == code)
}

/// The form that changes an exact text, from its arguments. A page has no field.
struct Exact<'a> {
    field: Option<&'a str>,
    title: &'a str,
    changes: &'a str,
}
fn exact(a: &[String]) -> Option<Exact<'_>> {
    let (field, title, changes) = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [
            "--change-page",
            _,
            "--title",
            title,
            "--changes",
            changes,
            "--if-version",
            _,
        ] => (None, title, changes),
        [
            "--change",
            _,
            "--field",
            field,
            "--title",
            title,
            "--changes",
            changes,
            "--if-updated",
            _,
        ] if FIELD.is_match(field) => (Some(field), title, changes),
        _ => return None,
    };
    Some(Exact {
        field,
        title,
        changes,
    })
}
impl Exact<'_> {
    fn text<'d>(&self, doc: &'d Value) -> Result<&'d str> {
        match self.field {
            Some(field) => doc["fields"][field].as_str().ok_or(NO_TEXT),
            None => doc["body"]["storage"]["value"].as_str().ok_or(RESPONSE),
        }
    }
    fn query(&self) -> String {
        match self.field {
            Some(field) => format!("fields=updated,summary,{field}"),
            None => "expand=version,space,body.storage".into(),
        }
    }
    /// The full new text, built from the current one.
    fn build(&self, doc: &Value) -> Result<String> {
        let (title, format) = match self.field {
            Some(_) => (&doc["fields"]["summary"], edit::Format::Wiki),
            None => (&doc["title"], edit::Format::Storage),
        };
        if title != self.title {
            return Err(TITLE);
        }
        edit::build(&format, self.text(doc)?, &edit::parse(self.changes)?)
    }
}

/// A label and a text for each line.
type Lines = Vec<(String, String)>;
/// What a person approves: the command and, for an exact change, one labelled line for each text.
/// Another view of the change needs only this list.
pub(super) fn shown(action: &str, a: &[String]) -> Result<(Vec<String>, Lines)> {
    let mut command = vec!["ikarus".into(), "action".into(), action.into()];
    let Some(form) = exact(a) else {
        command.extend_from_slice(a);
        return Ok((command, vec![]));
    };
    let hidden = |flag: &String| flag == "--title" || flag == "--changes";
    for pair in a.chunks(2).filter(|pair| !hidden(&pair[0])) {
        command.extend_from_slice(pair);
    }
    let changes = edit::parse(form.changes)?;
    let mut lines = vec![("Title".to_owned(), form.title.to_owned())];
    for (i, change) in changes.iter().enumerate() {
        let mut line = |label: &str, text: &str| {
            let label = if changes.len() == 1 {
                label.to_owned()
            } else {
                format!("{}. {label}", i + 1)
            };
            lines.push((label, text.to_owned()));
        };
        for name in &change.context {
            line("In", name);
        }
        if !change.after.is_empty() {
            line("After", &change.after);
        }
        match (change.old.as_str(), change.new.as_str()) {
            ("", new) => line("Insert", new),
            (old, "") => line("Remove", old),
            (old, new) => {
                line("Old", old);
                line("New", new);
            }
        }
    }
    Ok((command, lines))
}

/// The same search and the same checks as before a write, on an answer that was read earlier.
pub(super) fn dry(action: &str, a: &[String], doc: &Value) -> Result<()> {
    validate(action, a)?;
    let form = exact(a).ok_or(INVALID)?;
    let guard = a.last().ok_or(INVALID)?;
    unchanged(action == "jira-write", doc, &a[1], guard)?;
    form.build(doc).map(|_| ())
}

fn items(body: &str) -> Result<Vec<Value>> {
    let value: Value = serde_json::from_str(body).map_err(|_| INVALID)?;
    let entries = match value {
        Value::Array(a) => a,
        v => vec![v],
    };
    if entries.is_empty() || entries.len() > MAX_TARGETS || !entries.iter().all(Value::is_object) {
        return Err(INVALID);
    }
    Ok(entries)
}
fn timestamp(input: &str) -> bool {
    TIMESTAMP.is_match(input) && input.is_ascii()
}
pub(super) fn validate(action: &str, a: &[String]) -> Result<()> {
    if a.len() < 4
        || a.iter().any(|s| {
            s.trim().is_empty() || s.contains(|c: char| c.is_control() && !matches!(c, '\n' | '\t'))
        })
        || a.iter().map(|s| s.chars().count()).sum::<usize>() > LIMIT
    {
        return Err(INVALID);
    }
    let jira = action == "jira-write";
    let forms = match (action, a[0].as_str()) {
        ("jira-write", "--create")
            if a.len() == 4 && a[2] == "--fields" && PROJECT_KEY.is_match(&a[1]) =>
        {
            return items(&a[3]).map(|_| ());
        }
        ("confluence-write", "--create-page")
            if a.len() == 4 && a[2] == "--pages" && number(&a[1]) =>
        {
            for p in items(&a[3])? {
                if p.as_object().unwrap().len() != 2
                    || ["title", "body"]
                        .iter()
                        .any(|k| p[k].as_str().is_none_or(|s| s.trim().is_empty()))
                {
                    return Err(INVALID);
                }
            }
            return Ok(());
        }
        ("jira-write", "--update")
            if serde_json::from_str::<Value>(&a[3]).is_ok_and(|v| v.is_object()) =>
        {
            "--fields"
        }
        ("jira-write", "--comment") | ("confluence-write", "--update-page" | "--comment-page") => {
            "--body"
        }
        ("jira-write", "--transition") => "--to",
        ("jira-write", "--change") | ("confluence-write", "--change-page") => {
            edit::parse(exact(a).ok_or(INVALID)?.changes)?;
            guarded(a, jira)?;
            // One approval is for one page or ticket.
            return (targets(a).len() == 1).then_some(()).ok_or(INVALID);
        }
        ("jira-write", "--link")
            if a.len() == 8
                && a[4] == "--to-issue"
                && issue(&a[1])
                && issue(&a[5])
                && a[1] != a[5] =>
        {
            "--type"
        }
        _ => return Err(INVALID),
    };
    let link = forms == "--type";
    if a[2] != forms
        || a.len() != if link { 8 } else { 6 }
        || a[a.len() - 2] != if jira { "--if-updated" } else { "--if-version" }
    {
        return Err(INVALID);
    }
    guarded(a, jira)
}
fn guarded(a: &[String], jira: bool) -> Result<()> {
    let keys = targets(a);
    let guards = a.last().unwrap().split(',').collect::<Vec<_>>();
    if keys.len() > MAX_TARGETS
        || keys.len() != guards.len()
        || keys.iter().enumerate().any(|(i, k)| {
            keys[..i].contains(k)
                || if jira {
                    !issue(k) || !timestamp(guards[i])
                } else {
                    !number(k) || guards[i].len() > 10 || !number(guards[i])
                }
        })
    {
        return Err(INVALID);
    }
    Ok(())
}
fn targets(a: &[String]) -> Vec<&str> {
    if a[0] == "--link" {
        vec![&a[1], &a[5]]
    } else {
        a[1].split(',').collect()
    }
}
fn storage(body: &str) -> Value {
    json!({"storage":{"value":body,"representation":"storage"}})
}
fn updated(doc: &Value, key: &str) -> Result<String> {
    if doc["key"] != key {
        return Err(RESPONSE);
    }
    doc["fields"]["updated"]
        .as_str()
        .filter(|s| timestamp(s))
        .map(String::from)
        .ok_or(RESPONSE)
}
fn transition(doc: &Value, name: &str) -> Result<Value> {
    let found = doc["transitions"]
        .as_array()
        .ok_or(RESPONSE)?
        .iter()
        .filter(|t| t["name"] == name || t["to"]["name"] == name)
        .collect::<Vec<_>>();
    if found.len() != 1 || !found[0]["id"].is_string() {
        return Err(SELECTOR);
    }
    Ok(json!({"transition":{"id":found[0]["id"]}}))
}

/// The target still is what the agent read.
fn unchanged(jira: bool, doc: &Value, key: &str, guard: &str) -> Result<()> {
    let same = if jira {
        let now = updated(doc, key)?;
        now[..19] == guard[..19] && now[23..] == guard[23..]
    } else {
        let version = doc["version"]["number"].as_u64();
        doc["id"] == key && version.ok_or(RESPONSE)?.to_string() == guard
    };
    same.then_some(()).ok_or(CHANGED)
}

pub(super) fn apply(
    action: &str,
    a: &[String],
    mut send: impl FnMut(&str, &str, Option<&Value>) -> Result<Value>,
) -> Result<Value> {
    validate(action, a)?;
    let jira = action == "jira-write";
    let mode = a[0].as_str();
    let mut planned = vec![];
    let value = &a[3];
    let mut link = false;
    let form = exact(a);
    let mut built = String::new();
    for (key, guard) in targets(a).into_iter().zip(a.last().unwrap().split(',')) {
        let path = if jira {
            format!("rest/api/2/issue/{key}")
        } else {
            format!("rest/api/content/{key}")
        };
        if mode == "--create" {
            for mut fields in items(value)? {
                fields["project"] = json!({"key":key});
                planned.push((
                    key,
                    "POST",
                    "rest/api/2/issue".into(),
                    json!({"fields":fields}),
                ));
            }
            break;
        }
        let query = match &form {
            Some(form) => form.query(),
            None if jira => "fields=updated".into(),
            None => "expand=version,space".into(),
        };
        let doc = send("GET", &format!("{path}?{query}"), None)?;
        if mode == "--create-page" {
            let space = doc["space"]["key"].as_str().ok_or(RESPONSE)?;
            if doc["id"] != key {
                return Err(RESPONSE);
            }
            for page in items(value)? {
                let body = storage(page["body"].as_str().ok_or(INVALID)?);
                let payload = json!({
                    "type":"page", "title":page["title"], "space":{"key":space},
                    "ancestors":[{"id":key}], "body":body
                });
                planned.push((key, "POST", "rest/api/content".into(), payload));
            }
            break;
        }
        unchanged(jira, &doc, key, guard)?;
        let next = || -> Result<u64> { Ok(guard.parse::<u64>().map_err(|_| INVALID)? + 1) };
        let entry = match mode {
            "--update" => (
                key,
                "PUT",
                path,
                json!({"fields":serde_json::from_str::<Value>(value).map_err(|_|INVALID)?}),
            ),
            "--comment" => (
                key,
                "POST",
                format!("{path}/comment"),
                json!({"body":value}),
            ),
            "--transition" => {
                let path = format!("{path}/transitions");
                let payload = transition(&send("GET", &path, None)?, value)?;
                (key, "POST", path, payload)
            }
            "--link" => {
                if link {
                    continue;
                }
                link = true;
                (
                    key,
                    "POST",
                    "rest/api/2/issueLink".into(),
                    json!({"type":{"name":value},"inwardIssue":{"key":key},"outwardIssue":{"key":a[5]}}),
                )
            }
            "--comment-page" => (
                key,
                "POST",
                "rest/api/content".into(),
                json!({"type":"comment","container":{"type":"page","id":key},"body":storage(value)}),
            ),
            "--update-page" => (
                key,
                "PUT",
                path,
                json!({"type":"page","id":key,"title":doc["title"].as_str().ok_or(RESPONSE)?,
                "version":{"number":next()?},"body":storage(value)}),
            ),
            "--change" | "--change-page" => {
                let form = form.as_ref().ok_or(INVALID)?;
                built = form.build(&doc)?;
                let payload = match form.field {
                    Some(field) => json!({"fields":{field:built}}),
                    None => {
                        json!({"type":doc["type"].as_str().ok_or(RESPONSE)?,"id":key,"title":form.title,
                        "version":{"number":next()?},"body":storage(&built)})
                    }
                };
                (key, "PUT", path, payload)
            }
            _ => return Err(INVALID),
        };
        planned.push(entry);
    }
    let replaces = matches!(mode, "--update-page" | "--change-page");
    let mut written = Vec::new();
    for (key, method, path, body) in planned {
        let mut line = json!({"target":key,"payload_sha256":hash(body.to_string().as_bytes())});
        let response = match send(method, &path, Some(&body)) {
            Ok(doc) => doc,
            Err(error) => {
                return Ok(
                    json!({"result":INCOMPLETE,"written":written,"failed":{"target":key,"error":error}}),
                );
            }
        };
        if jira {
            let actual = if mode == "--create" {
                response["key"]
                    .as_str()
                    .filter(|s| issue(s))
                    .inspect(|k| line["created"] = (*k).into())
            } else {
                Some(key)
            };
            if let Some(k) = actual
                && let Ok(v) = send("GET", &format!("rest/api/2/issue/{k}?fields=updated"), None)
                    .and_then(|d| updated(&d, k))
            {
                line["updated"] = v.into();
            } else {
                line["version_unconfirmed"] = true.into()
            }
        } else if let Some(id) = response["id"].as_str().filter(|v| number(v))
            && (!replaces || id == key)
            && response["version"]["number"]
                .as_u64()
                .is_some_and(|v| v > 0)
            && (!replaces || response["version"]["number"] == body["version"]["number"])
        {
            line["version"] = response["version"]["number"].clone();
            if !replaces {
                line["created"] = id.into()
            }
        } else {
            line["version_unconfirmed"] = true.into()
        }
        if let Some(form) = &form {
            let path = if jira {
                "rest/api/2/issue"
            } else {
                "rest/api/content"
            };
            let now = send("GET", &format!("{path}/{key}?{}", form.query()), None);
            let now = now.as_ref().ok().and_then(|doc| form.text(doc).ok());
            line["read_back"] = READ_BACK[match now {
                Some(text) if text == built => 0,
                Some(_) => 1,
                None => 2,
            }]
            .into();
            if let Some(text) = now.filter(|text| *text != built) {
                line["differs"] = compare::places(&built, text);
            }
        }
        written.push(line);
    }
    Ok(json!({"result":if jira{"JIRA_WRITE_PASS"}else{"CONFLUENCE_WRITE_PASS"},"written":written}))
}

pub(super) fn checked(
    action: &str,
    a: &[String],
    status: Option<i32>,
    result: Value,
) -> Result<Value> {
    let invalid = "INVALID_RECEIPT";
    let success = if action == "jira-write" {
        "JIRA_WRITE_PASS"
    } else {
        "CONFLUENCE_WRITE_PASS"
    };
    let expected = match a[0].as_str() {
        "--create" | "--create-page" => vec![a[1].as_str(); items(&a[3])?.len()],
        "--link" => vec![a[1].as_str()],
        _ => targets(a),
    };
    let written = result["written"].as_array().ok_or(invalid)?;
    if written.len() > expected.len() {
        return Err(invalid);
    }
    for (line, key) in written.iter().zip(&expected) {
        let digest = line["payload_sha256"].as_str().ok_or(invalid)?;
        if line["target"] != *key
            || !hex::is_hex(digest, 64)
            || !(line["version_unconfirmed"] == true
                || line["updated"].as_str().is_some_and(timestamp)
                || line["version"].is_u64())
            || exact(a).is_some() != READ_BACK.iter().any(|r| line["read_back"] == *r)
        {
            return Err(invalid);
        }
    }
    let complete = written.len() == expected.len();
    let valid = if complete {
        status == Some(0) && result["result"] == success
    } else {
        status == Some(1)
            && result["result"] == INCOMPLETE
            && result["failed"]["target"] == expected[written.len()]
    };
    valid.then_some(result).ok_or(invalid)
}
