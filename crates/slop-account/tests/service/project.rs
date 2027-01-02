//! An invented project that answers like the sign-in server of Supabase. People, codes, keys and
//! passes are made for each test.

use super::*;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use jsonwebtoken::{EncodingKey, Header, encode, jwk::Jwk};
use rustls::{
    ServerConfig, ServerConnection, StreamOwned,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
};
use std::{
    collections::HashMap,
    net::TcpListener,
    sync::{Arc, Mutex, MutexGuard},
    thread,
};

pub const KEY: &str = "sb_publishable_invented";
const KID: &str = "key-1";

#[derive(Default)]
pub struct State {
    /// Mail address and number of each person.
    pub people: HashMap<String, String>,
    /// The code of the last mail to each address.
    codes: HashMap<String, String>,
    /// Passes of everybody who is signed in, with the number of the person.
    pub sessions: HashMap<String, String>,
    /// What goes wrong with the calls that name this address.
    faults: HashMap<String, &'static str>,
    /// What goes wrong for everybody.
    pub fault: &'static str,
    pub calls: Vec<String>,
    /// Everything that no log may hold.
    pub secrets: Vec<String>,
}

pub struct Project {
    pub origin: String,
    pub home: tempfile::TempDir,
    state: Arc<Mutex<State>>,
}

struct Keys {
    own: EncodingKey,
    other: EncodingKey,
    public: Value,
}

fn key() -> EncodingKey {
    let pair = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING).unwrap();
    EncodingKey::from_ec_der(pair.to_pkcs8v1().unwrap().as_ref())
}

/// A pass as the project writes it, or with one thing wrong.
fn pass(keys: &Keys, issuer: &str, number: &str, fault: &str, round: usize) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let now = i64::try_from(now.as_secs()).unwrap();
    let mut claims = json!({
        "iss": issuer, "aud": "authenticated", "sub": number, "iat": now, "exp": now + 3600,
        "role": "authenticated", "session_id": format!("session-{round}"),
    });
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some(KID.into());
    let mut signer = &keys.own;
    let public = EncodingKey::from_secret(keys.public.to_string().as_bytes()).unwrap();
    match fault {
        "issuer" => claims["iss"] = "https://other.example.invalid/auth/v1".into(),
        "issuer with a slash" => claims["iss"] = format!("{issuer}/").into(),
        "audience" => claims["aud"] = "anon".into(),
        "no audience" => drop(claims.as_object_mut().unwrap().remove("aud")),
        "key" => signer = &keys.other,
        "unknown key" => header.kid = Some("key-2".into()),
        "no key" => header.kid = None,
        "key of another kind" | "key for encryption" => header.kid = Some(fault.into()),
        "old" => claims["exp"] = (now - 1).into(),
        "endless" => drop(claims.as_object_mut().unwrap().remove("exp")),
        "not yet" => claims["nbf"] = (now + 600).into(),
        "nobody" => claims["sub"] = "".into(),
        "secret key" => {
            header.alg = Algorithm::HS256;
            signer = &public;
        }
        _ => (),
    }
    let pass = encode(&header, &claims, signer).unwrap();
    match fault {
        "unsigned" => {
            let head = BASE64_URL_SAFE_NO_PAD.encode(r#"{"alg":"none","typ":"JWT","kid":"key-1"}"#);
            format!("{head}.{}.", pass.split('.').nth(1).unwrap())
        }
        "no signature" => pass[..=pass.rfind('.').unwrap()].into(),
        "changed" => {
            claims["sub"] = "number-of-ann".into();
            let body = BASE64_URL_SAFE_NO_PAD.encode(claims.to_string());
            let mut parts: Vec<_> = pass.split('.').collect();
            parts[1] = &body;
            parts.join(".")
        }
        _ => pass,
    }
}

