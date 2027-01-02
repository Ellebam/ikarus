//! Starts the real program and speaks to its three sockets, as the fronts and the relay do.

mod project;
mod second;

use base64::prelude::*;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, jwk::JwkSet};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Permissions},
    io::{Read, Write},
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ISSUER: &str = "https://login.example.invalid";
const PAGE: &str = "https://private.example.invalid";
const ANN: &str = "ann@example.invalid";
const BEN: &str = "ben@example.invalid";
const VERIFIER: &str = "a-verifier-that-only-the-computer-knows";
const AUTH: &str = "/v1/desktop/auth";
const REQUESTS: &str = "/v1/server-sign-in/requests";

struct Service {
    home: tempfile::TempDir,
    child: Option<Child>,
    address: String,
    /// More words for the start, such as those for a project.
    more: Vec<String>,
}

struct Answer {
    status: u16,
    head: String,
    body: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("{}", self.body))
    }
}

fn program(data: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ikarus-account"));
    command.arg("--data").arg(data).args(args);
    command
}

impl Service {
    fn prepared() -> Self {
        // A path of a socket has about 100 letters at most, and the usual folder can be longer.
        let home = tempfile::tempdir_in("/tmp").unwrap();
        for side in ["open", "private", "relay"] {
            let folder = home.path().join("run").join(side);
            fs::create_dir_all(&folder).unwrap();
            fs::set_permissions(&folder, Permissions::from_mode(0o750)).unwrap();
        }
        let service = Self {
            home,
            child: None,
            address: "192.0.2.1".into(),
            more: Vec::new(),
        };
        for login in [ANN, BEN] {
            service.done(&["connect", login]);
            service.done(&["allow", login]);
        }
        service
    }

    fn new() -> Self {
        let mut service = Self::prepared();
        service.start();
        service
    }

    fn data(&self) -> PathBuf {
        self.home.path().join("data")
    }

    fn run(&self, args: &[&str]) -> Output {
        program(&self.data(), args).output().unwrap()
    }

    /// A command that must go well, and what it printed.
    fn done(&self, args: &[&str]) -> String {
        let done = self.run(args);
        assert!(done.status.success(), "{args:?} {done:?}");
        String::from_utf8(done.stdout).unwrap()
    }

    fn serving(&self) -> Command {
        let run = self.home.path().join("run");
        let args = ["serve", "--issuer", ISSUER, "--page", PAGE, "--sockets"];
        let mut command = program(&self.data(), &args);
        command.arg(run).args(&self.more);
        command
    }

    fn start(&mut self) {
        let log = File::options()
            .create(true)
            .append(true)
            .open(self.home.path().join("log"));
        let log = log.unwrap();
        let child = self
            .serving()
            .stderr(log.try_clone().unwrap())
            .stdout(log)
            .spawn()
            .unwrap();
        self.child = Some(child);
        let end = Instant::now() + Duration::from_secs(20);
        while UnixStream::connect(self.socket("relay")).is_err() {
            assert!(Instant::now() < end, "{}", self.log());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            child.kill().unwrap();
            child.wait().unwrap();
        }
    }

