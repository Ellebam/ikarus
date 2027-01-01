//! The key that signs relay passes. The service makes it on its first start.

use crate::{Result, private_file};
use aws_lc_rs::signature as sign;
use base64::prelude::*;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode, jwk};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

/// The relay takes no pass for anybody else.
const AUDIENCE: &str = "orca-relay";
const PURPOSE: &str = "host-control";

pub struct Signer {
    key: EncodingKey,
    header: Header,
    issuer: String,
    /// The public half, as the relay fetches it.
    pub public: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Claims<'a> {
    iss: &'a str,
    aud: &'a str,
    sub: &'a str,
    prof: &'a str,
    relay_host_id: &'a str,
    purpose: &'a str,
    exp: i64,
}

fn read_or_make(path: &Path) -> Result<Vec<u8>> {
    match fs::read(path) {
        Ok(der) => {
            private_file(path)?;
            return Ok(der);
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(format!("{}: {e}", path.display()).into()),
    }
    let pair = sign::EcdsaKeyPair::generate(&sign::ECDSA_P256_SHA256_FIXED_SIGNING)
        .map_err(|_| "the signing key could not be made")?;
    let der = pair
        .to_pkcs8v1()
        .map_err(|_| "the signing key could not be written")?;
    let der: &[u8] = der.as_ref();
    // Written beside its place first, so a stop leaves no half key.
    let fresh = path.with_extension("new");
    let _ = fs::remove_file(&fresh);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&fresh)?;
    file.write_all(der)?;
    file.sync_all()?;
    fs::rename(&fresh, path)?;
    File::open(path.parent().ok_or("the key has no folder")?)?.sync_all()?;
    Ok(der.into())
}

impl Signer {
    pub fn open(path: &Path, issuer: &str) -> Result<Self> {
        let key = EncodingKey::from_ec_der(&read_or_make(path)?);
        let public = jwk::Jwk::from_encoding_key(&key, Algorithm::ES256)
            .map_err(|_| format!("{} holds no signing key", path.display()))?;
        let mut public = serde_json::to_value(public)?;
        let name = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(public.to_string()));
        let name = &name[..16];
        public["kid"] = name.into();
        public["use"] = "sig".into();
        let mut header = Header::new(Algorithm::ES256);
        header.kid = Some(name.into());
        Ok(Self {
            key,
            header,
            issuer: issuer.into(),
            public: json!({ "keys": [public] }),
        })
    }

    /// A relay pass for one computer of one account, good until `exp` in seconds.
    pub fn relay_pass(
        &self,
        user: &str,
        profile: &str,
        computer: &str,
        exp: i64,
    ) -> Result<String> {
        let claims = Claims {
            iss: &self.issuer,
            aud: AUDIENCE,
            sub: user,
            prof: profile,
            relay_host_id: computer,
            purpose: PURPOSE,
            exp,
        };
        Ok(encode(&self.header, &claims, &self.key)?)
    }
}
