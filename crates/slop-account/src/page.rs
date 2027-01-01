//! The page on the private side, where a person says yes to a computer.
//!
//! The link in the terminal names no request. Who gets a link from a stranger therefore sees an
//! empty field and has nothing to confirm. Only the code from the own terminal leads on.

use crate::{
    limits::Budget,
    now,
    server::{Desk, Reply, body, reply, single},
    store::{Name, Waiting, secret},
};
use base64::prelude::*;
use hyper::{Method, Request, StatusCode, body::Incoming, header::HeaderValue};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const STYLE: &str = include_str!("page.css");
const SHELL: &str = include_str!("page.html");
/// The private front sets it after it has checked who the person is, and drops one that came along.
const LOGIN: &str = "tailscale-user-login";
const FORM_LIFE: Duration = Duration::from_secs(600);
const FORMS_PER_PERSON: usize = 16;

/// What a form may do. Its value works once.
#[derive(Clone, Debug, PartialEq)]
enum May {
    Look,
    Answer(String),
}

struct Form {
    login: String,
    may: May,
    made: Instant,
}

pub struct Page {
    desk: Desk,
    origin: String,
    host: String,
    policy: HeaderValue,
    forms: Mutex<HashMap<String, Form>>,
    misses: Budget,
}

/// Names come from a stranger's computer. Everything that could draw or turn a line is dropped.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_alphanumeric() || " ._-@:/+()".contains(c) {
                c
            } else {
                '?'
            }
        })
        .collect()
}

fn typed(code: &str) -> String {
    let signs: String = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    match signs.split_at_checked(4) {
        Some((left, right)) => format!("{left}-{right}"),
        None => signs,
    }
}

fn age(since: i64, now: i64) -> String {
    match (now - since) / 60_000 {
        ..=0 => "less than a minute ago".into(),
        1 => "1 minute ago".into(),
        n => format!("{n} minutes ago"),
    }
}

impl Page {
    pub fn new(desk: Desk, origin: String) -> crate::Result<Self> {
        let style = BASE64_STANDARD.encode(Sha256::digest(STYLE));
        let policy = format!(
            "default-src 'none'; style-src 'sha256-{style}'; form-action 'self'; \
             frame-ancestors 'none'; base-uri 'none'"
        );
        Ok(Self {
            desk,
            host: origin.trim_start_matches("https://").into(),
            origin,
            policy: HeaderValue::from_str(&policy)?,
            forms: Mutex::default(),
            misses: Budget::new(10, Duration::from_secs(900)),
        })
    }

    fn write(&self, status: StatusCode, login: &str, content: &str) -> Reply {
        let html = SHELL
            .replace("{style}", STYLE)
            .replace("{login}", &plain(login))
            .replace("{content}", content);
        let mut reply = reply(status, "text/html; charset=utf-8", html);
        let headers = reply.headers_mut();
        headers.insert("content-security-policy", self.policy.clone());
        headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
        // With `no-referrer` a browser would send no origin with the form, and we ask for it.
        headers.insert("referrer-policy", HeaderValue::from_static("same-origin"));
        reply
    }

    fn form(&self, login: &str, may: May) -> Option<String> {
        let value = secret().ok()?;
        let mut forms = self.forms.lock().unwrap_or_else(|e| e.into_inner());
        forms.retain(|_, form| form.made.elapsed() < FORM_LIFE);
        let mine = |form: &Form| form.login == login;
        if forms.values().filter(|form| mine(form)).count() >= FORMS_PER_PERSON {
            let oldest = forms
                .iter()
                .filter(|(_, f)| mine(f))
                .min_by_key(|(_, f)| f.made);
            let oldest = oldest.map(|(value, _)| value.clone())?;
            forms.remove(&oldest);
        }
        let form = Form {
            login: login.into(),
            may,
            made: Instant::now(),
        };
        forms.insert(value.clone(), form);
        Some(value)
    }

