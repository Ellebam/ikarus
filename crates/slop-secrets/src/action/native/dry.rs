use crate::{
    action::{
        profile::{self, INVALID, field},
        transport::{self, Result},
        write,
    },
    approval::{self, Preview, origin, page::TOO_LONG},
};
use serde_json::{Value, json};
use slop_core::api::boardwire::ApprovalPage;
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

/// Tries an exact change on an answer that was read earlier and prints what the phone or the page would show.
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
    let line = match approval::preview(&request, &args, &id, &id.workspace) {
        Ok(Preview::Phone { message, bytes }) => {
            json!({"result":"CHECK_PASS","bytes":bytes,"limit":approval::MAX_MESSAGE,"phone":message})
        }
        Ok(Preview::Page { text, bytes }) => {
            json!({"result":"CHECK_PASS","bytes":bytes,"limit":ApprovalPage::LIMIT,"page":text})
        }
        Err(TOO_LONG) => json!({"result":"MESSAGE_TOO_LONG","limit":ApprovalPage::LIMIT}),
        Err(e) => return Err(e),
    };
    writeln!(io::stdout().lock(), "{line}").map_err(|_| "OUTPUT_FILE_UNSAFE")?;
    Ok(u8::from(line["result"] != "CHECK_PASS"))
}
