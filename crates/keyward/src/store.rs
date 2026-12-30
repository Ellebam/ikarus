//! One encrypted file for everything the keeper knows. The key lies somewhere else.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use aws_lc_rs::aead::{AES_256_GCM, Aad, Nonce, RandomizedNonceKey};
use zeroize::Zeroizing;

use crate::rules::State;

const FORMAT: &[u8] = b"keyward1";
const NONCE: usize = 12;
const KEY: usize = 32;

/// Where the key lies. Nothing else in the program knows the place.
#[derive(Clone)]
pub struct KeyPlace(pub PathBuf);

impl KeyPlace {
    /// Only the installer calls this. It never replaces a key.
    pub fn create(&self) -> io::Result<()> {
        let mut key = Zeroizing::new([0; KEY]);
        aws_lc_rs::rand::fill(&mut *key).map_err(|_| io::Error::other("no random numbers"))?;
        write_new(&self.0, &*key)
    }

    fn read(&self) -> io::Result<RandomizedNonceKey> {
        let mut key = Zeroizing::new(Vec::with_capacity(KEY + 1));
        File::open(&self.0)?
            .take(KEY as u64 + 1)
            .read_to_end(&mut key)?;
        RandomizedNonceKey::new(&AES_256_GCM, &key)
            .map_err(|_| io::Error::other("the key has a wrong length"))
    }
}

pub struct Store {
    path: PathBuf,
    key: RandomizedNonceKey,
}

impl Store {
    /// Only the installer calls this. It never replaces a file.
    pub fn create(path: &Path, place: &KeyPlace) -> io::Result<()> {
        let store = Self {
            path: path.into(),
            key: place.read()?,
        };
        write_new(path, &store.seal(&State::default())?)
    }

    /// Open the file. A missing key is an error with a plain text and never leads to a new key.
    pub fn open(path: &Path, place: &KeyPlace) -> Result<(Self, State), String> {
        let key = place.read().map_err(|e| {
            format!(
                "The key of the keeper cannot be read at {} ({e}). A macOS update can remove it. \
                 The passwords are still there but stay closed. Nothing was deleted and no new key was made.",
                place.0.display()
            )
        })?;
        let mut bytes = Zeroizing::new(fs::read(path).map_err(|e| {
            format!(
                "The passwords cannot be read at {} ({e}). Nothing was changed.",
                path.display()
            )
        })?);
        let store = Self {
            path: path.into(),
            key,
        };
        let state = store.unseal(&mut bytes).ok_or_else(|| {
            format!(
                "The key does not fit the passwords at {}, or the file is damaged. Nothing was changed.",
                path.display()
            )
        })?;
        Ok((store, state))
    }

    pub fn save(&self, state: &State) -> io::Result<()> {
        let bytes = self.seal(state)?;
        let new = self.path.with_extension("new");
        // A file from a stopped write. When it stays, the next line fails.
        let _ = fs::remove_file(&new);
        write_new(&new, &bytes)?;
        fs::rename(&new, &self.path)?;
        self.path
            .parent()
            .map_or(Ok(()), |folder| File::open(folder)?.sync_all())
    }

    fn seal(&self, state: &State) -> io::Result<Vec<u8>> {
        // Room for the whole text at once, so that a growing buffer leaves no copy behind.
        let mut length = Length(0);
        serde_json::to_writer(&mut length, state)?;
        let mut text = Zeroizing::new(Vec::with_capacity(length.0 + AES_256_GCM.tag_len()));
        serde_json::to_writer(&mut *text, state)?;
        let nonce = self
            .key
            .seal_in_place_append_tag(Aad::from(FORMAT), &mut *text)
            .map_err(|_| io::Error::other("cannot encrypt"))?;
        Ok([FORMAT, nonce.as_ref(), &text].concat())
    }

    fn unseal(&self, bytes: &mut [u8]) -> Option<State> {
        let rest = bytes.strip_prefix(FORMAT)?.len();
        let start = bytes.len() - rest;
        let (nonce, text) = bytes[start..].split_at_mut_checked(NONCE)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let text = self
            .key
            .open_in_place(nonce, Aad::from(FORMAT), text)
            .ok()?;
        serde_json::from_slice(text).ok()
    }
}

/// Counts what comes and keeps nothing.
struct Length(usize);

impl Write for Length {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_or_another_key_opens_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let (path, key) = (
            folder.path().join("store"),
            KeyPlace(folder.path().join("key")),
        );
        let other = KeyPlace(folder.path().join("other"));
        key.create().unwrap();
        other.create().unwrap();
        assert!(key.create().is_err(), "a key is never replaced");
        let long = KeyPlace(folder.path().join("long"));
        fs::write(&long.0, [7; KEY + 1]).unwrap();
        assert!(long.read().is_err(), "a longer key is not cut");
        Store::create(&path, &key).unwrap();
        assert!(
            Store::create(&path, &key).is_err(),
            "passwords are never replaced"
        );
        assert!(Store::open(&path, &key).is_ok());
        assert!(Store::open(&path, &other).is_err());
        let good = fs::read(&path).unwrap();
        for place in [0, FORMAT.len(), FORMAT.len() + NONCE, good.len() - 1] {
            let mut bytes = good.clone();
            bytes[place] ^= 1;
            fs::write(&path, bytes).unwrap();
            assert!(Store::open(&path, &key).is_err(), "byte {place}");
        }
        fs::write(&path, &good[..good.len() - 1]).unwrap();
        assert!(Store::open(&path, &key).is_err());
    }

    #[test]
    fn large_values_come_back_whole() {
        let folder = tempfile::tempdir().unwrap();
        let (path, key) = (
            folder.path().join("store"),
            KeyPlace(folder.path().join("key")),
        );
        key.create().unwrap();
        Store::create(&path, &key).unwrap();
        let (store, mut state) = Store::open(&path, &key).unwrap();
        for number in 0..20 {
            let value = crate::api::Value::new(vec![b'x'; 65_536]);
            state
                .add(
                    crate::rules::Caller::Root,
                    &format!("n{number}"),
                    None,
                    value,
                )
                .unwrap();
        }
        let mut length = Length(0);
        serde_json::to_writer(&mut length, &state).unwrap();
        length.flush().unwrap();
        assert_eq!(length.0, serde_json::to_vec(&state).unwrap().len());
        store.save(&state).unwrap();
        let (_, state) = Store::open(&path, &key).unwrap();
        assert_eq!(state.value("n19").unwrap().bytes().len(), 65_536);
    }
}
