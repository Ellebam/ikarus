mod bot;
pub(crate) mod inbox;
mod manager;
pub(crate) use manager::notify;
pub(crate) mod push;
use slop_core::{Command, On};

const SUBJECT: slop_core::Flag = ("subject", 1, "Subject of the message");
const BODY: slop_core::Flag = ("body", 1, "Text of the message");
const BODY_FILE: slop_core::Flag = (
    "body-file",
    1,
    "File with the text, or `-` for standard input",
);
const RETRY_REQUEST: slop_core::Flag = (
    "retry-request",
    1,
    "ID of an uncertain message, to send it again without a double",
);
const HOST: slop_core::Flag = (
    "host",
    1,
    "Name in Orca of the computer of the worker, or `local`",
);
const WORKSPACE: slop_core::Flag = ("workspace", 1, "Folder of the worker");
const ROSTER: slop_core::Flag = (
    "roster",
    1,
    "File with the workers of the bot, to check the address",
);
const TO: slop_core::Flag = (
    "to",
    1,
    "Address of the worker, as `term_<id>` or `run:run_<id>`",
);
const NOTE_FILE: slop_core::Flag = ("note-file", 1, "File that gets a line about the message");
const NOTE_KEY: slop_core::Flag = (
    "note-key",
    1,
    "Key of that line, which a later message replaces",
);
const NOTE: slop_core::Flag = ("note", 1, "Text of that line");

pub const COMMANDS: &[Command] = &[
    Command {
        path: &["mail", "send"],
        help: "Send a message to a bot, a Run or a terminal.",
        on: On::Any,
        flags: &[
            ("workspace", 1, "Folder of the sender"),
            (
                "to",
                1,
                "Address, as `bot:<name>`, `<host>:bot:<name>`, `run:run_<id>` or `<host>:term_<id>`",
            ),
            SUBJECT,
            BODY,
            BODY_FILE,
            (
                "type",
                1,
                "Type of the message, such as `question` or `status`",
            ),
            ("wait-ms", 1, "Milliseconds to wait for a reply, 0 for none"),
            RETRY_REQUEST,
        ],
    },
    Command {
        path: &["mail", "bot-reply"],
        help: "Answer a worker and note the reply in a file.",
        on: On::Any,
        flags: &[
            HOST,
            WORKSPACE,
            ROSTER,
            TO,
            NOTE_FILE,
            NOTE_KEY,
            NOTE,
            SUBJECT,
            BODY,
            BODY_FILE,
            RETRY_REQUEST,
        ],
    },
    Command {
        path: &["mail", "bot-ask-board"],
        help: "Post the question of a worker on the board and tell the worker its number.",
        on: On::Any,
        flags: &[
            HOST,
            WORKSPACE,
            ROSTER,
            TO,
            NOTE_FILE,
            NOTE_KEY,
            NOTE,
            ("run", 1, "Bot that asks, as `bot:<name>`"),
            (
                "question-json",
                1,
                "File with the question, or `-` for standard input",
            ),
            ("board", 1, "Board to use, `remote` or `local`"),
            ("config", 1, "Settings file of the board"),
            ("environment", 1, "Name in Orca of the computer that asks"),
            ("worker-subject", 1, "Subject of the message to the worker"),
        ],
    },
    Command {
        path: &["mail", "bot-clear-push"],
        help: "Verify --head (git rev-parse HEAD) and a clean --workspace before sending. --base requires an ancestor. --check-leak scans files and outgoing history from origin/HEAD.",
        on: On::Any,
        flags: &[
            HOST,
            WORKSPACE,
            ROSTER,
            TO,
            NOTE_FILE,
            NOTE_KEY,
            NOTE,
            ("head", 1, "Commit that the worker may push"),
            ("base", 1, "Commit that must be an ancestor"),
            (
                "check-leak",
                0,
                "Scan files and outgoing history for private names",
            ),
            SUBJECT,
            BODY,
            BODY_FILE,
            RETRY_REQUEST,
        ],
    },
];