    /// Why a start was refused. When it goes on instead, the caller is named with what was seen.
    #[track_caller]
    fn refused_start(&self) -> String {
        let wrote = self.home.path().join("wrote");
        let mut child = self
            .serving()
            .stdout(File::create(&wrote).unwrap())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        let late = loop {
            if child.try_wait().unwrap().is_some() {
                break false;
            }
            if Instant::now() > end {
                child.kill().unwrap();
                child.wait().unwrap();
                break true;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let mut text = String::new();
        child.stderr.unwrap().read_to_string(&mut text).unwrap();
        if late {
            let out = fs::read_to_string(&wrote).unwrap();
            let state = if out.lines().any(|line| line == "ready") {
                "was listening"
            } else if out.is_empty() && text.is_empty() {
                "had written nothing"
            } else {
                "was not listening yet"
            };
            panic!(
                "a start that must be refused had not ended after 20 seconds, the service {state}, \
                 output {out:?}, errors {text:?}"
            );
        }
        text
    }

    fn log(&self) -> String {
        fs::read_to_string(self.home.path().join("log")).unwrap_or_default()
    }

    fn socket(&self, side: &str) -> PathBuf {
        self.home.path().join("run").join(side).join("socket")
    }

    fn send(&self, side: &str, call: &str, headers: &[(&str, &str)], body: &str) -> Answer {
        let mut stream = UnixStream::connect(self.socket(side)).unwrap();
        let mut text = format!(
            "{call} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        if side == "open" && !headers.iter().any(|(name, _)| *name == "host") {
            text += "host: login.example.invalid\r\n";
        }
        for (name, value) in headers {
            text += &format!("{name}: {value}\r\n");
        }
        // The service may answer before it has read everything.
        let _ = stream.write_all(format!("{text}\r\n{body}").as_bytes());
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        let (head, body) = answer
            .split_once("\r\n\r\n")
            .unwrap_or_else(|| panic!("{call}: {answer}"));
        Answer {
            status: head.split(' ').nth(1).unwrap().parse().unwrap(),
            head: head.to_ascii_lowercase(),
            body: body.into(),
        }
    }

    fn post(&self, path: &str, pass: Option<&str>, body: &Value) -> Answer {
        let bearer = pass.map(|p| format!("Bearer {p}"));
        let mut headers = vec![
            ("host", "login.example.invalid"),
            ("x-client-address", &*self.address),
        ];
        headers.extend(bearer.as_deref().map(|b| ("authorization", b)));
        self.send("open", &format!("POST {path}"), &headers, &body.to_string())
    }

    fn page(&self, login: &str, path: &str, fields: &str) -> Answer {
        let headers = [
            ("host", "private.example.invalid"),
            ("origin", PAGE),
            ("sec-fetch-site", "same-origin"),
            ("tailscale-user-login", login),
        ];
        self.send("private", &format!("POST {path}"), &headers, fields)
    }

    fn opened(&self, login: &str) -> Answer {
        let headers = [
            ("host", "private.example.invalid"),
            ("tailscale-user-login", login),
        ];
        self.send("private", "GET /", &headers, "")
    }

    fn started(&self) -> Value {
        let answer = self.post(REQUESTS, None, &start_body());
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.json()
    }

    /// A request from an address of its own, because one address may ask only a few times.
    fn sent_from(&self, n: usize) -> Value {
        let address = format!("198.51.100.{n}");
        let headers = [
            ("host", "login.example.invalid"),
            ("x-client-address", &*address),
        ];
        let call = format!("POST {REQUESTS}");
        self.send("open", &call, &headers, &start_body().to_string())
            .json()
    }

    fn looked(&self, login: &str, code: &str) -> Answer {
        let form = form(&self.opened(login));
        self.page(login, "/look", &format!("code={code}&form={form}"))
    }

    fn tap(&self, login: &str, code: &str, answer: &str) -> Answer {
        let form = form(&self.looked(login, code));
        self.page(login, "/answer", &format!("answer={answer}&form={form}"))
    }

    fn poll(&self, request: &Value) -> Value {
        let ask = json!({ "requestId": request["requestId"], "claimToken": request["claimToken"] });
        let answer = self.post(&format!("{REQUESTS}/poll"), None, &ask);
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.json()
    }

    fn code(&self, login: &str) -> Value {
        let request = self.started();
        let done = self.tap(login, text(&request, "userCode"), "yes");
        assert_eq!(done.status, 200, "{}", done.body);
        self.poll(&request)
    }

    fn sign_in(&self, login: &str, machine: &str) -> Value {
        let answer = self.post(
            &format!("{AUTH}/session"),
            None,
            &session_body(&self.code(login), machine),
        );
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.json()
    }

    fn relay_pass(&self, session: &Value, machine: &str) -> Answer {
        let (key, number) = computer(machine);
        let ask = json!({ "relayHostId": number, "hostPublicKeyB64": key });
        self.post(
            &format!("{AUTH}/relay-token"),
            Some(text(session, "accessToken")),
            &ask,
        )
    }

    /// Asks for the rights, which needs no more than a good pass.
    fn rights(&self, session: &Value) -> Answer {
        let pass = Some(text(session, "accessToken"));
        self.post(&format!("{AUTH}/capabilities"), pass, &json!({}))
    }

    fn renew(&self, session: &Value) -> Answer {
        let ask = json!({ "refreshToken": session["refreshToken"] });
        self.post(&format!("{AUTH}/refresh"), None, &ask)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.stop();
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("no {key} in {value}"))
}

fn form(answer: &Answer) -> String {
    let (_, rest) = answer
        .body
        .split_once("name=\"form\" value=\"")
        .unwrap_or_else(|| panic!("{}", answer.body));
    rest.split('"').next().unwrap().into()
}

/// A made-up key of a computer and the number that belongs to it.
fn computer(machine: &str) -> (String, String) {
    let key = Sha256::digest(machine);
    let number = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(key));
    (BASE64_STANDARD.encode(key), number[..16].into())
}

fn start_body() -> Value {
    json!({
        "clientId": "orca-server",
        "codeChallenge": BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER)),
        "codeChallengeMethod": "S256",
        "state": "a-state",
        "nonce": "a-nonce",
        "scope": "openid",
        "machineLabel": "box \u{202e}<b>\n",
        "machinePlatform": "linux",
        "localProfileId": "local",
        "previousUserId": "somebody",
    })
}

fn session_body(code: &Value, machine: &str) -> Value {
    json!({
        "code": code["code"],
        "redirectUri": code["redirectUri"],
        "codeVerifier": VERIFIER,
        "nonce": "a-nonce",
        "state": "a-state",
        "localProfileId": "local",
        "machineId": machine,
        "computerKey": computer(machine).0,
    })
}