impl State {
    fn answer(&mut self, keys: &Keys, origin: &str, head: &str, body: &str) -> (u16, String) {
        let (call, ask) = (
            head.lines().next().unwrap_or_default(),
            serde_json::from_str::<Value>(body).unwrap_or_default(),
        );
        let call = call.trim_end_matches(" HTTP/1.1").to_owned();
        let header = |name: &str| {
            let mut lines = head.lines().filter_map(|line| line.split_once(": "));
            lines
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|l| l.1)
        };
        self.calls.push(call.clone());
        if header("apikey") != Some(KEY) {
            return (401, r#"{"message":"Invalid API key"}"#.into());
        }
        let mail = ask["email"].as_str().unwrap_or_default().to_owned();
        let round = self.calls.len();
        let wrong = json!({ "code": 403, "error_code": "otp_expired" }).to_string();
        match call.as_str() {
            "POST /auth/v1/otp" => {
                let known = self.people.contains_key(&mail);
                if !known && ask["create_user"] == json!(false) {
                    return (422, r#"{"code":422,"error_code":"otp_disabled"}"#.into());
                }
                if !known {
                    self.people.insert(mail.clone(), format!("made-{round}"));
                }
                if self.fault == "too many" {
                    return (429, r#"{"error_code":"over_email_send_rate_limit"}"#.into());
                }
                self.secrets.push(mail.clone());
                self.codes.insert(mail, format!("{:06}", 730_000 + round));
                (200, "{}".into())
            }
            "POST /auth/v1/verify" => {
                let right = self
                    .codes
                    .get(&mail)
                    .is_some_and(|code| ask["token"] == **code);
                if !right || ask["type"] != "email" {
                    return (403, wrong);
                }
                self.secrets.extend(self.codes.remove(&mail));
                let number = self.people[&mail].clone();
                let fault = self.faults.get(&mail).copied().unwrap_or_default();
                let issuer = format!("{origin}/auth/v1");
                let pass = pass(keys, &issuer, &number, fault, round);
                self.sessions.insert(pass.clone(), number);
                self.secrets.push(pass.clone());
                // A real answer tells much about the person, so it is long.
                let user = json!({ "id": "number-of-ann", "user_metadata": "x".repeat(10_000) });
                let answer = json!({ "access_token": pass, "refresh_token": "r", "user": user });
                (200, answer.to_string())
            }
            "GET /auth/v1/.well-known/jwks.json" if self.fault == "no keys" => (500, "{}".into()),
            "GET /auth/v1/.well-known/jwks.json" => (200, keys.public.to_string()),
            "POST /auth/v1/logout?scope=global" => {
                if self.fault == "stuck once" {
                    self.fault = "";
                    return (500, "{}".into());
                }
                let pass = header("authorization").and_then(|h| h.strip_prefix("Bearer "));
                let Some(number) = pass.and_then(|p| self.sessions.get(p)).cloned() else {
                    return (403, r#"{"error_code":"session_not_found"}"#.into());
                };
                self.sessions.retain(|_, other| *other != number);
                (204, String::new())
            }
            _ => (404, "{}".into()),
        }
    }
}

fn serve(listener: TcpListener, tls: Arc<ServerConfig>, state: Arc<Mutex<State>>, origin: String) {
    let (own, other) = (key(), key());
    let public = Jwk::from_encoding_key(&own, Algorithm::ES256).unwrap();
    let mut public = serde_json::to_value(public).unwrap();
    let mut named = |name: &str, kind: &str, goal: &str| {
        public["kid"] = name.into();
        public["alg"] = kind.into();
        public["use"] = goal.into();
        public.clone()
    };
    let public = json!({ "keys": [
        named(KID, "ES256", "sig"),
        named("key of another kind", "ES384", "sig"),
        named("key for encryption", "ES256", "enc"),
    ] });
    let keys = Arc::new(Keys { own, other, public });
    for stream in listener.incoming().flatten() {
        let (tls, state, origin, keys) = (tls.clone(), state.clone(), origin.clone(), keys.clone());
        thread::spawn(move || {
            let fault = state.lock().unwrap().fault;
            if fault == "silent" {
                state.lock().unwrap().calls.push("silent".into());
                return thread::sleep(Duration::from_secs(30));
            }
            let mut stream = StreamOwned::new(ServerConnection::new(tls).unwrap(), stream);
            let (mut text, mut part) = (String::new(), [0; 4096]);
            let (head, body) = loop {
                let Ok(n @ 1..) = stream.read(&mut part) else {
                    return;
                };
                text += std::str::from_utf8(&part[..n]).unwrap();
                let Some((head, body)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let lower = head.to_ascii_lowercase();
                let length = lower.split_once("content-length: ");
                let length = length.map_or(0, |(_, l)| l.lines().next().unwrap().parse().unwrap());
                if body.len() >= length {
                    break (head.to_owned(), body.to_owned());
                }
            };
            let (status, body, more) = match fault {
                "broken" => (502, "<html>".into(), String::new()),
                "odd" => (200, "x".into(), String::new()),
                "huge" => (200, format!("\"{}\"", "x".repeat(200_000)), String::new()),
                other if other.starts_with("https://") => {
                    (302, String::new(), format!("location: {other}\r\n"))
                }
                _ => {
                    if fault == "slow" && head.contains("/verify") {
                        thread::sleep(Duration::from_millis(1500));
                    }
                    let (status, body) = state.lock().unwrap().answer(&keys, &origin, &head, &body);
                    (status, body, String::new())
                }
            };
            let text = format!(
                "HTTP/1.1 {status} x\r\n{more}content-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(text.as_bytes());
            stream.conn.send_close_notify();
            let _ = stream.flush();
        });
    }
}

impl Project {
    pub fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let rules = "[req]\ndistinguished_name=n\nx509_extensions=e\nprompt=no\n[n]\nCN=localhost\n\
                     [e]\nsubjectAltName=DNS:localhost\nbasicConstraints=critical,CA:FALSE\n";
        fs::write(home.path().join("rules"), rules).unwrap();
        let made = Command::new("openssl")
            .current_dir(home.path())
            .args(["req", "-x509", "-newkey", "ec", "-pkeyopt"])
            .args(["ec_paramgen_curve:prime256v1", "-nodes", "-days", "2"])
            .args(["-config", "rules", "-keyout", "key.pem", "-out", "ca.pem"])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        let file = |name| home.path().join(name);
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let tls = ServerConfig::builder_with_provider(provider.into())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from_pem_file(file("ca.pem")).unwrap()],
                PrivateKeyDer::from_pem_file(file("key.pem")).unwrap(),
            )
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!(
            "https://localhost:{}",
            listener.local_addr().unwrap().port()
        );
        let state = Arc::<Mutex<State>>::default();
        let (shared, own) = (state.clone(), origin.clone());
        thread::spawn(move || serve(listener, Arc::new(tls), shared, own));
        Self {
            origin,
            home,
            state,
        }
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    pub fn person(&self, mail: &str, number: &str) {
        self.state().people.insert(mail.into(), number.into());
    }

    pub fn fault_for(&self, mail: &str, fault: &'static str) {
        self.state().faults.insert(mail.into(), fault);
    }

    pub fn code(&self, mail: &str) -> String {
        self.state().codes.get(mail).cloned().expect("a mail")
    }

    /// Waits until nobody is signed in there any more.
    pub fn empties(&self) {
        let end = Instant::now() + Duration::from_secs(10);
        while !self.state().sessions.is_empty() {
            assert!(Instant::now() < end, "somebody is still signed in");
            thread::sleep(Duration::from_millis(20));
        }
    }
}