/// The setting of this computer. One that cannot be read changes nothing.
pub(crate) fn bots() -> bool {
    let config = crate::workspace::home()
        .ok()
        .and_then(|paths| slop_core::api::config::Config::load(&paths, []).ok());
    config.is_none_or(|config| config.bots())
}

use clap::ArgMatches;
use serde_json::{Value, json};
use slop_core::api::app;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::time::{Duration, Instant};
use std::{env, fs};

const BODY_LIMIT: usize = 256 * 1024;
const REPLY_LIMIT: usize = 4 * 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

fn arg<'a>(m: &'a ArgMatches, key: &str) -> Option<&'a str> {
    m.get_one::<String>(key).map(String::as_str)
}

fn body(m: &ArgMatches) -> Result<String> {
    read_body(arg(m, "body"), arg(m, "body-file"))
}

fn read_body(text: Option<&str>, name: Option<&str>) -> Result<String> {
    let mut bytes = Vec::new();
    match (text, name) {
        (Some(text), None) => bytes.extend_from_slice(text.as_bytes()),
        (None, Some(name)) => {
            let reader: Box<dyn Read> = if name == "-" {
                Box::new(std::io::stdin())
            } else {
                use rustix::fs::OFlags;
                let file = fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(
                        (OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY).bits() as i32,
                    )
                    .open(name)
                    .map_err(|_| "cannot open body file")?;
                let meta = file.metadata().map_err(|_| "cannot inspect body file")?;
                if !meta.is_file() || meta.uid() != rustix::process::getuid().as_raw() {
                    return Err("body file must be an owned regular file");
                }
                Box::new(file)
            };
            reader
                .take(BODY_LIMIT as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "cannot read message")?;
        }
        _ => return Err("provide exactly one of --body or --body-file"),
    }
    if bytes.len() > BODY_LIMIT {
        return Err("message body exceeds size limit");
    }
    String::from_utf8(bytes).map_err(|_| "invalid UTF-8 message")
}

pub(crate) fn id(value: &str, prefix: &str) -> bool {
    value.strip_prefix(prefix).is_some_and(|s| {
        (1..=128).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

pub(crate) fn route(address: &str) -> Result<(Option<&str>, &str, bool)> {
    if address.strip_prefix("run:").is_some_and(|s| id(s, "run_")) {
        return Ok((None, address, false));
    }
    let invalid = "unsupported --to target format, use bot:<name>, run:run_<id>, <host>:bot:<name> or <host>:term_<id>";
    let (host, to) = if address.starts_with("bot:") {
        (None, address)
    } else {
        let (host, to) = address.split_once(':').ok_or(invalid)?;
        if !host
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            || !host
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(invalid);
        }
        (Some(host), to)
    };
    if host.is_some() && id(to, "term_") {
        return Ok((host, to, false));
    }
    let bot = to.strip_prefix("bot:").ok_or(invalid)?;
    if host.is_some_and(|h| h.len() > 64 || h == "local")
        || bot.len() > 64
        || !id(bot, "")
        || !bot.as_bytes()[0].is_ascii_alphanumeric()
    {
        return Err(invalid);
    }
    Ok((host, to, true))
}

pub(crate) fn orca(args: &[&str], input: &str, timeout: Duration) -> Result<(i32, Value)> {
    let mut cmd = app::current().start(app::program());
    cmd.env_remove("ORCA_ENVIRONMENT")
        .env_remove("ORCA_PAIRING_CODE")
        .args(args);
    let out = crate::remote::input(&mut cmd, input.as_bytes(), timeout, REPLY_LIMIT)
        .map_err(|_| "Orca call failed")?;
    let text = std::str::from_utf8(&out.stdout).map_err(|_| "invalid Orca output")?;
    let parse = |s: &str| {
        serde_json::from_str::<Value>(s)
            .ok()
            .filter(|v| v.is_object() && v["_keepalive"] != true)
    };
    let reply = parse(text)
        .or_else(|| text.lines().rev().find_map(parse))
        .ok_or("missing Orca reply")?;
    Ok((out.code, reply))
}

fn field(reply: &Value, paths: &[&str]) -> Value {
    paths
        .iter()
        .find_map(|p| reply.pointer(p)?.as_str().filter(|s| !s.is_empty()))
        .into()
}

fn request_id(reply: &Value) -> Value {
    field(
        reply,
        &[
            "/result/mutation/requestId",
            "/result/requestId",
            "/result/deliveryId",
            "/error/data/orchestrationRequestId",
            "/error/data/requestId",
            "/requestId",
        ],
    )
}

fn message_id(result: &Value, target: Option<&str>) -> Option<String> {
    let id_of = |path| result.pointer(path)?.as_str().filter(|s| id(s, "msg_"));
    let msg = id_of("/messageId").or_else(|| id_of("/message/id"))?;
    let bot_receipt = target.is_none_or(|to| {
        !to.starts_with("bot:")
            || (result["message"]
                .get("to")
                .is_none_or(|actual| actual == to)
                && result.get("accepted").is_none_or(|v| v == true)
                && result.get("delivered").is_none_or(|v| v == true))
    });
    bot_receipt.then(|| msg.to_owned())
}

pub(crate) const SETTLE: Duration = Duration::from_secs(40);

/// The lines of the subject that are not empty. Orca reads one with a leading dash as a flag.
fn subject<'a>(args: &[&'a str]) -> impl Iterator<Item = &'a str> {
    let subject = args.windows(2).find(|a| a[0] == "--subject");
    let lines = subject.map_or("", |a| a[1]).lines().map(str::trim);
    lines.filter(|s| !s.is_empty())
}