fn keys(value: &Value) -> Vec<&str> {
    value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn a_computer_signs_in_gets_a_relay_pass_renews_and_signs_out() {
    let s = Service::new();
    let probe = s.send(
        "open",
        &format!("GET {AUTH}/clients/orca-server"),
        &[("x-client-address", "192.0.2.1")],
        "",
    );
    assert_eq!(probe.status, 200);
    let request = s.started();
    assert!(text(&request, "verificationUrl").starts_with(PAGE));
    assert_eq!(s.poll(&request)["status"], "pending");
    let question = s.looked(ANN, text(&request, "userCode"));
    assert!(
        question.body.contains("<bdi>box ??b??</bdi>"),
        "{}",
        question.body
    );
    assert!(question.body.contains("192.0.2.1"));
    let done = s.page(
        ANN,
        "/answer",
        &format!("answer=yes&form={}", form(&question)),
    );
    assert_eq!(done.status, 200);
    let code = s.poll(&request);
    assert_eq!(code["status"], "approved");
    let body = session_body(&code, "m1");
    let first = s.post(&format!("{AUTH}/session"), None, &body).json();
    assert_eq!(s.post(&format!("{AUTH}/session"), None, &body).status, 400);
    assert_eq!(s.poll(&request)["status"], "expired");
    assert_eq!(first["cloud"]["email"], ANN);
    assert_eq!(first["capabilities"]["flags"], json!({ "relay.use": true }));

    let answer = s.relay_pass(&first, "m1");
    assert!(
        answer.head.contains("\r\ndate: "),
        "Orca corrects a wrong clock with it"
    );
    let pass = answer.json();
    assert_eq!(
        keys(&pass),
        ["expiresAt", "relayToken"],
        "Orca refuses any other field"
    );
    let set = s.send("relay", "GET /jwks", &[], "").json();
    assert!(set["keys"][0].get("d").is_none());
    let set: JwkSet = serde_json::from_value(set).unwrap();
    let mut rules = Validation::new(Algorithm::ES256);
    rules.set_audience(&["orca-relay"]);
    rules.set_issuer(&[ISSUER]);
    let key = DecodingKey::from_jwk(&set.keys[0]).unwrap();
    let claims = decode::<Value>(text(&pass, "relayToken"), &key, &rules)
        .unwrap()
        .claims;
    assert_eq!(claims["sub"], first["cloud"]["userId"]);
    assert_eq!(claims["prof"], first["cloud"]["cloudProfileId"]);
    assert_eq!(claims["relayHostId"], computer("m1").1);
    assert_eq!(claims["purpose"], "host-control");
    assert_eq!(
        pass["expiresAt"].as_i64(),
        claims["exp"].as_i64().map(|s| s * 1000)
    );
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let left = claims["exp"].as_u64().unwrap() - now.as_secs();
    assert!((280..=300).contains(&left), "five minutes, not {left} s");

    let second = s.renew(&first).json();
    assert_eq!(second["cloud"], first["cloud"]);
    assert_eq!(s.relay_pass(&first, "m1").status, 401);
    let rights = s.post(
        &format!("{AUTH}/capabilities"),
        Some(text(&second, "accessToken")),
        &json!({}),
    );
    assert_eq!(rights.json()["cloud"], first["cloud"]);
    let out = json!({ "refreshToken": second["refreshToken"] });
    let out = s.post(&format!("{AUTH}/logout"), Some("an old pass"), &out);
    assert_eq!((out.status, out.json()), (200, json!({})));
    assert_eq!(s.relay_pass(&second, "m1").status, 401);
    let gone = s.renew(&second);
    assert_eq!(
        (gone.status, gone.json()["error"].clone()),
        (401, "invalid_refresh_token".into())
    );
}

#[test]
fn everything_else_on_the_open_side_is_closed() {
    let s = Service::new();
    let from = [("x-client-address", "192.0.2.1")];
    for call in [
        "GET /",
        "GET /jwks",
        "GET /look",
        "POST /look",
        "POST /answer",
        "GET /v1/desktop/auth/authorize",
        "GET /v1/desktop/auth/clients/orca-desktop",
        "GET /server-sign-in/code",
        "POST /v1/desktop/auth/profile",
        "POST /v1/desktop/auth/org",
        "POST /v1/desktop/auth/connector-token",
        "POST /v1/desktop/account/deletion",
        "GET /v1/server-sign-in/requests/poll",
        "PUT /v1/desktop/auth/session",
    ] {
        assert_eq!(s.send("open", call, &from, "{}").status, 404, "{call}");
    }
    for call in ["GET /", "POST /jwks", "POST /v1/desktop/auth/relay-token"] {
        assert_eq!(s.send("relay", call, &from, "{}").status, 404, "{call}");
    }
    let big = json!({ "refreshToken": "x".repeat(17_000) });
    assert_eq!(s.post(&format!("{AUTH}/refresh"), None, &big).status, 413);
    for (key, value) in [
        ("clientId", "orca-desktop"),
        ("codeChallengeMethod", "plain"),
    ] {
        let mut body = start_body();
        body[key] = value.into();
        assert_eq!(s.post(REQUESTS, None, &body).status, 400, "{key}");
    }
}

#[test]
fn only_the_address_from_the_front_counts() {
    let mut s = Service::new();
    let body = start_body().to_string();
    let start = |s: &Service, headers: &[(&str, &str)]| {
        s.send("open", &format!("POST {REQUESTS}"), headers, &body)
            .status
    };
    for i in 0..5 {
        let own = format!("198.51.100.{i}");
        let headers = [
            ("x-client-address", "192.0.2.1"),
            ("x-forwarded-for", &*own),
            ("forwarded", &*own),
        ];
        assert_eq!(start(&s, &headers), 200);
    }
    let same = [
        ("x-client-address", "192.0.2.1"),
        ("x-forwarded-for", "198.51.100.9"),
    ];
    assert_eq!(start(&s, &same), 429);
    assert_eq!(start(&s, &[]), 400);
    let strange = [("x-client-address", "192.0.2.7"), ("host", "a.invalid")];
    assert_eq!(start(&s, &strange), 421, "another name");
    assert_eq!(
        start(
            &s,
            &[
                ("x-client-address", "192.0.2.8"),
                ("x-client-address", "192.0.2.9")
            ]
        ),
        400
    );
    for i in 0..5 {
        assert_eq!(
            start(&s, &[("x-client-address", &format!("2001:db8:1:2::{i}"))]),
            200
        );
    }
    assert_eq!(
        start(&s, &[("x-client-address", "2001:db8:1:2:9:9:9:9")]),
        429
    );
    assert_eq!(start(&s, &[("x-client-address", "2001:db8:1:3::1")]), 200);
    // The limit is in the store, so a start of the service does not lift it.
    s.stop();
    s.start();
    assert_eq!(start(&s, &same), 429);
}

#[test]
fn a_stranger_with_wrong_passes_is_slowed_and_others_are_not() {
    let mut s = Service::new();
    s.address = "192.0.2.9".into();
    let ann = s.sign_in(ANN, "m1");
    let request = s.started();
    s.address = "192.0.2.1".into();
    let junk = json!({ "refreshToken": "junk" });
    for _ in 0..300 {
        assert_eq!(s.post(&format!("{AUTH}/refresh"), None, &junk).status, 401);
    }
    assert_eq!(s.post(&format!("{AUTH}/refresh"), None, &junk).status, 429);
    assert_eq!(
        s.poll(&request)["status"],
        "slow_down",
        "Orca gives up at any other answer"
    );
    s.address = "192.0.2.2".into();
    assert_eq!(s.relay_pass(&ann, "m1").status, 200);
}

#[test]
fn every_call_without_a_good_pass_counts_before_anything_else() {
    let mut s = Service::new();
    let request = s.started();
    let claim = json!({ "requestId": request["requestId"], "claimToken": request["claimToken"] });
    let big = json!({ "refreshToken": "x".repeat(17_000) });
    let junk = json!({ "refreshToken": "junk" });
    let calls = [
        (format!("POST {AUTH}/logout"), &junk, 200),
        (format!("POST {REQUESTS}/close"), &claim, 200),
        ("POST /nothing".into(), &junk, 404),
        ("PUT /nothing".into(), &junk, 404),
        (format!("GET {AUTH}/clients/orca-server"), &junk, 200),
        (format!("POST {AUTH}/refresh"), &big, 413),
    ];
    for (i, (call, body, status)) in calls.iter().enumerate() {
        let from = format!("198.51.100.{i}");
        let send = || {
            s.send(
                "open",
                call,
                &[("x-client-address", &from)],
                &body.to_string(),
            )
        };
        for n in 0..300 {
            assert_eq!(send().status, *status, "{call} {n}");
        }
        assert_eq!(send().status, 429, "{call}");
    }
    assert!(!s.log().contains("sign-out"), "nobody was signed out");

    // A good pass costs its address nothing until its own limit is reached.
    s.address = "192.0.2.2".into();
    let all: Vec<_> = (0..6).map(|n| s.sign_in(ANN, &format!("m{n}"))).collect();
    s.address = "192.0.2.3".into();
    for session in &all {
        for _ in 0..40 {
            assert_eq!(s.rights(session).status, 200);
        }
    }
    let mut last = s.renew(&all[0]);
    for _ in 1..20 {
        last = s.renew(&last.json());
        assert_eq!(last.status, 200);
    }
    for session in &all[1..=3] {
        for _ in 0..20 {
            assert_eq!(s.renew(session).status, 200);
        }
    }
    assert_eq!(s.renew(&last.json()).status, 429);
    assert_eq!(s.rights(&all[4]).status, 429);
    for _ in 0..298 {
        assert_eq!(s.renew(&json!({ "refreshToken": "junk" })).status, 401);
    }
    assert_eq!(s.renew(&json!({ "refreshToken": "junk" })).status, 429);
}

#[test]
fn many_calls_at_once_get_no_more_than_one_by_one() {
    let s = Service::new();
    let junk = json!({ "refreshToken": "junk" });
    for _ in 0..299 {
        assert_eq!(s.renew(&junk).status, 401);
    }
    let at_once = |times: usize, call: &(dyn Fn(usize) -> u16 + Sync), wanted| {
        let start = std::sync::Barrier::new(times);
        let found = std::thread::scope(|scope| {
            let all: Vec<_> = (0..times)
                .map(|i| {
                    let start = &start;
                    scope.spawn(move || {
                        start.wait();
                        call(i)
                    })
                })
                .collect();
            all.into_iter()
                .map(|one| one.join().unwrap())
                .collect::<Vec<_>>()
        });
        found.iter().filter(|status| **status == wanted).count()
    };
    assert_eq!(at_once(100, &|_| s.renew(&junk).status, 401), 1);
    let forms: Vec<_> = (0..16).map(|_| form(&s.opened(ANN))).collect();
    let look = |i: usize| {
        s.page(ANN, "/look", &format!("code=AAAA-AAAA&form={}", forms[i]))
            .status
    };
    assert_eq!(at_once(16, &look, 404), 10);
}

#[test]
fn a_confirmed_request_cannot_be_asked_without_end() {
    let s = Service::new();
    let request = s.started();
    s.tap(ANN, text(&request, "userCode"), "yes");
    let mut code = Value::Null;
    for _ in 0..40 {
        code = s.poll(&request);
        assert_eq!(code["status"], "approved");
    }
    assert_eq!(s.poll(&request)["status"], "slow_down");
    let done = s.post(&format!("{AUTH}/session"), None, &session_body(&code, "m1"));
    assert_eq!(done.status, 200, "the last code is still good");
}

#[test]
fn a_long_request_number_is_never_kept_by_the_limit() {
    let s = Service::new();
    let ask = json!({ "requestId": "a".repeat(17), "claimToken": "a" });
    for _ in 0..41 {
        let answer = s.post(&format!("{REQUESTS}/poll"), None, &ask);
        assert_eq!(answer.status, 404, "{}", answer.body);
    }
}

#[test]
fn a_connection_carries_one_call() {
    let s = Service::new();
    for side in ["open", "private", "relay"] {
        let mut stream = UnixStream::connect(s.socket(side)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let call = "GET / HTTP/1.1\r\nhost: a\r\n\r\n";
        stream.write_all(call.repeat(3).as_bytes()).unwrap();
        let mut answer = Vec::new();
        let mut part = [0; 4096];
        // The end can come as a reset, because calls were left unread.
        while let Ok(read) = stream.read(&mut part) {
            if read == 0 {
                break;
            }
            answer.extend_from_slice(&part[..read]);
        }
        let answer = String::from_utf8(answer).unwrap();
        assert_eq!(answer.matches("HTTP/1.1 ").count(), 1, "{side}: {answer}");
    }
}

#[test]
fn a_stolen_pass_serves_no_other_computer() {
    let s = Service::new();
    let ann = s.sign_in(ANN, "m1");
    let ask = json!({ "refreshToken": ann["refreshToken"], "computerKey": computer("thief").0 });
    let stolen = s.post(&format!("{AUTH}/refresh"), None, &ask);
    assert_eq!(
        (stolen.status, stolen.json()["error"].clone()),
        (401, "invalid_refresh_token".into())
    );
    assert_eq!(s.relay_pass(&ann, "m1").status, 401, "a new tap is needed");
    assert!(s.log().contains(" ended: "));
}

#[test]
fn a_stolen_access_pass_cannot_keep_the_computer_from_its_renewal() {
    let mut s = Service::new();
    let ann = s.sign_in(ANN, "m1");
    s.address = "192.0.2.66".into();
    while s.rights(&ann).status == 200 {}
    s.address = "192.0.2.1".into();
    let new = s.renew(&ann);
    assert_eq!(new.status, 200, "the renewal is what ends the stolen pass");
    assert_eq!(s.rights(&ann).status, 401);
}

#[test]
fn a_sign_out_with_an_old_pass_is_told_in_the_log() {
    let s = Service::new();
    let first = s.sign_in(ANN, "m1");
    let second = s.renew(&first).json();
    assert_eq!(s.relay_pass(&second, "m1").status, 200);
    let out = json!({ "refreshToken": first["refreshToken"] });
    assert_eq!(s.post(&format!("{AUTH}/logout"), None, &out).status, 401);
    assert_eq!(s.relay_pass(&second, "m1").status, 401);
    assert!(s.log().contains(" ended: "));
}

#[test]
fn the_page_takes_only_its_own_forms_from_a_known_person() {
    let s = Service::new();
    let request = s.started();
    let code = text(&request, "userCode");
    let (host, origin) = (("host", "private.example.invalid"), ("origin", PAGE));
    let ann = ("tailscale-user-login", ANN);
    let get = |headers: &[(&str, &str)]| s.send("private", "GET /", headers, "");
    let fine = get(&[host, ann]);
    assert_eq!(fine.status, 200);
    for header in [
        "frame-ancestors 'none'",
        "default-src 'none'",
        "x-frame-options: deny",
        "referrer-policy: same-origin",
        "cache-control: no-store",
    ] {
        assert!(fine.head.contains(header), "{header}");
    }
    assert_eq!(get(&[host]).status, 403, "nobody");
    assert_eq!(
        get(&[("host", "evil.example"), ann]).status,
        403,
        "another name"
    );
    assert_eq!(
        get(&[host, ann, ("tailscale-user-login", BEN)]).status,
        403,
        "two names"
    );
    assert_eq!(
        get(&[host, ("tailscale-user-login", "eve@example.invalid")]).status,
        403,
        "not on the list"
    );

    let look = |headers: &[(&str, &str)]| {
        let fields = format!("code={code}&form={}", form(&s.opened(ANN)));
        s.send("private", "POST /look", headers, &fields).status
    };
    assert_eq!(look(&[host, ann, origin]), 200);
    assert_eq!(look(&[host, ann]), 403, "no origin");
    assert_eq!(look(&[host, ann, ("origin", "null")]), 403);
    assert_eq!(look(&[host, ann, ("origin", "https://evil.example")]), 403);
    assert_eq!(
        look(&[host, ann, origin, ("sec-fetch-site", "cross-site")]),
        403
    );
    let link = s.send(
        "private",
        &format!("GET /look?code={code}"),
        &[host, ann],
        "",
    );
    assert_eq!(link.status, 404, "a link leads to no question");
    for path in ["/mail", "/prove"] {
        let status = s.page(ANN, path, &format!("form={}", form(&s.opened(ANN))));
        assert_eq!(status.status, 404, "no second proof without a project");
    }

    // A form value works once, for one person and for one purpose.
    let value = form(&s.opened(ANN));
    assert_eq!(
        s.page(ANN, "/look", &format!("code={code}&form={value}"))
            .status,
        200
    );
    assert_eq!(
        s.page(ANN, "/look", &format!("code={code}&form={value}"))
            .status,
        403
    );
    let value = form(&s.opened(ANN));
    assert_eq!(
        s.page(BEN, "/look", &format!("code={code}&form={value}"))
            .status,
        403
    );
    let value = form(&s.opened(ANN));
    assert_eq!(
        s.page(ANN, "/answer", &format!("answer=yes&form={value}"))
            .status,
        403
    );
    assert_eq!(s.page(ANN, "/answer", "answer=yes").status, 403);
    assert_eq!(
        s.poll(&request)["status"],
        "pending",
        "nothing of this was a yes"
    );

    // Two open questions for one request. The first answer counts, the second does not.
    let forms = [form(&s.looked(ANN, code)), form(&s.looked(BEN, code))];
    assert_eq!(
        s.page(ANN, "/answer", &format!("answer=no&form={}", forms[0]))
            .status,
        200
    );
    assert_eq!(
        s.page(BEN, "/answer", &format!("answer=yes&form={}", forms[1]))
            .status,
        409
    );
    assert_eq!(s.poll(&request)["status"], "denied");
}

#[test]
fn wrong_codes_lock_only_the_person_who_typed_them() {
    let s = Service::new();
    let request = s.started();
    let code = text(&request, "userCode");
    for _ in 0..10 {
        assert_eq!(s.looked(ANN, "AAAA-AAAA").status, 404);
    }
    assert_eq!(s.looked(ANN, code).status, 429);
    assert_eq!(
        s.looked(BEN, &code.to_lowercase().replace('-', "+")).status,
        200
    );
}

#[test]
fn another_account_gets_nowhere_with_passes_and_numbers() {
    let s = Service::new();
    let (ann, ben) = (s.sign_in(ANN, "m1"), s.sign_in(BEN, "m2"));
    for name in ["userId", "cloudProfileId", "email"] {
        assert_ne!(ann["cloud"][name], ben["cloud"][name], "{name}");
    }
    assert_eq!(
        s.relay_pass(&ben, "m1").status,
        401,
        "the computer of the other account"
    );
    let (key, _) = computer("m2");
    let mixed = json!({ "relayHostId": computer("m1").1, "hostPublicKeyB64": key });
    let mixed = s.post(
        &format!("{AUTH}/relay-token"),
        Some(text(&ben, "accessToken")),
        &mixed,
    );
    assert_eq!(mixed.status, 400);
    // A key of another length with its right number, and a key in another spelling.
    let odd = |length, spelled: fn(String) -> String| {
        let key = vec![7; length];
        let number = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&key))[..16].to_owned();
        json!({ "relayHostId": number, "hostPublicKeyB64": spelled(BASE64_STANDARD.encode(key)) })
    };
    for ask in [odd(33, |k| k), odd(32, |k| k.replace('=', ""))] {
        let pass = Some(text(&ben, "accessToken"));
        assert_eq!(
            s.post(&format!("{AUTH}/relay-token"), pass, &ask).status,
            400
        );
    }
    let mut asks = [
        session_body(&s.code(ANN), "m3"),
        session_body(&s.code(ANN), "m3"),
    ];
    asks[0]["computerKey"] = "no key".into();
    asks[1]["redirectUri"] = "https://elsewhere.example.invalid".into();
    for ask in asks {
        assert_eq!(s.post(&format!("{AUTH}/session"), None, &ask).status, 400);
    }
    let out = json!({ "refreshToken": ann["refreshToken"] });
    assert_eq!(
        s.post(
            &format!("{AUTH}/logout"),
            Some(text(&ben, "accessToken")),
            &out
        )
        .status,
        401
    );
    assert_eq!(s.relay_pass(&ann, "m1").status, 200);
    let again = s.sign_in(ANN, "m1");
    assert_eq!(s.relay_pass(&again, "m1").status, 200);
    let earlier = s.relay_pass(&ann, "m1").status;
    assert_eq!(earlier, 401, "a computer has one sign-in");

    let (mine, other) = (s.started(), s.started());
    for path in ["poll", "close"] {
        let ask = json!({ "requestId": mine["requestId"], "claimToken": other["claimToken"] });
        assert_eq!(
            s.post(&format!("{REQUESTS}/{path}"), None, &ask).status,
            404,
            "{path}"
        );
    }
    assert_eq!(s.poll(&mine)["status"], "pending");
    let stop = json!({ "requestId": mine["requestId"], "claimToken": mine["claimToken"] });
    assert_eq!(
        s.post(&format!("{REQUESTS}/close"), None, &stop).status,
        200
    );
    assert_eq!(s.poll(&mine)["status"], "expired");
}

