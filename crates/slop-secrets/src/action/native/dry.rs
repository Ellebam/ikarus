use crate::{
    action::{
        profile::{self, INVALID, field},
        transport::{self, Result},
        write,
    },
    approval::{self, origin},
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

pub(super) fn references(data: &Value) -> Result<Vec<(String, String)>> {
    let mut references = vec![("JIRA_PAT".into(), field(data, "pat_ref")?.into())];
    if let Some(password) = data["password_ref"].as_str() {
        references.push(("JIRA_CERT_PASSWORD".into(), password.into()));
    }
    Ok(references)
}

/// Tries an exact change on an answer that was read earlier and prints what the phone would show.
/// It uses no credential, contacts nobody and leaves every check of the write in place.
pub(crate) fn run(action: &str, read: &Path, ask: &Path) -> Result<u8> {
    let load = |path: &Path| -> Result<Value> {
        let mut bytes = vec![];
        fs::File::open(path)
            .and_then(|file| {
                file.take(transport::LIMIT as u64 + 1)
                    .read_to_end(&mut bytes)
            })
            .map_err(|_| "CHECK_FILE_UNREADABLE")?;
        if bytes.len() > transport::LIMIT {
            return Err("CHECK_FILE_UNREADABLE");
        }
        serde_json::from_slice(&bytes).map_err(|_| "CHECK_FILE_UNREADABLE")
    };
    let (read, input) = (load(read)?, load(ask)?);
    if input.as_object().is_none_or(|o| o.len() != 2) {
        return Err(INVALID);
    }
    let args: Vec<String> = serde_json::from_value(input["args"].clone()).map_err(|_| INVALID)?;
    write::dry(action, &args, &read["data"])?;
    let id = origin::identity_wait(|| false)?;
    let data = profile::load_check(&id, action)?;
    let (shown, lines) = write::shown(action, &args)?;
    let request = approval::Request {
        reason: field(&input, "reason")?,
        args: &shown,
        lines: &lines,
        references: &references(&data)?,
        files: &[],
        literals: &[],
    };
    let question = approval::preview(&request, &id, &id.workspace)?;
    let (bytes, limit) = (question.body.len(), approval::MAX_MESSAGE);
    let fits = bytes <= limit;
    let result = if fits {
        "CHECK_PASS"
    } else {
        "MESSAGE_TOO_LONG"
    };
    let line = json!({"result":result,"bytes":bytes,"limit":limit,"phone":question.message});
    writeln!(io::stdout().lock(), "{line}").map_err(|_| "OUTPUT_FILE_UNSAFE")?;
    Ok(u8::from(!fits))
}
