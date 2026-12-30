//! Changes the installed program and its plugins. Everything here runs as root on files of root.

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

type Result<T = ()> = std::result::Result<T, String>;

/// A package is this line, 64 bytes of signature, a line with the version and the program.
/// The signature covers everything except itself.
const MAGIC: &[u8] = b"keyward package 1\n";
const SIGNATURE: usize = 64;
const MAX_PROGRAM: u64 = 128 * 1024 * 1024;

pub const PROGRAM: &str = "keyward";
const PREVIOUS: &str = "keyward.previous";
const NEW: &str = "keyward.new";
pub const PUBLIC_KEY: &str = "release.pub";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    pub fn read(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|part| part.parse().ok());
        let version = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(Self(version))
    }
}

/// Read a file once. What is checked afterwards is what gets installed, also when somebody changes the file.
pub fn load(path: &Path) -> Result<Vec<u8>> {
    let failed = |e: io::Error| format!("{} cannot be read: {e}", path.display());
    // Without waiting, because a planted pipe would hold the command forever.
    let flags = i32::try_from(rustix::fs::OFlags::NONBLOCK.bits()).unwrap_or(0);
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(flags)
        .open(path)
        .map_err(failed)?;
    if !file.metadata().map_err(failed)?.is_file() {
        return Err(format!("{} is no file.", path.display()));
    }
    let mut bytes = Vec::new();
    file.take(MAX_PROGRAM + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > MAX_PROGRAM {
        return Err(format!("{} is too large.", path.display()));
    }
    Ok(bytes)
}

/// Installed programs are open to read. A link to a private file of root must not become one.
pub fn check_program(bytes: &[u8]) -> Result {
    let kinds: [&[u8]; 4] = [
        b"\xcf\xfa\xed\xfe",
        b"\xca\xfe\xba\xbe",
        b"\xca\xfe\xba\xbf",
        b"\x7fELF",
    ];
    if kinds.iter().any(|kind| bytes.starts_with(kind)) {
        return Ok(());
    }
    Err("This file is no program.".into())
}

pub fn checksum(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Returns the version and the program of a package that is signed and newer.
fn unpack<'a>(package: &'a [u8], key: &[u8], current: Version) -> Result<(Version, &'a [u8])> {
    let wrong = "This is no package of the keeper.";
    let rest = package.strip_prefix(MAGIC).ok_or(wrong)?;
    let (signature, signed) = rest.split_at_checked(SIGNATURE).ok_or(wrong)?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&[MAGIC, signed].concat(), signature)
        .map_err(|_| "The signature is wrong, so nothing was changed.")?;
    let end = signed.iter().position(|byte| *byte == b'\n').ok_or(wrong)?;
    let version = std::str::from_utf8(&signed[..end])
        .ok()
        .and_then(Version::read)
        .ok_or(wrong)?;
    if version <= current {
        return Err(
            "This version is not newer than the installed one, so nothing was changed.".into(),
        );
    }
    let program = &signed[end + 1..];
    check_program(program)?;
    Ok((version, program))
}

/// Refuse a place that somebody else than root could change or redirect, up to the root folder.
pub fn check_place(path: &Path, owner: u32) -> Result {
    for part in path.ancestors() {
        let data = fs::symlink_metadata(part).map_err(|e| format!("{}: {e}", part.display()))?;
        if data.file_type().is_symlink() {
            return Err(format!("{} is a link.", part.display()));
        }
        if data.uid() != owner && data.uid() != 0 || data.mode() & 0o022 != 0 {
            return Err(format!("Others than root can change {}.", part.display()));
        }
    }
    Ok(())
}

/// Write a program next to its place and move it there in one step.
pub fn place_program(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let new = folder.join(format!("{name}.new"));
    // A file from a stopped run. When it stays, the next step fails.
    let _ = fs::remove_file(&new);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?;
    file.write_all(bytes)?;
    file.set_permissions(Permissions::from_mode(0o755))?;
    file.sync_all()?;
    fs::rename(new, folder.join(name))?;
    File::open(folder)?.sync_all()
}

/// Exchange the program with the previous one. The program is there at every moment.
fn exchange(folder: &Path) -> io::Result<()> {
    let at = |name: &str| folder.join(name);
    // A file from a stopped run. When it stays, the next step fails.
    let _ = fs::remove_file(at(NEW));
    fs::hard_link(at(PROGRAM), at(NEW))?;
    fs::rename(at(PREVIOUS), at(PROGRAM))?;
    fs::rename(at(NEW), at(PREVIOUS))?;
    File::open(folder)?.sync_all()
}

/// Install a package. `restart` starts the service again and says which version answers.
pub fn update(
    folder: &Path,
    file: &Path,
    current: &str,
    mut restart: impl FnMut() -> Result<String>,
) -> Result<String> {
    let failed = |e: io::Error| e.to_string();
    let key = fs::read_to_string(folder.join(PUBLIC_KEY))
        .ok()
        .and_then(|text| STANDARD.decode(text.trim()).ok())
        .ok_or("This keeper has no public key for updates, so it accepts none.")?;
    let package = load(file)?;
    let (version, program) = unpack(
        &package,
        &key,
        Version::read(current).ok_or("wrong version")?,
    )?;
    let previous = load(&folder.join(PROGRAM))?;
    place_program(folder, PREVIOUS, &previous).map_err(failed)?;
    place_program(folder, PROGRAM, program).map_err(failed)?;
    let answer = restart();
    let name = version.0.map(|n| n.to_string()).join(".");
    if answer.as_ref().is_ok_and(|text| *text == name) {
        return Ok(name);
    }
    exchange(folder)
        .map_err(|e| format!("The new version does not work and the old one cannot return: {e}"))?;
    let problem = answer
        .err()
        .unwrap_or_else(|| "it names another version".into());
    match restart() {
        Ok(old) => Err(format!(
            "Version {name} does not work ({problem}). Version {old} runs again."
        )),
        Err(e) => Err(format!(
            "Version {name} does not work ({problem}). The old one does not answer either: {e}"
        )),
    }
}

