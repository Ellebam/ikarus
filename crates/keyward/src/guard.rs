//! Looks whether the place of the key still protects it. It only warns and changes nothing.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// What everybody can see. A snapshot would show files of the hidden account to a program with Full Disk Access.
pub fn snapshots(key: &Path) -> Option<String> {
    if cfg!(not(target_os = "macos")) {
        return None;
    }
    let output = volume(key).and_then(|volume| {
        Command::new("/usr/sbin/diskutil")
            .args(["apfs", "listSnapshots"])
            .arg(volume)
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::null())
            .output()
    });
    judge_snapshots(output)
}

fn judge_snapshots(output: io::Result<Output>) -> Option<String> {
    match output {
        Ok(output) if output.status.success() => {
            let none = String::from_utf8_lossy(&output.stdout).starts_with("No snapshots");
            (!none).then(|| {
                "WARNING: the volume with the key has snapshots, so a program may be able to read the key.".into()
            })
        }
        _ => Some(
            "WARNING: the keeper cannot see whether the volume with the key has snapshots.".into(),
        ),
    }
}

/// Try to read the key as the login. `user` is needed when root asks.
pub fn readable(key: &Path, user: Option<u32>) -> Option<String> {
    // sudo gives the login all its own groups and none of root's.
    let user = user.map(|user| format!("#{user}"));
    let mut command = Command::new(user.as_ref().map_or("/bin/sh", |_| "/usr/bin/sudo"));
    if let Some(user) = &user {
        command.args(["-n", "-u", user, "--", "/bin/sh"]);
    }
    // The last word shows that the attempt really ran.
    let script = "/usr/bin/head -c 1 \"$1\" 2>/dev/null; echo tried";
    let output = command
        .args(["-c", script, "sh"])
        .arg(key)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    judge_attempt(output)
}

fn judge_attempt(output: io::Result<Output>) -> Option<String> {
    match output {
        Ok(output) if output.stdout == b"tried\n" => None,
        Ok(output) if output.stdout.ends_with(b"tried\n") => Some("WARNING: the normal login can read the key. Renew all passwords and install the keeper again.".into()),
        _ => Some("WARNING: the keeper cannot see whether the normal login can read the key.".into()),
    }
}

/// What the service can see about its own files.
pub fn open_to_others(key: &Path) -> Option<String> {
    let own = rustix::process::geteuid().as_raw();
    let closed = |path: &Path| {
        fs::symlink_metadata(path).is_ok_and(|data| data.uid() == own && data.mode() & 0o077 == 0)
    };
    let good = closed(key) && key.parent().is_some_and(closed);
    (!good).then(|| "WARNING: others than the keeper have rights to the key or its folder.".into())
}

#[cfg(target_os = "macos")]
fn volume(key: &Path) -> io::Result<PathBuf> {
    use std::ffi::CStr;
    use std::os::unix::ffi::OsStrExt;
    // The login cannot look into the folder of the key, but the folder is on the same volume.
    let seen = key
        .ancestors()
        .find(|path| fs::symlink_metadata(path).is_ok())
        .ok_or(io::ErrorKind::NotFound)?;
    let name = rustix::fs::statfs(seen)?.f_mntonname.map(i8::cast_unsigned);
    let name = CStr::from_bytes_until_nul(&name).map_err(io::Error::other)?;
    Ok(Path::new(std::ffi::OsStr::from_bytes(name.to_bytes())).into())
}

#[cfg(not(target_os = "macos"))]
fn volume(_key: &Path) -> io::Result<PathBuf> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;

    use super::*;

    #[test]
    fn an_open_key_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let key = folder.path().join("key");
        assert!(readable(&key, None).is_none());
        fs::write(&key, "x").unwrap();
        fs::set_permissions(&key, Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(folder.path(), Permissions::from_mode(0o700)).unwrap();
        assert!(open_to_others(&key).is_none());
        assert!(
            readable(&key, None)
                .unwrap()
                .contains("Renew all passwords")
        );
        fs::set_permissions(folder.path(), Permissions::from_mode(0o750)).unwrap();
        assert!(open_to_others(&key).is_some());
    }

    #[test]
    fn only_a_clear_answer_counts_as_good() {
        let output = |code: i32, text: &str| {
            Ok(Output {
                status: ExitStatus::from_raw(code << 8),
                stdout: text.into(),
                stderr: Vec::new(),
            })
        };
        let failed = || Err(io::ErrorKind::NotFound.into());
        let none = "No snapshots for disk3s2\n";
        assert_eq!(judge_snapshots(output(0, none)), None);
        let found = judge_snapshots(output(0, "Snapshots for disk3s2 (1 found)\n"));
        assert!(found.unwrap().contains("has snapshots, so"));
        for unclear in [output(1, none), failed()] {
            let text = judge_snapshots(unclear).unwrap();
            assert!(text.contains("cannot see"), "{text}");
        }
        assert_eq!(judge_attempt(output(0, "tried\n")), None);
        assert!(
            judge_attempt(output(0, "xtried\n"))
                .unwrap()
                .contains("Renew all passwords")
        );
        for unclear in [output(0, ""), output(0, "x"), failed()] {
            let text = judge_attempt(unclear).unwrap();
            assert!(text.contains("cannot see"), "{text}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_volume_of_a_file_is_found() {
        for (path, found) in [
            ("/not/there", "/"),
            (crate::command::KEY, "/System/Volumes/Preboot"),
        ] {
            assert_eq!(volume(Path::new(path)).unwrap(), Path::new(found));
        }
    }
}
