//! Starts plugins, each closed off from everything the keeper stores.

use std::collections::BTreeMap;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::rules::{Use, check_name};
use keyward_plugin::{Allowed, Description, Job, Settings, Value, receive, send};

const CHECK_TIME: Duration = Duration::from_secs(20);
const MAX_DESCRIPTION: u64 = 64 * 1024;

#[derive(Clone)]
pub struct Plugins {
    pub folder: PathBuf,
    /// Folders that no plugin may touch.
    pub closed: Vec<PathBuf>,
}

impl Plugins {
    fn command(&self, name: &str, network: bool) -> Result<Command, String> {
        check_name(name)?;
        let path = self.folder.join(name);
        if !path.is_file() {
            return Err("There is no such plugin.".into());
        }
        let mut command = if cfg!(target_os = "macos") {
            let mut command = Command::new("/usr/bin/sandbox-exec");
            command
                .arg("-p")
                .arg(self.profile(&path, network))
                .arg(&path);
            command
        } else {
            Command::new(&path)
        };
        command.env_clear().current_dir("/").stderr(Stdio::null());
        Ok(command)
    }

    /// The rules of macOS for one plugin. The last fitting rule counts.
    fn profile(&self, path: &Path, network: bool) -> String {
        let mut text = String::from(
            "(version 1)(allow default)(deny file-write*)(deny process-fork)(deny process-exec*)\
             (deny signal)(deny process-info*)(allow process-info* (target self))(deny mach-priv-task-port)",
        );
        text += &format!("(allow process-exec* (literal {}))", quoted(path));
        text += "(deny network*)";
        if network {
            // Out to other computers only. The one local socket is the way to look up names.
            text += "(allow network-outbound (remote ip))\
                     (allow network-outbound (literal \"/private/var/run/mDNSResponder\"))";
        }
        for folder in &self.closed {
            // macOS knows files of the data volume by two paths.
            let twin =
                Path::new("/System/Volumes/Data").join(folder.strip_prefix("/").unwrap_or(folder));
            for path in [folder, &twin] {
                text += &format!("(deny file* (subpath {}))", quoted(path));
            }
        }
        text
    }

    pub fn describe(&self, name: &str) -> Result<Description, String> {
        let mut child = self
            .command(name, false)?
            .arg("describe")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("The plugin {name} does not start: {e}"))?;
        let mut text = String::new();
        if let Some(output) = child.stdout.take() {
            let _ = output.take(MAX_DESCRIPTION).read_to_string(&mut text);
        }
        let _ = child.kill();
        let _ = child.wait();
        serde_json::from_str(&text)
            .map_err(|_| format!("The plugin {name} does not describe itself."))
    }

    pub fn all(&self) -> BTreeMap<String, Description> {
        let names = std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten();
        names
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter_map(|name| Some((name.clone(), self.describe(&name).ok()?)))
            .collect()
    }

    pub fn check(&self, name: &str, settings: Settings, secret: Value) -> Result<Settings, String> {
        let failed = |e: io::Error| format!("The plugin {name} did not check the use case: {e}");
        let (mut ours, theirs) = UnixStream::pair().map_err(failed)?;
        ours.set_read_timeout(Some(CHECK_TIME)).map_err(failed)?;
        let mut child = self
            .command(name, false)?
            .stdin(OwnedFd::from(theirs))
            .stdout(Stdio::null())
            .spawn()
            .map_err(failed)?;
        let result =
            send(&mut ours, &Job::Check { settings, secret }).and_then(|()| receive(&mut ours));
        let _ = child.kill();
        let _ = child.wait();
        result.map_err(failed)?
    }

    /// Start a plugin for one connection. The caller's stream goes over to it.
    pub fn connect(
        &self,
        name: &str,
        network: bool,
        uses: &[Use],
        token: Option<String>,
        client: UnixStream,
    ) -> Result<(Child, UnixStream), String> {
        let failed = |e: io::Error| format!("The plugin {name} does not start: {e}");
        let (mut ours, theirs) = UnixStream::pair().map_err(failed)?;
        let mut child = self
            .command(name, network)?
            .stdin(OwnedFd::from(theirs))
            .stdout(OwnedFd::from(client))
            .spawn()
            .map_err(failed)?;
        let allowed = |u: &Use| Allowed {
            settings: u.settings.clone(),
            change: u.change,
        };
        let uses = uses.iter().map(allowed).collect();
        if let Err(e) = send(&mut ours, &Job::Connect { uses, token }) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(failed(e));
        }
        Ok((child, ours))
    }
}

/// A path as text in the language of the sandbox.
fn quoted(path: &Path) -> String {
    let text = path.to_string_lossy();
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::net::TcpListener;
    use std::os::unix::net::UnixListener;

    use super::*;

    #[test]
    fn a_plugin_with_network_reaches_no_local_socket() {
        let folder = tempfile::Builder::new()
            .prefix("kw")
            .tempdir_in("/tmp")
            .unwrap();
        let real = folder.path().canonicalize().unwrap();
        let path = real.join("some.sock");
        let _local = UnixListener::bind(&path).unwrap();
        let open = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = open.local_addr().unwrap().port().to_string();
        let program = Path::new("/usr/bin/nc");
        let plugins = Plugins {
            folder: real.clone(),
            closed: vec![real.join("closed")],
        };
        let run = |profile: &str, words: &[&str]| {
            Command::new("/usr/bin/sandbox-exec")
                .args(["-p", profile])
                .arg(program)
                .args(words)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success()
        };
        let closed = plugins.profile(program, true);
        let local = ["-w", "1", "-U", path.to_str().unwrap()];
        assert!(run("(version 1)(allow default)", &local), "the test itself");
        assert!(!run(&closed, &local));
        assert!(run(&closed, &["-z", "localhost", &port]));
        assert!(!run(
            &plugins.profile(program, false),
            &["-z", "localhost", &port]
        ));
        // It cannot open a port for others either.
        let wait = ["-l", "-w", "1", "127.0.0.1", "0"];
        assert!(!run(&closed, &wait));
    }
}