/// Return to the version before the last update.
pub fn back(folder: &Path, mut restart: impl FnMut() -> Result<String>) -> Result<String> {
    exchange(folder).map_err(|e| format!("There is no previous version to return to: {e}"))?;
    let answer = restart();
    if answer.is_err() {
        exchange(folder).map_err(|e| e.to_string())?;
        restart()?;
    }
    answer
        .map_err(|e| format!("The previous version does not work ({e}), so the current one stays."))
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

    use super::*;

    const OLD: &[u8] = b"\x7fELF old";
    const FRESH: &[u8] = b"\x7fELF new";

    struct Place {
        folder: tempfile::TempDir,
        pair: Ed25519KeyPair,
    }

    impl Place {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let pair = Ed25519KeyPair::generate().unwrap();
            fs::write(folder.path().join(PROGRAM), OLD).unwrap();
            fs::write(
                folder.path().join(PUBLIC_KEY),
                STANDARD.encode(pair.public_key()),
            )
            .unwrap();
            Self { folder, pair }
        }

        fn package(&self, version: &str, program: &[u8]) -> Vec<u8> {
            let signed = [version.as_bytes(), b"\n", program].concat();
            let signature = self.pair.sign(&[MAGIC, &signed].concat());
            [MAGIC, signature.as_ref(), &signed].concat()
        }

        /// The service answers with the version that belongs to the program, or not at all.
        fn update(&self, package: &[u8], works: bool) -> Result<String> {
            let file = self.folder.path().join("package");
            fs::write(&file, package).unwrap();
            update(self.folder.path(), &file, "1.2.3", || {
                match self.program() {
                    program if program == OLD => Ok("1.2.3".into()),
                    _ if works => Ok("1.3.0".into()),
                    _ => Err("no answer".into()),
                }
            })
        }

        fn program(&self) -> Vec<u8> {
            fs::read(self.folder.path().join(PROGRAM)).unwrap()
        }
    }

    #[test]
    fn a_signed_newer_version_runs_and_can_go_back() {
        let place = Place::new();
        assert_eq!(
            place.update(&place.package("1.3.0", FRESH), true).unwrap(),
            "1.3.0"
        );
        assert_eq!(place.program(), FRESH);
        assert_eq!(
            back(place.folder.path(), || Ok("1.2.3".into())).unwrap(),
            "1.2.3"
        );
        assert_eq!(place.program(), OLD);
    }

    #[test]
    fn a_wrong_package_changes_nothing() {
        let place = Place::new();
        let good = place.package("1.3.0", FRESH);
        for at in [0, MAGIC.len(), MAGIC.len() + SIGNATURE, good.len() - 1] {
            let mut package = good.clone();
            package[at] ^= 1;
            assert!(place.update(&package, true).is_err(), "byte {at}");
        }
        for version in ["1.2.3", "1.2.2", "0.9.9", "1.3", "1.3.0.1", "x"] {
            assert!(
                place.update(&place.package(version, FRESH), true).is_err(),
                "{version}"
            );
        }
        assert!(
            place
                .update(&Place::new().package("1.3.0", FRESH), true)
                .is_err()
        );
        assert!(
            place
                .update(&place.package("1.3.0", b"#!/bin/sh"), true)
                .is_err()
        );
        fs::remove_file(place.folder.path().join(PUBLIC_KEY)).unwrap();
        assert!(
            place
                .update(&good, true)
                .unwrap_err()
                .contains("no public key")
        );
        assert_eq!(place.program(), OLD);
        assert!(!place.folder.path().join(PREVIOUS).exists());
    }

    #[test]
    fn a_version_that_does_not_start_returns_by_itself() {
        let place = Place::new();
        let text = place
            .update(&place.package("1.3.0", FRESH), false)
            .unwrap_err();
        assert!(text.contains("Version 1.2.3 runs again"), "{text}");
        assert_eq!(place.program(), OLD);
    }

    #[test]
    fn links_and_open_folders_are_refused() {
        // Below the home folder, because a temporary folder lies below one that everybody can change.
        let folder = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let root = folder.path().canonicalize().unwrap();
        let owner = fs::metadata(&root).unwrap().uid();
        let inside = root.join("inside");
        fs::create_dir(&inside).unwrap();
        check_place(&inside, owner).unwrap();
        assert!(check_place(&inside, owner + 1).is_err());
        std::os::unix::fs::symlink(&inside, root.join("link")).unwrap();
        assert!(
            check_place(&root.join("link"), owner)
                .unwrap_err()
                .contains("is a link")
        );
        fs::set_permissions(&root, Permissions::from_mode(0o777)).unwrap();
        assert!(check_place(&inside, owner).is_err());
    }

    #[test]
    fn a_program_has_a_largest_size_and_a_known_checksum() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("large");
        for (length, good) in [(134_217_728, true), (134_217_729, false)] {
            File::create(&path).unwrap().set_len(length).unwrap();
            assert_eq!(load(&path).is_ok(), good, "{length}");
        }
        // The example from FIPS 180-2.
        assert_eq!(
            checksum(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