#[test]
fn a_removed_person_is_out_in_a_running_service() {
    let s = Service::new();
    let (ann, ben) = (s.sign_in(ANN, "m1"), s.sign_in(BEN, "m2"));
    let list = s.done(&["show"]);
    assert_eq!(list.matches(" allowed, since 20").count(), 2, "{list}");
    assert!(list.contains("  name ann@example.invalid\n  computer "));
    assert!(s.run(&["remove", ANN]).status.success());
    assert!(!s.run(&["remove", "eve@example.invalid"]).status.success());
    assert_eq!(s.relay_pass(&ann, "m1").status, 401);
    assert_eq!(s.renew(&ann).json()["error"], "invalid_refresh_token");
    assert_eq!(s.opened(ANN).status, 403);
    assert_eq!(s.relay_pass(&ben, "m2").status, 200);
}

#[test]
fn a_new_account_gets_in_only_after_a_word_on_the_server() {
    let s = Service::new();
    let (eve, issuer) = ("eve@example.invalid", "https://p.example.invalid/auth/v1");
    assert!(!s.run(&["allow", eve]).status.success(), "nobody knows eve");
    let account = s.done(&["connect", eve]);
    let account = account.trim();
    assert_eq!(s.opened(eve).status, 403, "known, but not allowed");
    assert!(
        s.done(&["show"])
            .contains(&format!("{account} not allowed, since 20"))
    );
    s.done(&["allow", account]);
    let first = s.sign_in(eve, "m9");
    assert_eq!(first["cloud"]["email"], eve);
    assert_eq!(first["cloud"]["userId"], format!("user-{account}"));

    // A second name leads to the same account. A mail address at a sign-in service opens nothing.
    let again = s.done(&["connect", "eva@example.invalid", "--account", eve]);
    assert_eq!(again.trim(), account);
    let second = s.sign_in("eva@example.invalid", "m8");
    assert_eq!(second["cloud"]["userId"], first["cloud"]["userId"]);
    s.done(&[
        "connect",
        "dan@example.invalid",
        "--issuer",
        issuer,
        "--account",
        account,
    ]);
    assert_eq!(s.opened("dan@example.invalid").status, 403);
    assert!(
        s.done(&["show"])
            .contains(&format!("  sign-in dan@example.invalid at {issuer}\n"))
    );
    assert!(!s.run(&["connect", ANN, "--account", eve]).status.success());

    s.done(&["disconnect", eve]);
    assert_eq!(s.opened(eve).status, 403);
    assert_eq!(s.opened("eva@example.invalid").status, 200);
    assert_eq!(s.rights(&first).status, 200, "its computers stay");
    s.done(&["remove", account]);
    assert_eq!(s.opened("eva@example.invalid").status, 403);
    s.done(&["allow", account]);
    for old in [&first, &second] {
        assert_eq!(s.rights(old).status, 401, "each computer needs a new tap");
    }
}