/// What a too old app lacks for this mail. An unknown flag can also be the subject.
fn lacks(error: &Value, args: &[&str]) -> Option<String> {
    app::lacks(error, args).filter(|_| !subject(args).any(|s| s.starts_with('-')))
}

/// The sentence on a too old app if `reply` shows one, else `fixed`.
fn old_or(reply: &Value, args: &[&str], fixed: &'static str) -> &'static str {
    app::lacks(&reply["error"], args).map_or(fixed, |lacks| app::too_old(&lacks).leak())
}

/// Names Orca's code and the first line of its reason. The other lines and `data` repeat the command.
fn refusal(error: &Value, args: &[&str]) -> String {
    let value = |flag| args.windows(2).find(|a| a[0] == flag).map_or("", |a| a[1]);
    let to = value("--to");
    let code = error["code"].as_str().filter(|s| id(s, ""));
    let line = error["message"].as_str().and_then(|s| s.lines().next());
    let line = line.unwrap_or_default();
    let quoted = subject(args).any(|s| s.starts_with('-') || line.contains(s));
    let own = Some(line).filter(|s| !s.is_empty() && !quoted);
    let old = lacks(error, args).map(|lacks| app::too_old(&lacks));
    let reason = old.as_deref().or(own);
    let mut text = String::from("send refused before enqueue");
    for part in [code, reason].into_iter().flatten() {
        text.push_str(": ");
        text.extend(part.chars().filter(|c| !c.is_control()).take(600));
    }
    let unknown = code == Some("bot_not_found") || line.contains("no bot named");
    if unknown && to.starts_with("bot:") && !args.contains(&"--on") {
        text.push_str(&format!(" (for a bot on another host use `<host>:{to}`)"));
    }
    text
}

// Some Orca versions report a local miss as a runtime error. Ignore any host suggestion.
fn runtime_miss(error: &Value, target: Option<&str>) -> bool {
    let Some(name) = target.and_then(|to| to.strip_prefix("bot:")) else {
        return false;
    };
    error["code"] == "runtime_error"
        && error["message"]
            .as_str()
            .and_then(|s| s.lines().next())
            .and_then(|line| {
                line.strip_prefix(&format!("There is no bot named {name} on this computer"))
            })
            .is_some_and(|tail| tail.is_empty() || tail.starts_with('.'))
}

struct Refusal {
    reason: String,
    missing_bot: bool,
}

impl Refusal {
    fn receipt(self) -> Value {
        json!({"sent":false,"message_id":null,"send_request_id":null,"error":self.reason})
    }
}

/// Sends one mail and settles a lost reply. Every attempt carries the same request number,
/// and Orca delivers a number once.
pub(crate) fn send_once(
    args: &[&str],
    retry: Option<&str>,
    message: &str,
    limit: Duration,
) -> Value {
    attempt(args, retry, message, limit).unwrap_or_else(Refusal::receipt)
}

fn attempt(
    args: &[&str],
    retry: Option<&str>,
    message: &str,
    limit: Duration,
) -> std::result::Result<Value, Refusal> {
    let number = retry.map_or_else(crate::clients::uuid, str::to_owned);
    let mut args = args.to_vec();
    args.extend(["--retry-request", &number]);
    let show = ["orchestration", "request-show", "--request", &number];
    let target = args.windows(2).find(|a| a[0] == "--to").map(|a| a[1]);
    let settled = |result: &Value| {
        Ok(match message_id(result, target) {
            Some(msg) => json!({"sent":true,"message_id":msg,"send_request_id":number}),
            None => {
                json!({"sent":"unknown","message_id":null,"send_request_id":number,"error":format!(
            "send outcome unknown; run `{} {} --json`",
            crate::clients::quote(&app::program().to_string_lossy()), show.join(" "))})
            }
        })
    };
    let pause = Duration::from_secs(2);
    let start = Instant::now();
    let call = |args: &[&str], input: &str| {
        let left = limit.saturating_sub(start.elapsed());
        orca(args, input, left.min(Duration::from_secs(15))).unwrap_or((1, Value::Null))
    };
    let mut resend = true;
    let mut denied = None;
    let mut do_not_repeat = false;
    let mut accepted = false;
    // The caller's number belongs to an earlier send that may have arrived.
    let mut maybe_sent = retry.is_some();
    loop {
        if resend {
            let (code, reply) = call(&args, message);
            if code == 0 && reply["ok"] == true {
                if message_id(&reply["result"], target).is_some() {
                    return settled(&reply["result"]);
                }
                accepted = true;
            }
            let error = &reply["error"];
            let data = &error["data"];
            // Only a definitive refusal of the first attempt can change the destination.
            let definite =
                reply["ok"] == false && data["committed"] != true && data["recovery"].is_null();
            let runtime = runtime_miss(error, target);
            let missing = error["code"] == "bot_not_found" || runtime;
            let refused = || Refusal {
                reason: refusal(error, &args),
                missing_bot: !maybe_sent && definite && missing,
            };
            // For a text match require an absent request even if requestSent is false.
            if error["code"] == "request_mismatch"
                || !runtime && !maybe_sent && data["requestSent"] == false
                || !maybe_sent
                    && definite
                    && data["requestSent"] != true
                    && lacks(error, &args).is_some()
            {
                return Err(refused());
            }
            // An uncertain write or a missing bot cannot be resolved by another send.
            do_not_repeat = missing || data["committed"] == true || !data["recovery"].is_null();
            denied = definite.then(refused);
            maybe_sent = true;
        }
        let (code, reply) = call(&[&show[..], &["--json", "--full"]].concat(), "");
        let known = code == 0 && reply["ok"] == true;
        let state = if known {
            &reply["result"]
        } else {
            &Value::Null
        };
        let completed = state["state"] == "completed";
        if completed && (accepted || retry.is_none()) {
            return settled(&state["receipt"]);
        }
        let absent = state["state"] == "absent";
        if absent && let Some(reason) = denied.take() {
            return if accepted {
                settled(&Value::Null)
            } else {
                Err(reason)
            };
        }
        // The caller's number may belong to another mail. Orca compares both on a repeat.
        resend = absent || completed;
        if resend && do_not_repeat || start.elapsed() + pause >= limit {
            return settled(&Value::Null);
        }
        std::thread::sleep(pause);
    }
}

fn finish_args<'a>(m: &'a ArgMatches, subject: &'a str, args: &mut Vec<&'a str>) -> Result<()> {
    if let Some(req) = arg(m, "retry-request")
        && (!(1..=128).contains(&req.len())
            || !req
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b)))
    {
        return Err("invalid --retry-request identifier");
    }
    args.extend(["--subject", subject, "--body-file", "-", "--json", "--full"]);
    Ok(())
}

