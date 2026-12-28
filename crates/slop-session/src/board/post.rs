use super::{
    Client, LOST, Result, TEXT,
    transport::{self, REFUSED},
};
use base64::prelude::*;
use clap::ArgMatches;
use serde_json::{Value, json};
use slop_core::api::{boardwire::Question, names};
use std::io::Read;
use std::path::Path;

const ABSENT: &str = "the board does not show the question";

fn image(path: &str) -> Result<String> {
    let bytes = transport::read(path.as_ref(), 1024 * 1024, false)?;
    if png(&bytes) || jpeg(&bytes) {
        return Ok(BASE64_STANDARD.encode(bytes));
    }
    Err("expected complete PNG or JPEG")
}

fn png(data: &[u8]) -> bool {
    let Some(mut tail) = data.strip_prefix(b"\x89PNG\r\n\x1a\n") else {
        return false;
    };
    let mut pixels = false;
    if tail.get(4..8) != Some(b"IHDR") {
        return false;
    }
    while tail.len() >= 12 {
        let end = 8 + u32::from_be_bytes(tail[..4].try_into().unwrap()) as usize;
        if end + 4 > tail.len() {
            return false;
        }
        let mut crc = flate2::Crc::new();
        crc.update(&tail[4..end]);
        if tail[end..end + 4] != crc.sum().to_be_bytes() {
            return false;
        }
        match &tail[4..8] {
            b"IDAT" => pixels = true,
            b"IEND" => return pixels && tail.len() == end + 4,
            _ => (),
        }
        tail = &tail[end + 4..];
    }
    false
}

fn jpeg(data: &[u8]) -> bool {
    let Some(mut tail) = data.strip_prefix(b"\xff\xd8") else {
        return false;
    };
    let mut frame = false;
    while let [255, marker, hi, lo, ..] = tail {
        let end = 2 + u16::from_be_bytes([*hi, *lo]) as usize;
        if *marker == 0xda {
            return frame && tail.len() > end + 2 && tail.ends_with(b"\xff\xd9");
        }
        frame |= matches!(marker, 0xc0..=0xc2);
        let Some(next) = tail.get(end..) else {
            return false;
        };
        tail = next;
    }
    false
}

pub(super) fn stdin(m: &ArgMatches) -> Result<Value> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(TEXT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read question")?;
    if bytes.len() as u64 > TEXT {
        return Err("board question too large");
    }
    let mut q: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid board question")?;
    if let Some(paths) = m.get_many::<String>("image") {
        if paths.len() > 4 || !q.is_object() {
            return Err("invalid board images");
        }
        q["images"] = paths.map(|s| image(s)).collect::<Result<Vec<_>>>()?.into();
    }
    question(m, q)
}

pub(crate) fn question(m: &ArgMatches, mut q: Value) -> Result<Value> {
    if q["actions"].as_array().is_some_and(|a| a.len() >= 2) {
        q["approve_all"] = true.into()
    }
    serde_json::from_value::<Question>(q.clone()).map_err(|_| "invalid board question")?;
    let request = json!({"op":"post","question":q});
    Client::new(m)?.post(request)
}

pub(super) fn comparable(mut value: Value) -> Result<Value> {
    let object = value.as_object_mut().ok_or(LOST)?;
    object.remove("number");
    object.remove("state");
    if value["plot"] == "" {
        value.as_object_mut().unwrap().remove("plot");
    }
    for key in ["context", "recommendation"] {
        if value.get(key).is_none() {
            value[key] = "".into()
        }
    }
    if value.get("options").is_none() {
        value["options"] = json!([])
    }
    if let Some(actions) = value["actions"].as_array_mut() {
        for action in actions {
            let fields = action.as_object_mut().ok_or(LOST)?;
            // The same question under the other name is another question.
            if fields.remove("command").is_some_and(|c| second(&c)) {
                fields.insert("program".into(), names::NAMES[1].into());
            }
            fields.entry("text").or_insert(json!(""));
        }
    }
    Ok(value)
}

/// Whether the board wrote this command under the second name.
fn second(command: &Value) -> bool {
    let command = command.as_str().and_then(|c| c.split_once(' '));
    command.is_some_and(|(program, _)| program == names::NAMES[1])
}

/// Says in each push and review action whether the board may write the second name into its command. Returns whether one
/// says so.
fn name_program(req: &mut Value, allowed: bool) -> bool {
    let mut named = false;
    let actions = req.pointer_mut("/question/actions");
    for action in actions.and_then(Value::as_array_mut).into_iter().flatten() {
        let workspace = match action["kind"].as_str() {
            Some("push") => action["target"]["directory"].as_str().map(Path::new),
            Some("review") => None,
            _ => continue,
        };
        let known = allowed && names::found() && names::known(workspace);
        if let Some(fields) = action.as_object_mut() {
            fields.remove("program");
            if known {
                fields.insert("program".into(), names::NAMES[1].into());
                named = true;
            }
        }
    }
    named
}

/// The planet of the worker that asks. The board shows it with the question.
fn planet() -> Option<Value> {
    let dir = crate::workspace::location(&std::env::current_dir().ok()?).ok()?;
    let state: Value = slop_core::api::state::load(&dir.join("state.json")).ok()?;
    state["plot"]
        .as_str()
        .is_some_and(crate::plots::name)
        .then(|| state["plot"].clone())
}

impl Client<'_> {
    fn reconcile(&self, req: &Value) -> Result<Value> {
        let list = self.ask(json!({"op":"list"})).map_err(|_| LOST)?;
        let mut expected = req["question"].clone();
        if let Some(plot) = req.get("plot") {
            expected["plot"] = plot.clone()
        }
        if expected["images"].as_array().is_some_and(|a| !a.is_empty()) {
            return Err(LOST);
        }
        let expected = comparable(expected)?;
        let mut found = None;
        let rows = list["questions"].as_array().ok_or(LOST)?;
        for row in rows {
            if row["state"] != "removed"
                && comparable(row.clone())? == expected
                && found.replace(&row["number"]).is_some()
            {
                return Err(LOST);
            }
        }
        // A board that wrote the second name once knows the word, so it did not refuse this question for it.
        let mut actions = rows
            .iter()
            .filter_map(|r| r["actions"].as_array())
            .flatten();
        let knows = actions.any(|a| second(&a["command"]));
        let number = found.ok_or(if knows { LOST } else { ABSENT })?;
        // The list has no URL. Only the same idempotent request can recover it.
        let receipt = self.ask(req.clone()).map_err(|_| LOST)?;
        if receipt["number"] != *number {
            return Err(LOST);
        }
        Ok(receipt)
    }

    fn send(&self, req: &Value) -> Result<Value> {
        match self.ask(req.clone()) {
            Err(LOST) => self.reconcile(req),
            result => result,
        }
    }

    pub(super) fn post(&self, mut req: Value) -> Result<Value> {
        if req["plot"].as_str().unwrap_or("").is_empty()
            && let Some(plot) = planet()
        {
            req["plot"] = plot
        }
        let named = name_program(&mut req, true);
        let mut result = self.send(&req);
        // A board from before the second name refuses the word and stores nothing. It writes the first name itself.
        if named && matches!(result, Err(REFUSED | ABSENT)) {
            name_program(&mut req, false);
            result = self.send(&req);
        }
        let mut receipt = result.map_err(|e| if e == ABSENT { LOST } else { e })?;
        receipt["board"] = self.endpoint.name().into();
        Ok(receipt)
    }
}
