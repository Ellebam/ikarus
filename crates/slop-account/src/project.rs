//! The second proof. Our project at Supabase says who a person is, once, with a code by mail.
//!
//! This is the only part of the program that calls out, and it calls one address. It follows no
//! redirect, takes no proxy from its surroundings and keeps no connection open. Mail address, code
//! and pass stay in memory. An error never carries a word of the answer.

use crate::{Result, store::Name};
use jsonwebtoken::{
    Algorithm, DecodingKey, Validation, decode, decode_header,
    jwk::{AlgorithmParameters, EllipticCurve, JwkSet, KeyAlgorithm, PublicKeyUse},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::Path, sync::Arc, time::Duration};
use tokio::sync::Semaphore;
use ureq::{
    Agent,
    tls::{PemItem, RootCerts, TlsConfig, parse_pem},
};

/// What Supabase writes into the passes of people who are signed in.
const AUDIENCE: &str = "authenticated";
/// Every other key of a project is a secret or an old one.
const PUBLIC_KEY: &str = "sb_publishable_";
const SLOWEST: Duration = Duration::from_secs(8);
const LARGEST: u64 = 64 * 1024;
const CALLS_AT_ONCE: usize = 8;
const SIGN_OUT_TRIES: u32 = 3;

#[derive(Debug, PartialEq)]
pub enum Fault {
    /// Nobody did anything there.
    Away,
    /// It did not answer in time, so it may have done what we asked.
    Silent,
}

#[derive(Debug, PartialEq)]
pub enum Proof {
    /// The project knows the person by this name.
    Person(Name),
    WrongCode,
    /// A pass that does not hold.
    BadPass,
    Away,
}

/// A pass of the project. Whoever has one must end it.
pub struct Pass(String);

pub struct Project {
    issuer: String,
    key: String,
    agent: Agent,
    places: Arc<Semaphore>,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
}

/// The number of the person in a pass, when the pass is one of this issuer and holds now.
fn person(pass: &str, keys: &JwkSet, issuer: &str) -> Option<String> {
    let header = decode_header(pass).ok()?;
    let name = header.kid?;
    let mut named = keys
        .keys
        .iter()
        .filter(|key| key.common.key_id.as_ref() == Some(&name));
    let key = named.next().filter(|_| named.next().is_none())?;
    let common = &key.common;
    let fits = matches!(&key.algorithm, AlgorithmParameters::EllipticCurve(p) if p.curve == EllipticCurve::P256)
        && common
            .key_algorithm
            .is_none_or(|a| a == KeyAlgorithm::ES256)
        && common
            .public_key_use
            .as_ref()
            .is_none_or(|u| *u == PublicKeyUse::Signature);
    if !fits {
        return None;
    }
    let mut rules = Validation::new(Algorithm::ES256);
    rules.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    rules.set_issuer(&[issuer]);
    rules.set_audience(&[AUDIENCE]);
    // The pass was made for this very call, so it gets no minute more.
    rules.leeway = 0;
    rules.validate_nbf = true;
    let key = DecodingKey::from_jwk(key).ok()?;
    let sub = decode::<Claims>(pass, &key, &rules).ok()?.claims.sub;
    (!sub.is_empty()).then_some(sub)
}

impl Project {
    pub fn new(origin: &str, key: &str, ca: Option<&Path>) -> Result<Self> {
        let rest = key.strip_prefix(PUBLIC_KEY).unwrap_or_default();
        let sign = |c: char| c.is_ascii_alphanumeric() || "_-".contains(c);
        if rest.is_empty() || !rest.chars().all(sign) {
            // Never the key itself. It can be a secret that was put here by mistake.
            return Err(format!(
                "the key of the project must be its public one, which starts with {PUBLIC_KEY}"
            )
            .into());
        }
        let mut tls = TlsConfig::builder();
        if let Some(path) = ca {
            let pem = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let certs: Vec<_> = parse_pem(&pem)
                .filter_map(|item| match item {
                    Ok(PemItem::Certificate(cert)) => Some(cert),
                    _ => None,
                })
                .collect();
            if certs.is_empty() {
                return Err(format!("{} holds no certificate", path.display()).into());
            }
            tls = tls.root_certs(RootCerts::new_with_certs(&certs));
        }
        let agent = Agent::config_builder()
            .https_only(true)
            .proxy(None)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .max_idle_connections(0)
            .timeout_global(Some(SLOWEST))
            .tls_config(tls.build())
            .build()
            .into();
        Ok(Self {
            issuer: format!("{origin}/auth/v1"),
            key: key.into(),
            agent,
            places: Arc::new(Semaphore::new(CALLS_AT_ONCE)),
        })
    }