#[test]
fn a_locked_or_broken_store_lets_nobody_in() {
    let s = Service::new();
    let ann = s.sign_in(ANN, "m1");
    let code = s.code(ANN);
    let db = rusqlite::Connection::open(s.data().join("account.db")).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(
        s.post(&format!("{AUTH}/session"), None, &session_body(&code, "m3"))
            .status,
        503
    );
    assert_eq!(s.renew(&ann).status, 503);
    db.execute_batch("ROLLBACK").unwrap();
    let ann = s.renew(&ann).json();
    assert_eq!(s.relay_pass(&ann, "m1").status, 200, "it goes on by itself");

    db.execute_batch("PRAGMA foreign_keys = OFF; ALTER TABLE accounts RENAME TO gone")
        .unwrap();
    let answers = [
        s.relay_pass(&ann, "m1"),
        s.renew(&ann),
        s.post(
            &format!("{AUTH}/capabilities"),
            Some(text(&ann, "accessToken")),
            &json!({}),
        ),
        s.post(&format!("{AUTH}/session"), None, &session_body(&code, "m3")),
        s.opened(ANN),
    ];
    assert_eq!(answers.map(|a| a.status), [503; 5]);
}

#[test]
fn the_service_starts_only_behind_closed_doors() {
    let mut s = Service::prepared();
    let set = |path: &Path, mode| fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    let run = s.home.path().join("run");
    for side in ["open", "private", "relay"] {
        for mode in [0o755, 0o770] {
            set(&run.join(side), mode);
            assert!(s.refused_start().contains("mode 0750"), "{side} {mode:o}");
        }
        set(&run.join(side), 0o750);
    }
    s.start();
    assert!(s.refused_start().contains("another service"));
    let mode = fs::metadata(s.socket("private"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o660);
    let key = s.data().join("signing-key.der");
    for file in fs::read_dir(key.parent().unwrap()).unwrap().flatten() {
        let mode = file.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{:?}", file.file_name());
    }
    let before = s.send("relay", "GET /jwks", &[], "").body;
    // A killed service leaves its sockets. The next one takes them over and keeps the key.
    s.stop();
    s.start();
    assert_eq!(s.send("relay", "GET /jwks", &[], "").body, before);
    s.stop();
    let db = s.data().join("account.db");
    for (path, mode) in [(key.clone(), 0o640), (db.clone(), 0o640), (s.data(), 0o750)] {
        set(&path, mode);
        assert!(
            s.refused_start().contains("this user alone"),
            "{}",
            path.display()
        );
        set(&path, mode & 0o700);
    }
    let elsewhere = s.data().join("elsewhere");
    fs::rename(&db, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &db).unwrap();
    assert!(s.refused_start().contains("this user alone"));
    fs::rename(&elsewhere, &db).unwrap();
    // A socket that refuses for another reason may still be in use.
    let (folder, socket) = (run.join("open"), run.join("open/socket"));
    set(&socket, 0);
    assert!(s.refused_start().contains("another service"));
    fs::remove_file(&socket).unwrap();
    fs::write(&socket, "a file").unwrap();
    assert!(s.refused_start().contains("another file named socket"));
    fs::remove_file(&socket).unwrap();
    let real = run.join("real");
    fs::rename(&folder, &real).unwrap();
    std::os::unix::fs::symlink(&real, &folder).unwrap();
    assert!(s.refused_start().contains("must be a folder"));
    fs::remove_file(&folder).unwrap();
    fs::rename(&real, &folder).unwrap();
    // A key that cannot be read is no reason to make another one in its place.
    let kept = fs::read(&key).unwrap();
    set(&key, 0);
    assert!(s.refused_start().contains("signing-key.der"));
    set(&key, 0o600);
    assert_eq!(fs::read(&key).unwrap(), kept);
    fs::write(&key, "no key").unwrap();
    assert!(s.refused_start().contains("holds no signing key"));
    fs::remove_file(&key).unwrap();
    s.start();
    assert_ne!(
        s.send("relay", "GET /jwks", &[], "").body,
        before,
        "a new key after a theft"
    );
}

#[test]
fn one_folder_has_one_service_at_a_time() {
    let mut s = Service::new();
    let socket = s.socket("open");
    let lock = s.data().join("service.lock");
    // The queue of this socket is full, so a second start that asks it would wait for ever.
    let kept = socket.with_extension("kept");
    fs::rename(&socket, &kept).unwrap();
    let busy = UnixListener::bind(&socket).unwrap();
    rustix::net::listen(&busy, 0).unwrap();
    let waiting = UnixStream::connect(&socket).unwrap();
    let before = fs::metadata(&socket).unwrap().ino();
    let begun = Instant::now();
    assert!(s.refused_start().contains("already runs in this folder"));
    assert!(begun.elapsed() < Duration::from_secs(10));
    assert_eq!(fs::metadata(&socket).unwrap().ino(), before);
    drop((waiting, busy));
    fs::rename(&kept, &socket).unwrap();
    assert_eq!(s.send("relay", "GET /jwks", &[], "").status, 200);
    // The system gives the lock of a killed service back. Its file stays.
    s.stop();
    assert!(lock.exists());
    s.start();
    s.stop();
    let elsewhere = s.data().join("elsewhere");
    fs::rename(&lock, &elsewhere).unwrap();
    let nowhere = s.data().join("nowhere");
    for target in [&elsewhere, &nowhere] {
        std::os::unix::fs::symlink(target, &lock).unwrap();
        assert!(s.refused_start().contains("service.lock"));
        fs::remove_file(&lock).unwrap();
    }
    assert!(!nowhere.exists(), "a file was made through the link");
    fs::rename(&elsewhere, &lock).unwrap();
    fs::set_permissions(&lock, Permissions::from_mode(0o640)).unwrap();
    assert!(s.refused_start().contains("service.lock"));
    fs::set_permissions(&lock, Permissions::from_mode(0o600)).unwrap();
    // A folder of its own does not help a second service that wants the same sockets.
    s.start();
    let (data, other) = (s.data(), s.home.path().join("other"));
    fs::rename(&data, &other).unwrap();
    assert!(s.refused_start().contains("another service answers here"));
}

#[test]
fn the_log_holds_no_pass_no_code_and_no_name() {
    let s = Service::new();
    let request = s.started();
    s.tap(ANN, text(&request, "userCode"), "yes");
    let code = s.poll(&request);
    let first = s
        .post(&format!("{AUTH}/session"), None, &session_body(&code, "m1"))
        .json();
    let pass = s.relay_pass(&first, "m1").json();
    let second = s.renew(&first).json();
    s.relay_pass(&second, "m1");
    s.renew(&first);
    let log = s.log();
    for event in [
        "ready",
        "started",
        "confirmed",
        "made for account",
        "got a relay pass",
        "renewed",
        "ended",
    ] {
        assert!(log.contains(event), "{event} is missing in {log}");
    }
    let id = text(&request, "requestId");
    assert!(log.contains(&format!("request {} started", &id[..8])));
    let secrets = [
        text(&request, "claimToken"),
        text(&request, "userCode"),
        text(&code, "code"),
        text(&first, "accessToken"),
        text(&first, "refreshToken"),
        text(&second, "accessToken"),
        text(&second, "refreshToken"),
        text(&pass, "relayToken"),
        ANN,
        "box",
        "192.0.2.1",
    ];
    for secret in secrets {
        assert!(!log.contains(secret));
    }
}