    /// Takes the value of a form. It is gone afterwards, whatever it was good for.
    fn spend(&self, login: &str, value: &str) -> Option<May> {
        let mut forms = self.forms.lock().unwrap_or_else(|e| e.into_inner());
        let form = forms.remove(value)?;
        (form.login == login && form.made.elapsed() < FORM_LIFE).then_some(form.may)
    }

    fn ask_code(&self, status: StatusCode, login: &str, note: &str) -> Reply {
        let Some(value) = self.form(login, May::Look) else {
            return broken();
        };
        let note = if note.is_empty() {
            String::new()
        } else {
            format!("<p class=\"note\">{note}</p>")
        };
        let content = format!(
            "{note}<form method=\"post\" action=\"/look\">\
             <label for=\"code\">Type the code that <b>your own terminal</b> shows.</label>\
             <input id=\"code\" name=\"code\" autocomplete=\"off\" autocapitalize=\"characters\" \
             spellcheck=\"false\" maxlength=\"12\" required>\
             <input type=\"hidden\" name=\"form\" value=\"{value}\">\
             <button class=\"yes\">Go on</button></form>"
        );
        self.write(status, login, &content)
    }

    fn ask_yes(&self, login: &str, found: &Waiting) -> Reply {
        let Some(value) = self.form(login, May::Answer(found.id.clone())) else {
            return broken();
        };
        let content = format!(
            "<p>Shall this computer be signed in to your account?</p>\
             <dl><dt>Computer</dt><dd><bdi>{}</bdi></dd><dt>System</dt><dd><bdi>{}</bdi></dd>\
             <dt>Address</dt><dd>{}</dd><dt>Asked</dt><dd>{}</dd></dl>\
             <p>Say yes only when you started this yourself. The name is what the computer says \
             about itself.</p>\
             <form method=\"post\" action=\"/answer\">\
             <input type=\"hidden\" name=\"form\" value=\"{value}\">\
             <button class=\"yes\" name=\"answer\" value=\"yes\">Yes, sign it in</button>\
             <button name=\"answer\" value=\"no\">No</button></form>",
            plain(&found.label),
            plain(&found.platform),
            plain(&found.address),
            age(found.created, now()),
        );
        self.write(StatusCode::OK, login, &content)
    }

    pub async fn handle(&self, request: Request<Incoming>) -> Reply {
        let headers = request.headers();
        if single(headers, "host") != Some(&self.host) {
            return no("wrong name of this page");
        }
        let Some(login) = single(headers, LOGIN).map(str::to_ascii_lowercase) else {
            return no("nobody is signed in on the private network");
        };
        let asked = Name::network(&login);
        match self.desk.ask(move |store| store.member(&asked)).await {
            Ok(Some(_)) => (),
            Ok(None) => return no("this person is not on the list"),
            Err(_) => return broken(),
        }
        let path = request.uri().path().to_owned();
        match (request.method(), path.as_str()) {
            (&Method::GET, "/") => return self.ask_code(StatusCode::OK, &login, ""),
            (&Method::POST, "/look" | "/answer") => (),
            _ => {
                return reply(
                    StatusCode::NOT_FOUND,
                    "text/plain",
                    "There is no such page.\n",
                );
            }
        }
        let site = headers.contains_key("sec-fetch-site");
        if single(headers, "origin") != Some(&self.origin)
            || (site && single(headers, "sec-fetch-site") != Some("same-origin"))
        {
            return no("this form came from another page");
        }
        let Some(body) = body(request).await else {
            return no("the form is too long");
        };
        let Ok(fields) = serde_urlencoded::from_bytes::<Vec<(String, String)>>(&body) else {
            return no("the form cannot be read");
        };
        let field = |name: &str| {
            let mut all = fields.iter().filter(|(key, _)| key == name);
            all.next()
                .map(|(_, v)| v.as_str())
                .filter(|_| all.next().is_none())
        };
        let may = self.spend(&login, field("form").unwrap_or_default());
        match (path.as_str(), may) {
            ("/look", Some(May::Look)) => {
                self.look(&login, typed(field("code").unwrap_or_default()))
                    .await
            }
            ("/answer", Some(May::Answer(id))) => match field("answer") {
                Some("yes") => self.answer(&login, id, true).await,
                Some("no") => self.answer(&login, id, false).await,
                _ => no("the form cannot be read"),
            },
            _ => self.ask_code(
                StatusCode::FORBIDDEN,
                &login,
                "This form was used or is too old. Nothing was changed. Type the code again.",
            ),
        }
    }

