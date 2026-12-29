//! Changes that are too long for the phone. They stay in memory, and only the operator's phone sees them.
use super::{Result, answers::Fields, web::Reply};
use base64::prelude::*;
use http_body_util::Full;
use hyper::{Response, body::Bytes};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use slop_core::api::{
    boardwire::{ApprovalPage, Operation},
    hex,
    process::clock,
};
use std::{
    collections::HashMap,
    io::Read,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const OPEN: usize = 16;
// Three project keys of full length fit.
const NAME: usize = 1024;
const WINDOW: Duration = Duration::from_secs(ApprovalPage::SECONDS);
// The writer reads a little longer, so an answer in the last second still counts.
const PICKUP: Duration = Duration::from_secs(30);
pub(super) const ROUTE: &str = "/approval/";
const STYLE: &str = include_str!("page.css");
static POLICY: LazyLock<String> = LazyLock::new(|| {
    let hash = BASE64_STANDARD.encode(Sha256::digest(STYLE));
    format!(
        "default-src 'none'; style-src 'sha256-{hash}'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'"
    )
});

struct Page {
    key: String,
    token: String,
    digest: String,
    form: String,
    target: String,
    posted: u64,
    ends: Duration,
    /// Gone with the answer.
    html: Option<String>,
    approved: Option<bool>,
}
#[derive(Default)]
pub(crate) struct Pages(Mutex<HashMap<String, Page>>);

fn random() -> Result<String> {
    let mut bytes = [0; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(hex::encode(&bytes))
}

impl Pages {
    /// Every use starts here, so a page is gone at its end even before the next sweep.
    fn current(&self) -> MutexGuard<'_, HashMap<String, Page>> {
        let mut pages = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let now = clock();
        pages.retain(|_, p| now < p.ends + p.approved.map_or(Duration::ZERO, |_| PICKUP));
        pages
    }
    pub(super) fn sweep(&self) {
        drop(self.current());
    }
    pub(super) fn request(&self, config: &Value, operation: Operation) -> Result<Value> {
        let mut pages = self.current();
        let mine = |pages: &HashMap<String, Page>, id: &str, key: &str| {
            let hash = hex::sha256(key);
            pages.get(id).is_some_and(|p| p.key == hash)
        };
        match operation {
            Operation::ApprovalOpen { page, key } => {
                let phone = &config["operator_phone_device_id"];
                if config["mode"] == "local"
                    || phone.as_str().is_none_or(str::is_empty)
                    || *phone == config["operator_device_id"]
                {
                    return Err("only a pinned phone can approve a page".into());
                }
                let long = |text: &str| text.len() > NAME || text.contains(char::is_control);
                if !hex::is_lower_hex(&key, 64)
                    || long(&page.form)
                    || long(&page.target)
                    || page.bytes().len() > ApprovalPage::LIMIT
                    || pages.len() >= OPEN
                {
                    return Err("page refused".into());
                }
                let (id, token) = (random()?, random()?);
                let url = format!("{}{ROUTE}{id}", super::field(config, "origin")?);
                let entry = Page {
                    key,
                    digest: page.digest(),
                    html: Some(render(&page, &token)),
                    token,
                    form: page.form,
                    target: page.target,
                    posted: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
                    ends: clock() + WINDOW,
                    approved: None,
                };
                pages.insert(id.clone(), entry);
                Ok(json!({"id":id,"url":url}))
            }
            Operation::ApprovalAnswer { id, key } if mine(&pages, &id, &key) => {
                let page = &pages[&id];
                let reply = json!({"digest":page.digest,"approved":page.approved});
                if page.approved.is_some() {
                    pages.remove(&id);
                }
                Ok(reply)
            }
            Operation::ApprovalClose { id, key } if mine(&pages, &id, &key) => {
                pages.remove(&id);
                Ok(json!({"closed":id}))
            }
            _ => Err("no such page".into()),
        }
    }
    /// What the Star Map lists. It holds no text of a change.
    pub(super) fn waiting(&self) -> Vec<Value> {
        let pages = self.current();
        let mut open: Vec<_> = pages.iter().filter(|(_, p)| p.html.is_some()).collect();
        open.sort_by_key(|(id, p)| (p.ends, *id));
        open.into_iter()
            .map(|(id, p)| json!({"id":id,"form":p.form,"target":p.target,"posted":p.posted}))
            .collect()
    }
    pub(super) fn show(&self, path: &str) -> Reply {
        let pages = self.current();
        match pages.get(&path[ROUTE.len()..]).and_then(|p| p.html.clone()) {
            Some(html) => reply(200, html),
            None => gone(),
        }
    }
    pub(super) fn answer(&self, path: &str, fields: &Fields) -> Reply {
        let mut pages = self.current();
        let Some(page) = pages
            .get_mut(&path[ROUTE.len()..])
            .filter(|p| p.html.is_some())
        else {
            return gone();
        };
        let given: Vec<_> = fields
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let approved = match given[..] {
            [("token", token), ("answer", answer @ ("yes" | "no"))] if token == page.token => {
                answer == "yes"
            }
            _ => return note(400, "This is not the answer of this page. Nothing is sent."),
        };
        page.html = None;
        page.approved = Some(approved);
        if approved {
            note(
                200,
                "Yes. The session now sends exactly this change, unless the page or ticket was changed in the meantime.",
            )
        } else {
            note(200, "No. Nothing is sent.")
        }
    }
}

fn gone() -> Reply {
    note(
        404,
        "This page is gone. It had an answer, or its time ran out.",
    )
}
fn note(status: u16, text: &str) -> Reply {
    reply(status, document(&format!("<h1>{}</h1>", escape(text))))
}
fn reply(status: u16, html: String) -> Reply {
    Response::builder()
        .status(status)
        .header("content-type", "text/html; charset=utf-8")
        .header("content-security-policy", POLICY.as_str())
        .header("x-frame-options", "DENY")
        .header("cache-control", "no-store")
        .header("x-content-type-options", "nosniff")
        .header("cross-origin-resource-policy", "same-origin")
        .header("cross-origin-opener-policy", "same-origin")
        // With `no-referrer` a browser sends the form with the origin `null`.
        .header("referrer-policy", "same-origin")
        .body(Full::new(Bytes::from(html)))
        .unwrap()
}
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}
/// Starts a new line behind each marked line break. The mark itself stays.
fn broken(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut signs = text.chars();
    while let Some(c) = signs.next() {
        out.push(c);
        if c == '\\'
            && let Some(next) = signs.next()
        {
            out.push(next);
            if next == 'n' {
                out.push('\n');
            }
        }
    }
    out
}
fn document(body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\" translate=\"no\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <meta name=\"format-detection\" content=\"telephone=no,date=no,address=no,email=no,url=no\">\
         <title>Approval</title><style>{STYLE}</style></head><body><main>{body}</main></body></html>"
    )
}
fn render(page: &ApprovalPage, token: &str) -> String {
    let mut rows = String::new();
    for line in page.text.lines() {
        let (label, text) = line.split_once(": ").unwrap_or(("", line));
        let name = label.strip_suffix(" (JSON)").unwrap_or(label);
        let text = if name == label {
            text.to_owned()
        } else {
            broken(text)
        };
        let class = match name.rsplit(' ').next() {
            Some("Old" | "Remove") => "old",
            Some("New" | "Insert") => "new",
            _ => "",
        };
        rows.push_str(&format!(
            "<section class=\"{class}\"><h2>{}</h2><pre>{}</pre></section>",
            escape(label),
            escape(&text)
        ));
    }
    document(&format!(
        "<h1>Send this change?</h1><p>{} {}</p>\
         <p>In a text with (JSON), \\n marks a line break, \\u a sign that you cannot see and \\&quot; a quote.</p>{rows}\
         <form method=\"post\"><input type=\"hidden\" name=\"token\" value=\"{token}\">\
         <button name=\"answer\" value=\"yes\">Yes, send exactly this once</button>\
         <button name=\"answer\" value=\"no\">No, send nothing</button></form>\
         <p>SHA-256 of the command <code>{}</code></p>",
        escape(&page.form),
        escape(&page.target),
        escape(&page.command)
    ))
}

