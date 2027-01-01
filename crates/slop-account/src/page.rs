//! The page on the private side, where a person says yes to a computer.
//!
//! The link in the terminal names no request. Who gets a link from a stranger therefore sees an
//! empty field and has nothing to confirm. Only the code from the own terminal leads on.
//!
//! With a project set, a yes counts only after a code from a mail. It belongs to this one request,
//! so there is no sign-in here that somebody could bring along or leave behind.

use crate::{
    limits::Budget,
    now,
    project::{Fault, Project, Proof},
    server::{Desk, Reply, body, reply, single},
    store::{Answer, Name, Waiting, secret},
};
use base64::prelude::*;
use hyper::{Method, Request, StatusCode, body::Incoming, header::HeaderValue};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const STYLE: &str = include_str!("page.css");
const SHELL: &str = include_str!("page.html");
/// The private front sets it after it has checked who the person is, and drops one that came along.
const LOGIN: &str = "tailscale-user-login";
const FORM_LIFE: Duration = Duration::from_secs(600);
const FORMS_PER_PERSON: usize = 16;
const HOUR: Duration = Duration::from_secs(3600);
/// The mail service that comes with a project sends two an hour.
const MAILS_PER_ACCOUNT: u32 = 2;
const MAILS_PER_REQUEST: u32 = 2;
const MAIL_CODES_PER_REQUEST: u32 = 3;
/// The answer to an address takes at least this long, so it does not tell whether a mail went out.
const MAIL_TIME: Duration = Duration::from_secs(2);
const LATER: &str = "The sign-in service does not answer, so nobody new gets in. Nothing was \
                     changed. Try later. Computers that are signed in go on.";

const OVER: &str = "This request is over. Nothing was changed. Start again in the terminal.";

/// What a form may do. Its value works once.
#[derive(Clone, Debug, PartialEq)]
enum May {
    Look,
    Answer(String),
    /// Ask for a mail after a yes to this request.
    Mail(String),
    /// Type the code of the mail to this address, for this request.
    Prove(String, String),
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
    project: Option<Arc<Project>>,
    mails: Budget,
    /// Mails and wrong mail codes of one request.
    request_mails: Budget,
    mail_codes: Budget,
}