    async fn look(&self, login: &str, code: String) -> Reply {
        if !self.misses.take(login, Instant::now()) {
            return self.write(
                StatusCode::TOO_MANY_REQUESTS,
                login,
                "<p class=\"note\">Too many wrong codes. Wait 15 minutes.</p>",
            );
        }
        match self.desk.ask(move |store| store.look(now(), &code)).await {
            Ok(Some(found)) => {
                self.misses.give_back(login);
                self.ask_yes(login, &found)
            }
            Ok(None) => {
                let note = "No computer waits with this code. Codes end after 10 minutes.";
                self.ask_code(StatusCode::NOT_FOUND, login, note)
            }
            Err(_) => broken(),
        }
    }

    async fn answer(&self, login: &str, id: String, yes: bool) -> Reply {
        let (who, request) = (Name::network(login), id.clone());
        match self
            .desk
            .ask(move |store| store.answer(now(), &who, &request, yes))
            .await
        {
            Ok(true) => {
                let word = if yes { "confirmed" } else { "refused" };
                println!("request {} {word}", id.get(..8).unwrap_or(&id));
                let text = if yes {
                    "<p>Done. The terminal goes on by itself in a few seconds.</p>"
                } else {
                    "<p>Refused. The computer was not signed in.</p>"
                };
                self.write(StatusCode::OK, login, text)
            }
            Ok(false) => self.ask_code(
                StatusCode::CONFLICT,
                login,
                "This request is over. Nothing was changed. Start again in the terminal.",
            ),
            Err(_) => broken(),
        }
    }
}

fn no(why: &str) -> Reply {
    reply(
        StatusCode::FORBIDDEN,
        "text/plain; charset=utf-8",
        format!("Refused: {why}.\n"),
    )
}

fn broken() -> Reply {
    println!("page failed: the store did not answer");
    let text = "The service cannot look right now, so nobody gets in. Try again in a minute.\n";
    reply(
        StatusCode::SERVICE_UNAVAILABLE,
        "text/plain; charset=utf-8",
        text,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_age_of_a_request_is_told_in_minutes() {
        let minute = 60_000;
        for (later, text) in [
            (minute - 1, "less than a minute ago"),
            (minute, "1 minute ago"),
            (9 * minute, "9 minutes ago"),
        ] {
            assert_eq!(age(1_800_000_000_000, 1_800_000_000_000 + later), text);
        }
    }

    #[test]
    fn many_open_forms_cost_only_the_own_oldest() {
        let home = tempfile::tempdir().unwrap();
        let page = Page {
            desk: Desk::open(crate::Store::open(&home.path().join("db")).unwrap(), 1),
            host: String::new(),
            origin: String::new(),
            policy: HeaderValue::from_static(""),
            forms: Mutex::default(),
            misses: Budget::new(1, FORM_LIFE),
        };
        let other = page.form("ben", May::Look).unwrap();
        let mine: Vec<_> = (0..=FORMS_PER_PERSON)
            .map(|_| page.form("ann", May::Look).unwrap())
            .collect();
        assert!(page.spend("ann", &mine[0]).is_none());
        assert!(page.spend("ann", &mine[1]).is_some());
        assert!(page.spend("ann", &mine[1]).is_none(), "once only");
        assert!(page.spend("ben", &mine[2]).is_none());
        assert!(page.spend("ben", &other).is_some());
    }
}
