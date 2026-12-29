pub(crate) mod origin;
pub(crate) mod page;
#[cfg(test)]
mod tests;

use crate::tier::{self, Result};
use regex::Regex;
use rustix::{
    process::{Signal, getpid, kill_process},
    thread::{Timespec, nanosleep},
};
use serde::Deserialize;
use serde_json::{Value, json};
use slop_core::api::process::clock;
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        LazyLock,
        atomic::{AtomicI32, Ordering},
    },
    time::Duration,
};
use ureq::{
    Agent, Error,
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{ConnectionDetails, Connector, DefaultConnector, NextTimeout, Transport},
    },
};

const INVALID: &str = "Home Assistant returned an invalid reply";
const FAILED: &str = "Home Assistant did not take the question";
const DENIED: &str = "denied";
// Home Assistant closes the question after WINDOW, which the question names. The command
// reads a little longer, so a press in the last second still counts.
const WINDOW: Duration = Duration::from_secs(1800);
const WAIT: Duration = Duration::from_secs(WINDOW.as_secs() + 10);
const WITHDRAW: Duration = Duration::from_secs(2);
const EXCHANGE: Duration = Duration::from_secs(5);
const INTERVAL: Duration = Duration::from_secs(2);
// Apple refuses a push above 4096 bytes, and Home Assistant adds the buttons to this body.
pub(crate) const MAX_MESSAGE: usize = 3500;
const MAX_REASON: usize = 160;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Route {
    ask_url: String,
    answer_url: String,
    token: String,
}
fn safe(url: &str) -> bool {
    let Ok(uri) = url.parse::<Uri>() else {
        return false;
    };
    uri.authority()
        .is_some_and(|s| !s.as_str().contains('@') && !s.host().is_empty())
        && (uri.scheme_str() == Some("https")
            || (uri.scheme_str() == Some("http") && uri.host() == Some("127.0.0.1")))
}
fn quote(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            if !arg.is_empty()
                && arg
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_@%+=:,./-".contains(&c))
            {
                arg.clone()
            } else {
                format!("'{}'", arg.replace('\'', "'\"'\"'"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Copy)]
pub(crate) struct Request<'a> {
    pub reason: &'a str,
    pub args: &'a [String],
    /// What the command changes, as label and text. The command then leaves these texts out.
    pub lines: &'a [(String, String)],
    pub references: &'a [(String, String)],
    pub files: &'a [String],
    pub literals: &'a [String],
}
/// Signs that a person cannot see, or that change the order of the text around them.
static INVISIBLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\p{C}\p{Z}\p{Default_Ignorable_Code_Point}\x{2800}--\x20]").unwrap()
});
/// One line for one text. A text that could look like another one is shown with escapes.
fn line(label: &str, text: &str) -> String {
    if !INVISIBLE.is_match(text) && text.trim() == text {
        return format!("{label}: {text}\n");
    }
    format!("{label} (JSON): {}\n", marked(&json!(text)))
}
/// JSON with an escape for each sign that a person cannot see.
fn marked(value: &Value) -> String {
    let mut shown = String::new();
    for c in value.to_string().chars() {
        if INVISIBLE.is_match(c.encode_utf8(&mut [0; 4])) {
            for unit in c.encode_utf16(&mut [0; 2]) {
                shown.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            shown.push(c);
        }
    }
    shown
}
/// The request to Home Assistant. Its length counts, because a quote in the message takes two bytes.
fn encode(session: &str, id: &str, message: &str) -> Vec<u8> {
    json!({"id":id,"title":format!("Secret approval: {session}"),"message":message,"seconds":WINDOW.as_secs()})
        .to_string()
        .into_bytes()
}
/// What a person would see, asked from `cwd`. Nobody is asked here.
pub(crate) enum Preview {
    Phone { message: String, bytes: usize },
    Page { text: String, bytes: usize },
}
pub(crate) fn preview(
    r: &Request<'_>,
    sent: &[String],
    session: &origin::Identity,
    cwd: &Path,
) -> Result<Preview> {
    let message = compose(r, &session.task, cwd)?;
    let bytes = encode(&session.task, &"0".repeat(32), &message).len();
    if !too_long(bytes) {
        return Ok(Preview::Phone { message, bytes });
    }
    let page = page::document(r, sent, &session.task, cwd)?;
    let bytes = page.bytes().len();
    let text = page.text;
    Ok(Preview::Page { text, bytes })
}
fn too_long(bytes: usize) -> bool {
    bytes > MAX_MESSAGE
}
fn bounded(body: Vec<u8>) -> Result<Vec<u8>> {
    if too_long(body.len()) {
        return Err("request exceeds notification limit");
    }
    Ok(body)
}
fn here() -> Result<PathBuf> {
    std::env::current_dir().map_err(|_| FAILED)
}
#[cfg(test)]
fn question(r: &Request<'_>, session: &str, id: &str) -> Result<Vec<u8>> {
    bounded(encode(session, id, &compose(r, session, &here()?)?))
}
fn compose(r: &Request<'_>, session: &str, cwd: &Path) -> Result<String> {
    let reason = r.reason.split_whitespace().collect::<Vec<_>>().join(" ");
    if reason.is_empty() || reason.chars().count() > MAX_REASON || reason.contains(char::is_control)
    {
        return Err("a one-line reason of at most 160 characters is required");
    }
    let cwd = cwd
        .to_str()
        .filter(|s| !s.contains(char::is_control))
        .ok_or(FAILED)?;
    let host = std::process::Command::new("/bin/hostname")
        .env_clear()
        .arg("-s")
        .output()
        .map_err(|_| FAILED)?;
    let host = String::from_utf8(host.stdout).map_err(|_| FAILED)?;
    let host = host.trim();
    if host.is_empty() || host.contains(char::is_control) {
        return Err(FAILED);
    }
    let command = if !r.lines.is_empty() {
        let lines = r.lines.iter().map(|(label, text)| line(label, text));
        let lines = lines.collect::<String>();
        format!(
            "Action: {}\n{}",
            quote(r.args),
            lines.trim_end_matches('\n')
        )
    } else if r.args.iter().any(|a| INVISIBLE.is_match(a)) {
        format!("Command arguments (JSON): {}", marked(&json!(r.args)))
    } else {
        format!("Command: {}", quote(r.args))
    };
    let refs = r
        .references
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(", ");
    let why = line("Why", &reason);
    let mut message =
        format!("{why}Session: {session}\nHost: {host}\n{command}\nReferences: {refs}\n");
    if !r.files.is_empty() {
        message.push_str(&format!("Env files: {}\n", quote(r.files)))
    }
    if !r.literals.is_empty() {
        message.push_str(&format!(
            "Literal names (values hidden): {}\n",
            r.literals.join(", ")
        ))
    }
    message.push_str(&format!("Directory: {cwd}"));
    Ok(message)
}

fn decision(data: &Value, id: &str) -> Result<Option<bool>> {
    let map = data.get("attributes").unwrap_or(data)["decisions"]
        .as_object()
        .ok_or(INVALID)?;
    match map.get(id) {
        None => Ok(None),
        Some(v) if v == "approved" => Ok(Some(true)),
        Some(v) if v == "denied" => Ok(Some(false)),
        _ => Err(INVALID),
    }
}
enum Poll {
    Server,
    Pending,
    Decided(bool),
}
fn poll(
    cancel: impl Fn() -> bool,
    elapsed: impl Fn() -> Duration,
    mut read: impl FnMut(Duration) -> Result<Poll>,
    wait: impl Fn(Duration),
) -> Result<()> {
    let mut errors = 0;
    while elapsed() < WAIT {
        if cancel() {
            return Err("cancelled");
        }
        let left = WAIT.saturating_sub(elapsed());
        if left.is_zero() {
            break;
        }
        let result = read(left.min(EXCHANGE))?;
        if cancel() {
            return Err("cancelled");
        }
        if elapsed() >= WAIT {
            break;
        }
        match result {
            Poll::Server => {
                errors += 1;
                if errors >= 3 {
                    return Err("Home Assistant server error");
                }
            }
            Poll::Pending => errors = 0,
            Poll::Decided(true) => return Ok(()),
            Poll::Decided(false) => return Err(DENIED),
        }
        wait(INTERVAL.min(WAIT.saturating_sub(elapsed())));
    }
    Err("timed out")
}
static STOP: AtomicI32 = AtomicI32::new(0);
extern "C" fn stop(n: i32) {
    STOP.store(n, Ordering::Relaxed)
}
unsafe extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
}
/// Holds back a signal that ends the command until the question is withdrawn.
struct Signals([(Signal, usize); 3]);
impl Signals {
    fn hold() -> Self {
        const IGNORED: usize = 1;
        Self([Signal::HUP, Signal::INT, Signal::TERM].map(|sig| {
            // SAFETY: the handler only stores an atomic. Drop puts the earlier disposition back.
            let old = unsafe { signal(sig.as_raw(), stop as extern "C" fn(i32) as usize) };
            if old == IGNORED {
                // SAFETY: as above, a command started with nohup outlives its terminal.
                unsafe { signal(sig.as_raw(), IGNORED) };
            }
            (sig, old)
        }))
    }
}
impl Drop for Signals {
    fn drop(&mut self) {
        for (sig, old) in self.0 {
            // SAFETY: this is the disposition that `hold` replaced.
            unsafe { signal(sig.as_raw(), old) };
        }
        let held = STOP.swap(0, Ordering::Relaxed);
        if let Some(sig) = self.0.iter().map(|s| s.0).find(|s| s.as_raw() == held) {
            let _ = kill_process(getpid(), sig);
        }
    }
}
/// A signal ends this pause, `std::thread::sleep` would go on.
fn pause(time: Duration) {
    let _ = nanosleep(&Timespec {
        tv_sec: time.as_secs() as _,
        tv_nsec: time.subsec_nanos() as _,
    });
}
// Tag failures at their source. An I/O error after sending the question can
// look identical to a failed connection, but must never trigger app access.
#[derive(Debug)]
struct Opening;
impl Resolver for Opening {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> std::result::Result<ResolvedSocketAddrs, Error> {
        DefaultResolver::default()
            .resolve(uri, config, timeout)
            .map_err(|e| match e {
                Error::Io(_) | Error::Timeout(_) => Error::HostNotFound,
                other => other,
            })
    }
}
impl Connector<()> for Opening {
    type Out = Box<dyn Transport>;
    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<()>,
    ) -> std::result::Result<Option<Self::Out>, Error> {
        DefaultConnector::default()
            .connect(details, chained)
            .map_err(|e| match e {
                Error::Timeout(_) => Error::ConnectionFailed,
                Error::Io(ref io)
                    if matches!(
                        io.kind(),
                        std::io::ErrorKind::ConnectionRefused
                            | std::io::ErrorKind::HostUnreachable
                            | std::io::ErrorKind::NetworkUnreachable
                            | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    Error::ConnectionFailed
                }
                other => other,
            })
    }
}
fn agent(timeout: Duration) -> Agent {
    let config = Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build();
    Agent::with_parts(config, Opening, Opening)
}
fn reply(mut response: ureq::http::Response<ureq::Body>) -> Result<Value> {
    if !response.status().is_success() {
        return Err(FAILED);
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(tier::LIMIT)
        .read_to_vec()
        .map_err(|_| INVALID)?;
    serde_json::from_slice(&bytes).map_err(|_| INVALID)
}
pub(crate) enum Outcome {
    Approved,
    Unreachable,
}

impl Route {
    /// With a page, only the yes on the page counts, while a no counts in both places.
    fn exchange(
        &self,
        id: &str,
        body: &[u8],
        page: Option<&page::Shown>,
        cancel: impl Fn() -> bool,
    ) -> Result<Outcome> {
        if !safe(&self.ask_url)
            || !safe(&self.answer_url)
            || self.token.is_empty()
            || self.token.contains(char::is_control)
            || cancel()
        {
            return Err(FAILED);
        }
        // Once the POST might have reached the server, only its decision counts.
        let result = match self.post(body, EXCHANGE) {
            Ok(response) => self.wait(id, response, page, cancel),
            Err(Error::HostNotFound | Error::ConnectionFailed) => return Ok(Outcome::Unreachable),
            Err(_) => Err(FAILED),
        };
        if page.is_some() || result.is_err_and(|e| e != DENIED) {
            // Nobody reads a later press, so the question leaves the phone.
            let body = json!({"id":id,"withdraw":true}).to_string();
            let _ = self.post(body.as_bytes(), WITHDRAW);
        }
        result.map(|()| Outcome::Approved)
    }
    fn post(
        &self,
        body: &[u8],
        timeout: Duration,
    ) -> std::result::Result<ureq::http::Response<ureq::Body>, Error> {
        agent(timeout)
            .post(&self.ask_url)
            .header("Content-Type", "application/json")
            .send(body)
    }
    fn wait(
        &self,
        id: &str,
        response: ureq::http::Response<ureq::Body>,
        page: Option<&page::Shown>,
        cancel: impl Fn() -> bool,
    ) -> Result<()> {
        if reply(response)?["accepted"] != true {
            return Err(INVALID);
        }
        let start = clock();
        let minutes = WINDOW.as_secs() / 60;
        // A panic on a closed stderr would leave the question on the phone.
        let _ = writeln!(
            std::io::stderr(),
            "op: request {id} waits up to {minutes} minutes for Home Assistant approval"
        );
        poll(
            cancel,
            || clock().saturating_sub(start),
            |timeout| {
                let response = match agent(timeout)
                    .get(&self.answer_url)
                    .header("Authorization", format!("Bearer {}", self.token))
                    .call()
                {
                    Ok(response) => response,
                    Err(
                        ureq::Error::Io(_)
                        | ureq::Error::Timeout(_)
                        | ureq::Error::ConnectionFailed
                        | ureq::Error::HostNotFound,
                    ) => return Ok(Poll::Pending),
                    Err(_) => return Err(FAILED),
                };
                if response.status().is_server_error() {
                    return Ok(Poll::Server);
                }
                Ok(match (decision(&reply(response)?, id)?, page) {
                    // Approve on the phone is a habit there and says nothing about the page.
                    (Some(true) | None, Some(page)) => page.answer()?,
                    (decided, _) => decided.map_or(Poll::Pending, Poll::Decided),
                })
            },
            // A page can be on another computer, where each look opens a connection.
            |time| pause(if page.is_some() { time * 2 } else { time }),
        )
    }
}
/// A write that waits for its approval.
pub(crate) struct Writer<'a> {
    /// The exact arguments that go out after a yes.
    pub sent: &'a [String],
    pub session: &'a origin::Identity,
    pub board: page::Board,
}
pub(crate) fn approve(
    r: Request<'_>,
    writer: &Writer<'_>,
    cancel: impl Fn() -> bool,
) -> Result<()> {
    match request_with(r, Some(writer), cancel)? {
        Outcome::Approved => Ok(()),
        Outcome::Unreachable => Err(FAILED),
    }
}
pub(crate) fn request(r: Request<'_>, cancel: impl Fn() -> bool) -> Result<Outcome> {
    request_with(r, None, cancel)
}
fn random() -> Result<String> {
    let mut random = [0; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut random))
        .map_err(|_| FAILED)?;
    Ok(format!("{:032x}", u128::from_be_bytes(random)))
}
fn request_with(
    r: Request<'_>,
    writer: Option<&Writer<'_>>,
    cancel: impl Fn() -> bool,
) -> Result<Outcome> {
    if !crate::op::enabled("home_assistant") {
        return Err("home_assistant is disabled");
    }
    let session = match writer {
        Some(writer) => {
            let current = origin::identity()?;
            if current != *writer.session {
                return Err("approval origin changed");
            }
            Some(current)
        }
        None => origin::session_wait(&cancel)?,
    };
    let id = random()?;
    let name = session
        .as_ref()
        .map_or("Phone session", |s| s.task.as_str());
    let body = encode(name, &id, &compose(&r, name, &here()?)?);
    // Only a write has a page. Every other request stops here.
    let long = writer.filter(|_| too_long(body.len()));
    let document = |w: &Writer<'_>| page::document(&r, w.sent, name, &here()?);
    let page = long.map(document).transpose()?;
    let config = tier::private(&tier::directory()?.join("home-assistant.json"))?;
    let route: Route = serde_json::from_slice(&config).map_err(|_| FAILED)?;
    let _signals = Signals::hold();
    let cancel = || STOP.load(Ordering::Relaxed) != 0 || cancel();
    let shown = match (long, page) {
        (Some(writer), Some(page)) => Some(page::Shown::open(writer.board, page)?),
        _ => None,
    };
    let body = match &shown {
        Some(shown) => encode(name, &id, &shown.message(&r, name, &here()?)?),
        None => body,
    };
    let outcome = route.exchange(&id, &bounded(body)?, shown.as_ref(), cancel)?;
    if let (Some(shown), Some(writer)) = (&shown, long) {
        shown.covers(&document(writer)?)?;
    }
    if origin::session()? != session || cancel() {
        return Err("approval origin changed");
    }
    if session.is_none() && matches!(outcome, Outcome::Unreachable) {
        return Err(FAILED);
    }
    Ok(outcome)
}