    /// One call on this thread. Gives the status and the body.
    fn call(
        &self,
        path: &str,
        pass: Option<&str>,
        ask: Option<&Value>,
    ) -> std::result::Result<(u16, String), Fault> {
        let url = format!("{}{path}", self.issuer);
        let fault = |error: ureq::Error| {
            println!(
                "project did not answer: {}",
                error.to_string().escape_debug()
            );
            match error {
                ureq::Error::Timeout(_) => Fault::Silent,
                _ => Fault::Away,
            }
        };
        let answer = match ask {
            None => self.agent.get(&url).header("apikey", &self.key).call(),
            Some(ask) => {
                let mut call = self.agent.post(&url).header("apikey", &self.key);
                if let Some(pass) = pass {
                    call = call.header("authorization", format!("Bearer {pass}"));
                }
                call.header("content-type", "application/json")
                    .send(ask.to_string())
            }
        };
        let mut answer = answer.map_err(fault)?;
        let status = answer.status().as_u16();
        let body = answer.body_mut().with_config().limit(LARGEST);
        Ok((status, body.read_to_string().map_err(fault)?))
    }

    /// Runs calls on a thread that may wait. Nobody queues, because the page has few places.
    async fn aside<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Self) -> T + Send + 'static,
    ) -> Option<T> {
        let place = self.places.clone().try_acquire_owned().ok()?;
        let project = self.clone();
        tokio::task::spawn_blocking(move || {
            let done = work(&project);
            drop(place);
            done
        })
        .await
        .ok()
    }

    /// Asks for a mail with a code. It is not told whether the project knows the address.
    pub async fn send_code(self: &Arc<Self>, mail: String) -> std::result::Result<(), Fault> {
        let sent = self.aside(move |project| {
            // Supabase makes a new person when this word is missing.
            let ask = json!({ "email": mail, "create_user": false });
            match project.call("/otp", None, Some(&ask))?.0 {
                200..=299 | 400 | 422 => Ok(()),
                429 => {
                    println!("project sends no mail now: 429");
                    Ok(())
                }
                status => {
                    println!("project gave no code: {status}");
                    Err(Fault::Away)
                }
            }
        });
        sent.await.unwrap_or(Err(Fault::Away))
    }

    /// Turns the code of a mail into a person. A pass that came along must be ended by the caller.
    pub async fn prove(self: &Arc<Self>, mail: String, code: String) -> (Proof, Option<Pass>) {
        let done = self.aside(move |project| {
            let ask = json!({ "type": "email", "email": mail, "token": code });
            let (status, body) = match project.call("/verify", None, Some(&ask)) {
                Ok(answer) => answer,
                Err(_) => return (Proof::Away, None),
            };
            match status {
                200 => (),
                400 | 403 | 422 => return (Proof::WrongCode, None),
                _ => {
                    println!("project looked at no code: {status}");
                    return (Proof::Away, None);
                }
            }
            let answer = serde_json::from_str::<Value>(&body).unwrap_or_default();
            let Some(pass) = answer["access_token"].as_str() else {
                return (Proof::BadPass, None);
            };
            // Fetched each time, so a key that was taken back is gone at once.
            let keys = match project.call("/.well-known/jwks.json", None, None) {
                Ok((200, keys)) => serde_json::from_str::<JwkSet>(&keys).ok(),
                _ => None,
            };
            let proof = match keys {
                None => Proof::Away,
                Some(keys) => match person(pass, &keys, &project.issuer) {
                    Some(number) => Proof::Person(Name::signin(&project.issuer, &number)),
                    None => Proof::BadPass,
                },
            };
            (proof, Some(Pass(pass.into())))
        });
        done.await.unwrap_or((Proof::Away, None))
    }

    /// Ends every sign-in of the person there, also one that an earlier sign-out left.
    pub async fn sign_out(self: Arc<Self>, pass: Pass) {
        // It waits for its place, because nobody else would do it.
        let Ok(_place) = self.places.clone().acquire_owned().await else {
            return;
        };
        for round in 1..=SIGN_OUT_TRIES {
            let (project, pass) = (self.clone(), pass.0.clone());
            let call = move || project.call("/logout?scope=global", Some(&pass), Some(&json!({})));
            match tokio::task::spawn_blocking(call).await {
                // The last three say that there is no such sign-in any more.
                Ok(Ok((200..=299 | 401 | 403 | 404, _))) => return,
                _ if round < SIGN_OUT_TRIES => {
                    tokio::time::sleep(Duration::from_secs(round.into())).await;
                }
                _ => (),
            }
        }
        println!("sign-out at the project failed");
    }
}