#[test]
fn a_page_ends_after_its_time() {
    let config = json!({"origin":"https://board.invalid","operator_phone_device_id":"phone"});
    let key = || "key".to_owned();
    let open = |pages: &Pages| {
        let page = Box::new(ApprovalPage {
            form: "jira-write --comment".into(),
            target: "DEMO-1".into(),
            text: "Why: Demo".into(),
            command: String::new(),
        });
        let key = hex::sha256(key());
        let reply = pages.request(&config, Operation::ApprovalOpen { page, key });
        let id = reply.unwrap()["id"].as_str().unwrap().to_owned();
        let token = pages.0.lock().unwrap()[&id].token.clone();
        let yes = vec![
            ("token".to_owned(), token),
            ("answer".to_owned(), "yes".to_owned()),
        ];
        (format!("{ROUTE}{id}"), id, yes)
    };
    let end = |pages: &Pages, id: &str, ago: Duration| {
        pages.0.lock().unwrap().get_mut(id).unwrap().ends = clock() - ago;
    };
    let ask = |pages: &Pages, id: String| {
        pages.request(&config, Operation::ApprovalAnswer { id, key: key() })
    };
    let pages = Pages::default();
    // A yes after the end is no answer, and the text is gone.
    let (path, id, yes) = open(&pages);
    let left = pages.0.lock().unwrap()[&id].ends - clock();
    assert!(left <= WINDOW && left + Duration::from_secs(60) > WINDOW);
    end(&pages, &id, Duration::ZERO);
    assert_eq!(pages.answer(&path, &yes).status(), 404);
    assert!(pages.0.lock().unwrap().is_empty());
    assert!(ask(&pages, id).is_err());
    // A yes in the last second still reaches the writer, but not much later.
    for (ago, taken) in [(Duration::ZERO, true), (PICKUP, false)] {
        let (path, id, yes) = open(&pages);
        assert_eq!(pages.answer(&path, &yes).status(), 200);
        end(&pages, &id, ago);
        pages.sweep();
        assert_eq!(pages.0.lock().unwrap().is_empty(), !taken);
        assert_eq!(ask(&pages, id).is_ok(), taken);
    }
}
