//! Keys and signatures of SSH. The calculations are all in aws-lc-rs.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED, ED25519, Ed25519KeyPair, RSA_PKCS1_2048_8192_SHA256,
    RSA_PKCS1_2048_8192_SHA512, RsaPublicKeyComponents, UnparsedPublicKey,
};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use keyward_plugin::Value;
use zeroize::Zeroizing;

use crate::wire::{Reader, put};

pub const KIND: &[u8] = b"ssh-ed25519";
const MAGIC: &[u8] = b"openssh-key-v1\0";
const SEED: usize = 32;
const P256_NUMBER: usize = 32;

/// A login key from the file format of OpenSSH.
pub struct LoginKey {
    pair: Ed25519KeyPair,
    /// The public half as SSH sends it.
    pub public: Vec<u8>,
}

impl LoginKey {
    pub fn read(value: &Value) -> Result<Self, String> {
        let text = std::str::from_utf8(value.bytes()).map_err(|_| "The key is no text.")?;
        let mut inner = Zeroizing::new(String::with_capacity(text.len()));
        let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        inner.extend(lines.filter(|line| !line.starts_with("-----")));
        let bytes = Zeroizing::new(
            STANDARD
                .decode(inner.as_bytes())
                .map_err(|_| "This is no private key of OpenSSH.")?,
        );
        Self::parse(&bytes).ok_or_else(|| {
            "The keeper needs an Ed25519 key in the format of OpenSSH, without a passphrase.".into()
        })
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut file = Reader(bytes.strip_prefix(MAGIC)?);
        let plain = file.string()? == b"none" && file.string()? == b"none";
        file.string()?;
        if !plain || file.number()? != 1 {
            return None;
        }
        let public = file.string()?.to_vec();
        let mut secret = Reader(file.string()?);
        if secret.number()? != secret.number()? || secret.string()? != KIND {
            return None;
        }
        let point = secret.string()?;
        let seed = secret.string()?.get(..SEED)?;
        let pair = Ed25519KeyPair::from_seed_and_public_key(seed, point).ok()?;
        let mut expected = Vec::new();
        put(&mut expected, KIND);
        put(&mut expected, point);
        (public == expected).then_some(Self { pair, public })
    }

    pub fn sign(&self, data: &[u8]) -> Vec<u8> {
        let mut signature = Vec::new();
        put(&mut signature, KIND);
        put(&mut signature, self.pair.sign(data).as_ref());
        signature
    }
}

/// The name of a host key as `ssh-keygen -l` and most providers print it.
pub fn fingerprint(key: &[u8]) -> String {
    format!("SHA256:{}", STANDARD_NO_PAD.encode(digest(&SHA256, key)))
}

/// Check that the owner of this host key signed the data.
pub fn verify(key: &[u8], data: &[u8], signature: &[u8]) -> Option<()> {
    let (mut key, mut signature) = (Reader(key), Reader(signature));
    let (kind, method) = (key.string()?, signature.string()?);
    let raw = signature.string()?;
    signature.end()?;
    match (kind, method) {
        (b"ssh-ed25519", b"ssh-ed25519") => {
            let point = key.string()?;
            UnparsedPublicKey::new(&ED25519, point)
                .verify(data, raw)
                .ok()?;
        }
        (b"ecdsa-sha2-nistp256", b"ecdsa-sha2-nistp256") => {
            if key.string()? != b"nistp256" {
                return None;
            }
            let point = key.string()?;
            let mut pair = Reader(raw);
            let mut fixed = Vec::with_capacity(2 * P256_NUMBER);
            for _ in 0..2 {
                fixed.extend(padded(pair.string()?)?);
            }
            pair.end()?;
            UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
                .verify(data, &fixed)
                .ok()?;
        }
        (b"ssh-rsa", b"rsa-sha2-256" | b"rsa-sha2-512") => {
            let (e, n) = (positive(key.string()?), positive(key.string()?));
            let rules = if method == b"rsa-sha2-256" {
                &RSA_PKCS1_2048_8192_SHA256
            } else {
                &RSA_PKCS1_2048_8192_SHA512
            };
            RsaPublicKeyComponents { n, e }
                .verify(rules, data, raw)
                .ok()?;
        }
        _ => return None,
    }
    key.end()
}

/// SSH puts a zero byte in front of some numbers.
fn positive(number: &[u8]) -> &[u8] {
    let zeros = number.iter().take_while(|byte| **byte == 0).count();
    &number[zeros..]
}

fn padded(number: &[u8]) -> Option<[u8; P256_NUMBER]> {
    let number = positive(number);
    let mut out = [0; P256_NUMBER];
    out.get_mut(P256_NUMBER.checked_sub(number.len())?..)?
        .copy_from_slice(number);
    Some(out)
}
