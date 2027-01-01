//! The side that faces the open internet. It speaks the calls that Orca 1.4.329 makes.

use crate::{
    Result,
    key::Signer,
    limits::{Budget, network},
    now,
    server::{Desk, Reply, body, json, refuse, single},
    store::{self, Account, Exchange, Member, NewRequest, Poll, Refusal, Session, Start},
};
use base64::prelude::*;
use hyper::{Method, Request, StatusCode, body::Incoming};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const CLIENT: &str = "orca-server";
const INTERVAL_SECONDS: u32 = 3;
const RELAY_PASS_SECONDS: i64 = 300;
const MINUTE: Duration = Duration::from_secs(60);
/// The front overwrites it with the address that it sees itself.
const ADDRESS: &str = "x-client-address";

pub struct Open {
    pub desk: Desk,
    pub signer: Signer,
    pub page: String,
    host: String,
    /// Every call takes one of its address before anything else. A good pass gives it back.
    strangers: Budget,
    /// Polls of one request.
    polls: Budget,
    /// Calls of one sign-in with a good access pass.
    signins: Budget,
    /// Renewals of one sign-in. They count apart, because a renewal ends a stolen access pass.
    renewals: Arc<Budget>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartBody {
    client_id: String,
    code_challenge: String,
    code_challenge_method: String,
    state: String,
    nonce: String,
    local_profile_id: String,
    machine_label: String,
    machine_platform: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClaimBody {
    request_id: String,
    claim_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionBody {
    code: String,
    code_verifier: String,
    nonce: String,
    redirect_uri: String,
    state: String,
    local_profile_id: String,
    machine_id: Option<String>,
    computer_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefreshBody {
    refresh_token: String,
    computer_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RelayBody {
    relay_host_id: String,
    host_public_key_b64: String,
}

fn user(account: &Account) -> String {
    format!("user-{}", account.id)
}

fn profile(account: &Account) -> String {
    format!("profile-{}", account.id)
}

/// Who it is and what the account can do. Phones that open every computer without a scan need
/// another flag, and it is left out on purpose.
fn about(account: &Account) -> Value {
    json!({
        "cloud": {
            "cloudProfileId": profile(account),
            "userId": user(account),
            "email": account.shown_as,
            "linkedAt": account.since,
        },
        "organizations": [],
        "capabilities": { "flags": { "relay.use": true }, "refreshedAt": now() },
    })
}

fn session(session: &Session) -> Reply {
    let mut answer = about(&session.account);
    answer["accessToken"] = session.access.as_str().into();
    answer["refreshToken"] = session.refresh.as_str().into();
    answer["expiresAt"] = session.expires.into();
    json(StatusCode::OK, &answer)
}

/// A public key of a computer. It has one spelling only, as the relay wants it.
fn public_key(text: &str) -> Option<Vec<u8>> {
    BASE64_STANDARD
        .decode(text)
        .ok()
        .filter(|key| key.len() == 32)
}

/// The number that Orca makes from the public key of a computer.
fn computer(key: &[u8]) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(key))[..16].into()
}

fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

fn unavailable(step: &str) -> Reply {
    println!("{step} failed: the store did not answer");
    refuse(StatusCode::SERVICE_UNAVAILABLE, "unavailable")
}

fn wrong_body() -> Reply {
    refuse(StatusCode::BAD_REQUEST, "invalid_request")
}

impl Open {
    pub fn new(desk: Desk, signer: Signer, issuer: &str, page: String) -> Self {
        Self {
            desk,
            host: issuer.trim_start_matches("https://").into(),
            signer,
            page,
            strangers: Budget::new(300, MINUTE),
            polls: Budget::new(40, MINUTE),
            signins: Budget::new(40, MINUTE),
            renewals: Arc::new(Budget::new(20, MINUTE)),
        }
    }

    pub async fn handle(&self, request: Request<Incoming>) -> Reply {
        let Some(address) = single(request.headers(), ADDRESS).and_then(network) else {
            return refuse(StatusCode::BAD_REQUEST, "no_address");
        };
        let path = request.uri().path().to_owned();
        if !self.strangers.take(&address, Instant::now()) {
            // Orca gives a sign-in up at every other answer to a poll.
            return if path == "/v1/server-sign-in/requests/poll" {
                slow_down()
            } else {
                refuse(StatusCode::TOO_MANY_REQUESTS, "slow_down")
            };
        }
        if single(request.headers(), "host") != Some(&self.host) {
            return refuse(StatusCode::MISDIRECTED_REQUEST, "wrong_host");
        }
        if request.method() == Method::GET {
            return if path.strip_prefix("/v1/desktop/auth/clients/") == Some(CLIENT) {
                json(StatusCode::OK, &json!({}))
            } else {
                refuse(StatusCode::NOT_FOUND, "not_found")
            };
        }
        if request.method() != Method::POST {
            return refuse(StatusCode::NOT_FOUND, "not_found");
        }
        let pass = single(request.headers(), "authorization")
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(ToOwned::to_owned);
        let call: fn(&str) -> Option<Call> = |path| {
            Some(match path {
                "/v1/server-sign-in/requests" => Call::Start,
                "/v1/server-sign-in/requests/poll" => Call::Poll,
                "/v1/server-sign-in/requests/close" => Call::Close,
                "/v1/desktop/auth/session" => Call::Session,
                "/v1/desktop/auth/refresh" => Call::Refresh,
                "/v1/desktop/auth/logout" => Call::Logout,
                "/v1/desktop/auth/capabilities" => Call::Capabilities,
                "/v1/desktop/auth/relay-token" => Call::RelayToken,
                _ => return None,
            })
        };
        let Some(call) = call(&path) else {
            return refuse(StatusCode::NOT_FOUND, "not_found");
        };
        let Some(body) = body(request).await else {
            return refuse(StatusCode::PAYLOAD_TOO_LARGE, "too_large_or_slow");
        };
        match call {
            Call::Start => self.start(&body, &address).await,
            Call::Poll => self.poll(&body).await,
            Call::Close => self.close(&body).await,
            Call::Session => self.session(&body).await,
            Call::Refresh => self.refresh(&body, &address).await,
            Call::Logout => self.logout(&body, pass).await,
            Call::Capabilities => self.capabilities(pass, &address).await,
            Call::RelayToken => self.relay_token(&body, pass, &address).await,
        }
    }

    async fn start(&self, body: &[u8], address: &str) -> Reply {
        let Some(ask) = parse::<StartBody>(body) else {
            return wrong_body();
        };
        if ask.client_id != CLIENT || ask.code_challenge_method != "S256" {
            return wrong_body();
        }
        let new = NewRequest {
            challenge: ask.code_challenge,
            state: ask.state,
            nonce: ask.nonce,
            profile: ask.local_profile_id,
            label: ask.machine_label.chars().take(256).collect(),
            platform: ask.machine_platform.chars().take(32).collect(),
            address: address.into(),
        };
        match self.desk.ask(move |store| store.start(now(), &new)).await {
            Ok(Start::New(new)) => {
                println!("request {} started", short(&new.id));
                let answer = json!({
                    "requestId": new.id,
                    "claimToken": new.claim,
                    "userCode": new.user_code,
                    "verificationUrl": self.page,
                    "intervalSeconds": INTERVAL_SECONDS,
                    "expiresInSeconds": store::REQUEST_LIFE / 1000,
                });
                json(StatusCode::OK, &answer)
            }
            Ok(Start::Limited) => refuse(StatusCode::TOO_MANY_REQUESTS, "too_many_requests"),
            Ok(Start::Full) => {
                println!("request refused: all places are taken");
                refuse(StatusCode::SERVICE_UNAVAILABLE, "too_many_requests")
            }
            Err(_) => unavailable("request"),
        }
    }

    async fn poll(&self, body: &[u8]) -> Reply {
        let Some(ask) = parse::<ClaimBody>(body) else {
            return wrong_body();
        };
        // The table of the limit must not keep long texts of strangers.
        if ask.request_id.len() > store::NUMBER {
            return refuse(StatusCode::NOT_FOUND, "not_found");
        }
        if !self.polls.take(&ask.request_id, Instant::now()) {
            return slow_down();
        }
        let found = self
            .desk
            .ask(move |store| store.poll(now(), &ask.request_id, &ask.claim_token))
            .await;
        let status = match found {
            Err(_) => return unavailable("poll"),
            Ok(Poll::Unknown) => return refuse(StatusCode::NOT_FOUND, "not_found"),
            Ok(Poll::Approved(code)) => {
                let answer =
                    json!({ "status": "approved", "code": code, "redirectUri": self.page });
                return json(StatusCode::OK, &answer);
            }
            Ok(Poll::Pending) => "pending",
            Ok(Poll::Denied) => "denied",
            Ok(Poll::Expired) => "expired",
        };
        json(StatusCode::OK, &json!({ "status": status }))
    }

    async fn close(&self, body: &[u8]) -> Reply {
        let Some(ask) = parse::<ClaimBody>(body) else {
            return wrong_body();
        };
        let id = ask.request_id.clone();
        match self
            .desk
            .ask(move |store| store.close(&ask.request_id, &ask.claim_token))
            .await
        {
            Ok(true) => {
                println!("request {} stopped", short(&id));
                json(StatusCode::OK, &json!({}))
            }
            Ok(false) => refuse(StatusCode::NOT_FOUND, "not_found"),
            Err(_) => unavailable("stop"),
        }
    }

    async fn session(&self, body: &[u8]) -> Reply {
        let Some(ask) = parse::<SessionBody>(body) else {
            return wrong_body();
        };
        let key_is_fine = ask
            .computer_key
            .as_deref()
            .is_none_or(|k| public_key(k).is_some());
        if !key_is_fine || ask.redirect_uri != self.page {
            return wrong_body();
        }
        let exchange = Exchange {
            code: ask.code,
            verifier: ask.code_verifier,
            state: ask.state,
            nonce: ask.nonce,
            profile: ask.local_profile_id,
            machine: ask.machine_id.filter(|m| !m.is_empty()),
            computer_key: ask.computer_key,
        };
        match self
            .desk
            .ask(move |store| store.exchange(now(), &exchange))
            .await
        {
            Ok(Some(new)) => {
                println!(
                    "sign-in {} made for account {}",
                    short(&new.signin),
                    short(&new.account.id)
                );
                session(&new)
            }
            Ok(None) => refuse(StatusCode::BAD_REQUEST, "invalid_grant"),
            Err(_) => unavailable("sign-in"),
        }
    }

    async fn refresh(&self, body: &[u8], address: &str) -> Reply {
        let Some(ask) = parse::<RefreshBody>(body) else {
            return wrong_body();
        };
        if ask
            .computer_key
            .as_deref()
            .is_some_and(|k| public_key(k).is_none())
        {
            return wrong_body();
        }
        let renewals = self.renewals.clone();
        let renewed = self
            .desk
            .ask(move |store| {
                let (pass, key) = (&ask.refresh_token, ask.computer_key.as_deref());
                store.renew(now(), pass, key, |signin| {
                    renewals.take(signin, Instant::now())
                })
            })
            .await;
        match renewed {
            Ok(Ok(new)) => {
                self.strangers.give_back(address);
                println!("sign-in {} renewed", short(&new.signin));
                session(&new)
            }
            // The only answer at which Orca forgets its sign-in.
            Ok(Err(refusal)) => refused(&refusal, "invalid_refresh_token"),
            Err(_) => unavailable("renewal"),
        }
    }

    async fn logout(&self, body: &[u8], access: Option<String>) -> Reply {
        let Some(ask) = parse::<RefreshBody>(body) else {
            return wrong_body();
        };
        let done = self
            .desk
            .ask(move |store| store.sign_out(now(), &ask.refresh_token, access.as_deref()))
            .await;
        match done {
            Ok(Ok(ended)) => {
                if let Some(signin) = ended {
                    println!("sign-in {} signed out", short(&signin));
                }
                json(StatusCode::OK, &json!({}))
            }
            Ok(Err(refusal)) => refused(&refusal, "invalid_token"),
            Err(_) => unavailable("sign-out"),
        }
    }

    /// The account behind an access pass, or the answer that refuses.
    async fn member(
        &self,
        pass: Option<String>,
        address: &str,
    ) -> std::result::Result<Member, Reply> {
        let Some(pass) = pass else {
            return Err(refuse(StatusCode::UNAUTHORIZED, "invalid_token"));
        };
        let member = match self.desk.ask(move |store| store.enter(now(), &pass)).await {
            Ok(Ok(member)) => member,
            Ok(Err(refusal)) => return Err(refused(&refusal, "invalid_token")),
            Err(_) => return Err(unavailable("pass")),
        };
        if self.signins.take(&member.signin, Instant::now()) {
            self.strangers.give_back(address);
            Ok(member)
        } else {
            Err(refused(&Refusal::TooOften, ""))
        }
    }

    async fn capabilities(&self, pass: Option<String>, address: &str) -> Reply {
        match self.member(pass, address).await {
            Ok(member) => json(StatusCode::OK, &about(&member.account)),
            Err(reply) => reply,
        }
    }

    async fn relay_token(&self, body: &[u8], pass: Option<String>, address: &str) -> Reply {
        let Some(ask) = parse::<RelayBody>(body) else {
            return wrong_body();
        };
        let member = match self.member(pass, address).await {
            Ok(member) => member,
            Err(reply) => return reply,
        };
        let Some(key) = public_key(&ask.host_public_key_b64) else {
            return wrong_body();
        };
        if computer(&key) != ask.relay_host_id {
            return wrong_body();
        }
        // Orca renews at this answer and tells its key again.
        if member.computer_key.as_deref() != Some(&ask.host_public_key_b64) {
            println!(
                "sign-in {} asked for another computer",
                short(&member.signin)
            );
            return refuse(StatusCode::UNAUTHORIZED, "invalid_token");
        }
        let (account, exp) = (&member.account, now() / 1000 + RELAY_PASS_SECONDS);
        match self
            .signer
            .relay_pass(&user(account), &profile(account), &ask.relay_host_id, exp)
        {
            Ok(pass) => {
                println!("sign-in {} got a relay pass", short(&member.signin));
                json(
                    StatusCode::OK,
                    &json!({ "relayToken": pass, "expiresAt": exp * 1000 }),
                )
            }
            Err(_) => unavailable("relay pass"),
        }
    }
}

enum Call {
    Start,
    Poll,
    Close,
    Session,
    Refresh,
    Logout,
    Capabilities,
    RelayToken,
}

fn parse<T: DeserializeOwned>(body: &[u8]) -> Option<T> {
    serde_json::from_slice(body).ok()
}

fn slow_down() -> Reply {
    let answer = json!({ "status": "slow_down", "intervalSeconds": INTERVAL_SECONDS * 2 });
    json(StatusCode::OK, &answer)
}

fn refused(refusal: &Refusal, error: &str) -> Reply {
    match refusal {
        Refusal::Unknown => (),
        Refusal::TooOften => return refuse(StatusCode::TOO_MANY_REQUESTS, "slow_down"),
        Refusal::Ended(signin) => println!(
            "sign-in {} ended: an old pass or another computer was shown",
            short(signin)
        ),
    }
    refuse(StatusCode::UNAUTHORIZED, error)
}

/// What the relay fetches, over a socket that nobody outside can fill.
pub fn relay(request: &Request<Incoming>, signer: &Signer) -> Reply {
    if request.method() == Method::GET && request.uri().path() == "/jwks" {
        json(StatusCode::OK, &signer.public)
    } else {
        refuse(StatusCode::NOT_FOUND, "not_found")
    }
}

pub fn origin(url: &str) -> Result<String> {
    let host = url
        .strip_prefix("https://")
        .ok_or("an address must start with https://")?;
    let sign = |c: char| c.is_ascii_graphic() && !"/?#@\\".contains(c);
    if host.is_empty() || !host.chars().all(sign) {
        return Err("give an address as https://name, without a path".into());
    }
    Ok(url.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_address_has_a_name_and_nothing_else() {
        assert_eq!(
            super::origin("https://Login.example.invalid").unwrap(),
            "https://login.example.invalid"
        );
        for wrong in [
            "", "/", "a/", "a/b", "a?b", "a#b", "me@a", "a b", "a\\b", "a\n",
        ] {
            assert!(
                super::origin(&format!("https://{wrong}")).is_err(),
                "{wrong}"
            );
        }
        assert!(super::origin("http://a").is_err());
    }
}