/// A mail address that can stand in one line, in small letters as the project keeps it. Whether it
/// exists is the project's business.
fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let (name, host) = text.split_once('@')?;
    let fits = text.len() <= 254
        && !name.is_empty()
        && !host.is_empty()
        && !host.contains('@')
        && !text.contains(|c: char| c.is_whitespace() || c.is_control());
    fits.then(|| text.to_ascii_lowercase())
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
    pub fn new(desk: Desk, origin: String, project: Option<Arc<Project>>) -> crate::Result<Self> {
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
            project,
            mails: Budget::new(MAILS_PER_ACCOUNT, HOUR),
            request_mails: Budget::new(MAILS_PER_REQUEST, HOUR),
            mail_codes: Budget::new(MAIL_CODES_PER_REQUEST, HOUR),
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
        let note = noted(note);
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

    fn note(&self, status: StatusCode, login: &str, text: &str) -> Reply {
        self.write(status, login, &noted(text))
    }

    fn ask_mail(&self, status: StatusCode, login: &str, id: String, note: &str) -> Reply {
        let Some(value) = self.form(login, May::Mail(id)) else {
            return broken();
        };
        let note = noted(note);
        let content = format!(
            "{note}<form method=\"post\" action=\"/mail\">\
             <p>One more proof that it is you. Nothing is signed in yet.</p>\
             <label for=\"mail\">Your mail address at the sign-in service. It gets a code.</label>\
             <input id=\"mail\" name=\"mail\" type=\"email\" autocomplete=\"email\" \
             maxlength=\"254\" required>\
             <input type=\"hidden\" name=\"form\" value=\"{value}\">\
             <button class=\"yes\">Send me the code</button></form>"
        );
        self.write(status, login, &content)
    }

    fn ask_mail_code(&self, status: StatusCode, login: &str, may: May, note: &str) -> Reply {
        let mail = match &may {
            May::Prove(_, mail) => plain(mail),
            _ => return broken(),
        };
        let Some(value) = self.form(login, may) else {
            return broken();
        };
        let note = noted(note);
        let content = format!(
            "{note}<form method=\"post\" action=\"/prove\">\
             <p>If the sign-in service knows <b>{mail}</b>, a code is on its way. When no mail \
             comes, check the address. The service may also send no more mails for an hour.</p>\
             <p>Wrong address? <a href=\"/\">Start again with the code of your terminal.</a></p>\
             <label for=\"code\">Type the code from the mail. Only then the computer is signed \
             in.</label>\
             <input id=\"code\" name=\"code\" inputmode=\"numeric\" \
             autocomplete=\"one-time-code\" maxlength=\"12\" required>\
             <input type=\"hidden\" name=\"form\" value=\"{value}\">\
             <button class=\"yes\">Sign the computer in</button></form>"
        );
        self.write(status, login, &content)
    }

    pub async fn handle(self: &Arc<Self>, request: Request<Incoming>) -> Reply {
        let headers = request.headers();
        if single(headers, "host") != Some(&self.host) {
            return no("wrong name of this page");
        }
        let Some(login) = single(headers, LOGIN).map(str::to_ascii_lowercase) else {
            return no("nobody is signed in on the private network");
        };
        let asked = Name::network(&login);
        let account = match self.desk.ask(move |store| store.member(&asked)).await {
            Ok(Some(account)) => account.id,
            Ok(None) => return no("this person is not on the list"),
            Err(_) => return broken(),
        };
        let path = request.uri().path().to_owned();
        match (request.method(), path.as_str()) {
            (&Method::GET, "/") => return self.ask_code(StatusCode::OK, &login, ""),
            (&Method::POST, "/look" | "/answer") => (),
            (&Method::POST, "/mail" | "/prove") if self.project.is_some() => (),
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
                Some("yes") if self.project.is_some() => {
                    self.ask_mail(StatusCode::OK, &login, id, "")
                }
                Some("yes") => self.answer(&login, None, id, true).await,
                Some("no") => self.answer(&login, None, id, false).await,
                _ => no("the form cannot be read"),
            },
            ("/mail", Some(May::Mail(id))) => {
                let mail = address(field("mail").unwrap_or_default());
                self.send_mail(&login, &account, id, mail).await
            }
            ("/prove", Some(May::Prove(id, mail))) => {
                let typed = field("code").unwrap_or_default();
                let code = typed.chars().filter(|c| !c.is_whitespace()).collect();
                // Who got a pass must end it, also when the browser hangs up meanwhile.
                let page = self.clone();
                let proved = async move { page.prove(&login, id, mail, code).await };
                tokio::spawn(proved).await.unwrap_or_else(|_| broken())
            }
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

    /// Lets the project send a code. The reply is the same for every address.
    async fn send_mail(
        &self,
        login: &str,
        account: &str,
        id: String,
        mail: Option<String>,
    ) -> Reply {
        let Some(project) = &self.project else {
            return broken();
        };
        let Some(mail) = mail else {
            let note = "This is no mail address.";
            return self.ask_mail(StatusCode::BAD_REQUEST, login, id, note);
        };
        if let Some(over) = self.over(login, &id).await {
            return over;
        }
        let began = Instant::now();
        if !self.mails.take(account, began) {
            let minutes = self.mails.minutes_left(account, began);
            let note = format!("Too many mails. Try again in {minutes} minutes.");
            return self.note(StatusCode::TOO_MANY_REQUESTS, login, &note);
        }
        if !self.request_mails.take(&id, began) {
            self.mails.give_back(account);
            let note = "This request had its mails. Start again in the terminal.";
            return self.note(StatusCode::TOO_MANY_REQUESTS, login, note);
        }
        let sent = project.send_code(mail.clone()).await;
        tokio::time::sleep(MAIL_TIME.saturating_sub(began.elapsed())).await;
        match sent {
            Ok(()) => self.ask_mail_code(StatusCode::OK, login, May::Prove(id, mail), ""),
            Err(fault) => {
                if fault == Fault::Away {
                    self.mails.give_back(account);
                    self.request_mails.give_back(&id);
                }
                self.ask_mail(StatusCode::SERVICE_UNAVAILABLE, login, id, LATER)
            }
        }
    }

    /// Looks at the code of a mail and lets the yes count when both proofs lead to one account.
    async fn prove(&self, login: &str, id: String, mail: String, code: String) -> Reply {
        let Some(project) = &self.project else {
            return broken();
        };
        if !self.mail_codes.take(&id, Instant::now()) {
            return self.end(login, id).await;
        }
        if let Some(over) = self.over(login, &id).await {
            return over;
        }
        let (proof, pass) = project.prove(mail.clone(), code).await;
        let reply = match proof {
            Proof::Person(name) => {
                self.mail_codes.give_back(&id);
                self.answer(login, Some(name), id, true).await
            }
            Proof::WrongCode if self.mail_codes.left(&id) => {
                let note = "This code is wrong or too old. Nothing was changed.";
                self.ask_mail_code(StatusCode::FORBIDDEN, login, May::Prove(id, mail), note)
            }
            Proof::WrongCode => self.end(login, id).await,
            Proof::BadPass => {
                println!("request {} refused: a pass that does not hold", short(&id));
                let note =
                    "The sign-in service gave a pass that does not hold. Nothing was changed.";
                self.ask_mail(StatusCode::FORBIDDEN, login, id, note)
            }
            // The project took the code already, so only a new mail helps.
            Proof::Away if pass.is_some() => {
                self.mail_codes.give_back(&id);
                self.ask_mail(StatusCode::SERVICE_UNAVAILABLE, login, id, LATER)
            }
            Proof::Away => {
                self.mail_codes.give_back(&id);
                let may = May::Prove(id, mail);
                self.ask_mail_code(StatusCode::SERVICE_UNAVAILABLE, login, may, LATER)
            }
        };
        if let Some(pass) = pass {
            tokio::spawn(project.clone().sign_out(pass));
        }
        reply
    }

    /// After too many wrong codes of a mail nobody can go on with this request.
    async fn end(&self, login: &str, id: String) -> Reply {
        let (who, request) = (Name::network(login), id.clone());
        let ended = self
            .desk
            .ask(move |store| store.answer(now(), &who, None, &request, false));
        if ended.await.is_err() {
            return broken();
        }
        println!("request {} ended: wrong codes", short(&id));
        let note = "Too many wrong codes. This request is over. Start again in the terminal.";
        self.note(StatusCode::FORBIDDEN, login, note)
    }

    async fn answer(&self, login: &str, second: Option<Name>, id: String, yes: bool) -> Reply {
        let (who, request, other) = (Name::network(login), id.clone(), second.clone());
        match self
            .desk
            .ask(move |store| store.answer(now(), &who, other.as_ref(), &request, yes))
            .await
        {
            Ok(Answer::Counted) => {
                let word = if yes { "confirmed" } else { "refused" };
                println!("request {} {word}", short(&id));
                let text = if yes {
                    "<p>Done. The terminal goes on by itself in a few seconds.</p>"
                } else {
                    "<p>Refused. The computer was not signed in.</p>"
                };
                self.write(StatusCode::OK, login, text)
            }
            Ok(Answer::NotTheSame) => {
                println!("request {} refused: two different accounts", short(&id));
                let number = second.map(|name| name.to_string()).unwrap_or_default();
                let note = format!(
                    "You proved to be somebody else at the sign-in service than in the private \
                     network, or nobody connected the two yet. Nothing was changed. Your number \
                     there is {}",
                    plain(&number)
                );
                self.ask_mail(StatusCode::FORBIDDEN, login, id, &note)
            }
            Ok(Answer::Over) => self.ask_code(StatusCode::CONFLICT, login, OVER),
            Err(_) => broken(),
        }
    }

    /// The reply when a request does not wait any more, so an old page costs no mail and no call.
    async fn over(&self, login: &str, id: &str) -> Option<Reply> {
        let id = id.to_owned();
        match self.desk.ask(move |store| store.waits(now(), &id)).await {
            Ok(true) => None,
            Ok(false) => Some(self.ask_code(StatusCode::CONFLICT, login, OVER)),
            Err(_) => Some(broken()),
        }
    }
}

fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

fn noted(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("<p class=\"note\">{text}</p>")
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
    fn a_mail_address_has_one_at_between_two_parts() {
        assert_eq!(
            address(" Ann@Mail.Example ").as_deref(),
            Some("ann@mail.example")
        );
        for odd in ["", "@", "a@", "@b", "a@b@c", "a b@c"] {
            assert_eq!(address(odd), None, "{odd:?}");
        }
    }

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
        let desk = Desk::open(crate::Store::open(&home.path().join("db")).unwrap(), 1);
        let page = Page::new(desk, String::new(), None).unwrap();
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
