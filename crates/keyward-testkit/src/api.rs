//! A keeper of its own for each test, in a folder of its own, without root.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub struct Keeper {
    pub program: PathBuf,
    pub folder: PathBuf,
    service: Child,
    _temporary: tempfile::TempDir,
}

/// An example that cargo builds together with this program.
pub fn example(program: &str, name: &str) -> PathBuf {
    Path::new(program).with_file_name("examples").join(name)
}

impl Keeper {
    pub fn start(program: &Path, plugins: &[(&str, PathBuf)]) -> Self {
        // Not TMPDIR, because the path of a socket must stay short.
        let temporary = tempfile::Builder::new()
            .prefix("kw")
            .tempdir_in("/tmp")
            .unwrap();
        // The sandbox of macOS only knows real paths.
        let folder = temporary.path().canonicalize().unwrap();
        for name in ["data", "run", "plugins", "key"] {
            fs::create_dir(folder.join(name)).unwrap();
        }
        for (name, path) in plugins {
            fs::copy(path, folder.join("plugins").join(name)).unwrap();
        }
        let prepared = Command::new(program)
            .arg("--folder")
            .arg(&folder)
            .args(["prepare", "--key"])
            .arg(folder.join("key/key"))
            .status()
            .unwrap();
        assert!(prepared.success());
        let service = launch(program, &folder);
        Self {
            program: program.into(),
            folder,
            service,
            _temporary: temporary,
        }
    }

    pub fn stop(&mut self) {
        self.service.kill().unwrap();
        self.service.wait().unwrap();
    }

    pub fn restart(&mut self) {
        self.stop();
        self.service = launch(&self.program, &self.folder);
    }

    pub fn command(&self, words: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command.arg("--folder").arg(&self.folder).args(words);
        command
    }

    /// As the operator behind `sudo`. Returns whether it worked and everything it printed.
    pub fn root(&self, words: &[&str]) -> (bool, String) {
        shown(&self.command(words).output().unwrap())
    }

    /// As an agent in the normal login.
    pub fn agent(&self, words: &[&str]) -> (bool, String) {
        shown(
            &self
                .command(&[&["--login"], words].concat())
                .output()
                .unwrap(),
        )
    }

    pub fn add(&self, name: &str, area: &str, value: &str) {
        let (good, text) = self.add_as(&[], name, area, value);
        assert!(good, "{text}");
    }

    pub fn add_as(&self, first: &[&str], name: &str, area: &str, value: &str) -> (bool, String) {
        let mut child = self
            .command(&[first, &["add", name, "--area", area]].concat())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(value.as_bytes())
            .unwrap();
        shown(&child.wait_with_output().unwrap())
    }

    /// Wait for the next open question and answer it as the operator.
    pub fn decide(&self, word: &str) -> String {
        let number = until("a question", || {
            let (_, status) = self.root(&["status"]);
            let line = status
                .lines()
                .find_map(|l| l.strip_prefix("question ").map(String::from))?;
            Some(line.split(':').next().unwrap().to_string())
        });
        let (good, text) = self.root(&[word, &number]);
        assert!(good, "{text}");
        text
    }

    pub fn socket(&self, name: &str) -> PathBuf {
        self.folder.join("run").join(name)
    }

    pub fn talk(&self, socket: &str) -> Talk {
        let path = self.socket(socket);
        let stream = until("a socket", || UnixStream::connect(&path).ok());
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        Talk {
            input: BufReader::new(stream.try_clone().unwrap()),
            output: stream,
        }
    }

    pub fn log(&self) -> String {
        self.root(&["log"]).1
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        let _ = self.service.kill();
        let _ = self.service.wait();
    }
}

fn launch(program: &Path, folder: &Path) -> Child {
    let user = rustix::process::getuid().as_raw().to_string();
    let _ = fs::remove_file(folder.join("run/keyward.sock"));
    // Half as many open files as macOS gives a service, so that a test needs fewer programs to go past them.
    let service = Command::new("/bin/sh")
        .args(["-c", "ulimit -Sn 128; exec \"$0\" \"$@\""])
        .arg(program)
        .arg("--folder")
        .arg(folder)
        .args(["serve", "--user", &user, "--admin", &user, "--key"])
        .arg(folder.join("key/key"))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    until("the service", || {
        UnixStream::connect(folder.join("run/keyward.sock")).ok()
    });
    service
}

pub fn until<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "waited too long for {what}"
        );
        sleep(Duration::from_millis(20));
    }
}

fn shown(output: &Output) -> (bool, String) {
    let text = [&output.stdout[..], &output.stderr].concat();
    (
        output.status.success(),
        String::from_utf8_lossy(&text).into_owned(),
    )
}

/// A conversation with the plugin for tests.
pub struct Talk {
    input: BufReader<UnixStream>,
    output: UnixStream,
}

impl Talk {
    pub fn say(&mut self, line: &str) {
        let _ = writeln!(self.output, "{line}");
    }

    /// An empty text means that the other side closed the connection.
    pub fn hear(&mut self) -> String {
        let mut line = String::new();
        let _ = self.input.read_line(&mut line);
        line.trim_end().into()
    }

    pub fn ask(&mut self, line: &str) -> String {
        self.say(line);
        self.hear()
    }
}