/// The longest wait for an answer in milliseconds. A longer one is cut, and the reply says so.
const WAIT: u64 = 30000;

fn send(m: &ArgMatches) -> Result<Value> {
    let handle = env::var("ORCA_TERMINAL_HANDLE").unwrap_or_default();
    if !id(&handle, "term_") {
        return Err("valid ORCA_TERMINAL_HANDLE is required");
    }
    let wait = arg(m, "wait-ms")
        .unwrap_or("25000")
        .parse::<u64>()
        .map_err(|_| "--wait-ms must be a number of milliseconds")?;
    let asked = (wait > WAIT).then_some(wait);
    let wait = wait.min(WAIT);
    let subject = arg(m, "subject").ok_or("missing --subject")?;
    let message = body(m)?;
    let ws =
        fs::canonicalize(arg(m, "workspace").unwrap_or(".")).map_err(|_| "invalid workspace")?;
    let manager = std::cell::LazyCell::new(|| inbox::manager(&ws));
    let mut target = match arg(m, "to") {
        Some(to) => to,
        None => manager.as_deref().map_err(|e| *e)?,
    };
    let (host, to, bot) = route(target)?;
    // A worker with a manager keeps its way, and a bot of another computer is named with that computer.
    if bot && host.is_none() && !bots() {
        manager.as_deref().map_err(|e| *e)?;
    }
    let args = |host, report| {
        let mut args = vec!["orchestration", "send"];
        if let Some(alias) = host {
            args.extend(["--on", alias])
        }
        args.extend(["--from", &handle, "--to", to]);
        if let Some(kind) = arg(m, "type").or(bot.then_some("status")) {
            if !matches!(kind, "status" | "question" | "handoff" | "escalation") {
                return Err("invalid --type");
            }
            // Status alone does not wake the manager.
            args.extend([
                "--type",
                if report && kind == "status" {
                    "handoff"
                } else {
                    kind
                },
            ])
        }
        finish_args(m, subject, &mut args)?;
        Ok(args)
    };
    let initial = args(host, bot && manager.as_deref() == Ok(target))?;
    let run = (wait > 0)
        .then(|| inbox::current(&ws, &handle))
        .transpose()?;
    let mut result = match attempt(&initial, arg(m, "retry-request"), &message, SETTLE) {
        Ok(receipt) => receipt,
        Err(failure)
            if failure.missing_bot
                && host.is_none()
                && bot
                && let Ok(saved) = manager.as_deref()
                && let Ok((Some(remote), name, true)) = route(saved)
                && name == to
                && !crate::worker::is_local_host(remote) =>
        {
            target = saved;
            send_once(&args(Some(remote), true)?, None, &message, SETTLE)
        }
        Err(failure) => failure.receipt(),
    };
    result["to"] = target.into();
    result["ok"] = json!(result["sent"] == true);
    result["check_request_id"] = Value::Null;
    result["received"] = json!([]);
    result["timed_out"] = false.into();
    if let Some(asked) = asked {
        result["wait_limit"] = json!(format!("the wait is at most {WAIT} ms, not {asked}"));
    }
    if result["ok"] == true
        && let Some(run) = run
        && let Err(e) = inbox::check(&handle, &run, wait, &mut result)
    {
        result["ok"] = false.into();
        result["check_error"] = e.into();
    }
    Ok(result)
}

pub(crate) fn run(command: &str, m: &ArgMatches) -> crate::api::ResultData {
    let result = match command {
        "send" => send(m),
        "bot-ask-board" | "bot-reply" | "bot-clear-push" => bot::run(command, m),
        _ => return Err((78, "unavailable".into())),
    }
    .unwrap_or_else(|error| json!({"ok":false,"cleared":false,"sent":false,"error":error}));
    Ok((u8::from(result["ok"] != true), result))
}
