//! Real git and ssh against a server of this test. Nothing of the user's own SSH setup is read.
#![cfg(target_os = "macos")]

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use keyward_testkit::api::{Keeper, example, until};

const PROGRAM: &str = env!("CARGO_BIN_EXE_keyward-ssh");

fn run(command: &mut Command) -> (bool, String) {
    let output = command.stdin(Stdio::null()).output().unwrap();
    let text = [&output.stdout[..], &output.stderr].concat();
    (
        output.status.success(),
        String::from_utf8_lossy(&text).into_owned(),
    )
}

fn good(result: (bool, String)) -> String {
    assert!(result.0, "{}", result.1);
    result.1
}

fn make_key(path: &Path, kind: &str) {
    let mut command = Command::new("/usr/bin/ssh-keygen");
    good(run(command
        .args(["-q", "-N", "", "-C", "test", "-t", kind, "-f"])
        .arg(path)));
}

struct Server {
    process: Child,
    port: u16,
    fingerprints: String,
}

impl Server {
    fn start(folder: &Path, authorized: &Path) -> Self {
        fs::create_dir(folder).unwrap();
        let mut config = format!(
            "ListenAddress 127.0.0.1\nPidFile none\nUsePAM no\nStrictModes no\nPasswordAuthentication no\n\
             KbdInteractiveAuthentication no\nAllowAgentForwarding yes\nAuthorizedKeysFile {}\n",
            authorized.display()
        );
        let mut fingerprints = Vec::new();
        for kind in ["ed25519", "ecdsa", "rsa"] {
            let key = folder.join(kind);
            make_key(&key, kind);
            let line = good(run(Command::new("/usr/bin/ssh-keygen")
                .arg("-lf")
                .arg(&key)));
            fingerprints.push(line.split(' ').nth(1).unwrap().to_string());
            config += &format!("HostKey {}\n", key.display());
        }
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        fs::write(folder.join("config"), format!("{config}Port {port}\n")).unwrap();
        let process = Command::new("/usr/sbin/sshd")
            .args(["-D", "-f"])
            .arg(folder.join("config"))
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        until("sshd", || TcpStream::connect(("127.0.0.1", port)).ok());
        Self {
            process,
            port,
            fingerprints: fingerprints.join(","),
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

struct Place {
    keeper: Keeper,
    server: Server,
    folder: PathBuf,
    user: String,
    public: PathBuf,
}

impl Place {
    fn new() -> Self {
        let program = Path::new(PROGRAM);
        let keeper = Keeper::start(&example(PROGRAM, "ssh_keeper"), &[("ssh", program.into())]);
        let folder = keeper.folder.clone();
        let key = folder.join("login");
        make_key(&key, "ed25519");
        keeper.add("robot", "work", &fs::read_to_string(&key).unwrap());
        fs::remove_file(&key).unwrap();
        let public = key.with_extension("pub");
        let server = Server::start(&folder.join("server"), &public);
        let user = good(run(Command::new("/usr/bin/id").arg("-un")))
            .trim()
            .to_string();
        good(keeper.root(&["level", "work", "free"]));
        Self {
            keeper,
            server,
            folder,
            user,
            public,
        }
    }

    fn allow(&self, user: &str, change: bool) {
        let fingerprint = format!("fingerprint={}", self.server.fingerprints);
        let user = format!("user={user}");
        let mut words = vec!["allow", "robot", "ssh", "host=test", &fingerprint, &user];
        if change {
            words.push("--change");
        }
        good(self.keeper.root(&words));
    }

    /// The words of an ssh command that knows only this test.
    fn ssh(&self, port: u16, more: &[&str]) -> Vec<String> {
        let socket = self.keeper.socket("ssh-robot.sock");
        until("the socket", || socket.exists().then_some(()));
        let mut words: Vec<String> = ["/usr/bin/ssh", "-F", "/dev/null", "-p"]
            .map(Into::into)
            .into();
        words.push(port.to_string());
        for option in [
            "BatchMode=yes".into(),
            "StrictHostKeyChecking=no".into(),
            "UserKnownHostsFile=/dev/null".into(),
            "LogLevel=ERROR".into(),
            "IdentitiesOnly=yes".into(),
            format!("IdentityFile={}", self.public.display()),
            format!("IdentityAgent={}", socket.display()),
        ] {
            words.extend(["-o".into(), option]);
        }
        words.extend(more.iter().map(ToString::to_string));
        words
    }

    fn login(&self, port: u16, more: &[&str], user: &str, order: &str) -> (bool, String) {
        let words = self.ssh(port, more);
        run(Command::new(&words[0])
            .args(&words[1..])
            .arg(format!("{user}@127.0.0.1"))
            .arg(order))
    }
}

#[test]
fn git_works_without_seeing_the_key() {
    let place = Place::new();
    place.allow(&place.user, true);
    let bare = place.folder.join("tickets.git");
    let git = |folder: &Path, words: &[&str]| {
        good(run(Command::new("git")
            .current_dir(folder)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env(
                "GIT_SSH_COMMAND",
                place.ssh(place.server.port, &[]).join(" "),
            )
            .args(["-c", "user.name=test", "-c", "user.email=test@test.example"])
            .args(words)))
    };
    git(&place.folder, &["init", "-q", "--bare", "tickets.git"]);
    let url = format!("ssh://{}@127.0.0.1{}", place.user, bare.display());
    git(&place.folder, &["clone", "-q", &url, "work"]);
    let work = place.folder.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "first"]);
    git(&work, &["push", "-q", "origin", "HEAD:main"]);
    assert!(git(&work, &["ls-remote", &url]).contains("refs/heads/main"));
    let log = place.keeper.log();
    assert_eq!(
        log.matches("used robot ssh change sign in as").count(),
        3,
        "{log}"
    );
}

#[test]
fn every_kind_of_host_key_proves_the_server() {
    let place = Place::new();
    place.allow(&place.user, true);
    for kind in [
        "ssh-ed25519",
        "ecdsa-sha2-nistp256",
        "rsa-sha2-256",
        "rsa-sha2-512",
    ] {
        let option = format!("HostKeyAlgorithms={kind}");
        good(place.login(place.server.port, &["-o", &option], &place.user, "true"));
    }
}

#[test]
fn a_signature_only_works_for_this_server_and_user() {
    let place = Place::new();
    // The other server accepts the same key, so only the keeper stands in the way.
    let other = Server::start(&place.folder.join("other"), &place.public);
    place.allow(&place.user, true);
    good(place.login(place.server.port, &[], &place.user, "true"));
    assert!(!place.login(other.port, &[], &place.user, "true").0);
    good(place.keeper.root(&["deny", "robot"]));
    place.allow("somebody", true);
    assert!(!place.login(place.server.port, &[], &place.user, "true").0);
    good(place.keeper.root(&["deny", "robot"]));
    place.allow(&place.user, false);
    assert!(!place.login(place.server.port, &[], &place.user, "true").0);
}

#[test]
fn a_forwarded_agent_signs_nothing() {
    let place = Place::new();
    place.allow(&place.user, true);
    // The second login runs on the server and has only the forwarded agent.
    let second = place.ssh(place.server.port, &[]).join(" ").replace(
        &format!(
            "IdentityAgent={}",
            place.keeper.socket("ssh-robot.sock").display()
        ),
        "IdentityAgent=SSH_AUTH_SOCK",
    );
    let order = format!(
        "test -S \"$SSH_AUTH_SOCK\" && echo there; {second} {}@127.0.0.1 echo inside",
        place.user
    );
    let (_, text) = place.login(place.server.port, &["-A"], &place.user, &order);
    assert!(text.contains("there") && !text.contains("inside"), "{text}");
}

#[test]
fn other_signatures_and_changes_to_the_agent_are_refused() {
    let place = Place::new();
    place.allow(&place.user, true);
    let socket = place.keeper.socket("ssh-robot.sock");
    let text = place.folder.join("text");
    fs::write(&text, "text").unwrap();
    good(place.login(place.server.port, &[], &place.user, "true"));
    let with_agent = |program: &str| {
        let mut command = Command::new(program);
        command.env("SSH_AUTH_SOCK", &socket);
        command
    };
    assert!(good(run(with_agent("/usr/bin/ssh-add").arg("-L"))).starts_with("ssh-ed25519 "));
    let mut sign = with_agent("/usr/bin/ssh-keygen");
    assert!(
        !run(sign
            .args(["-Y", "sign", "-n", "file", "-f"])
            .arg(&place.public)
            .arg(&text))
        .0
    );
    assert!(!run(with_agent("/usr/bin/ssh-add").arg("-D")).0);
    assert!(!run(with_agent("/usr/bin/ssh-add").arg(place.folder.join("server/ed25519"))).0);
}

#[test]
fn a_login_without_a_proven_server_is_refused() {
    let place = Place::new();
    place.allow(&place.user, true);
    let put = |out: &mut Vec<u8>, bytes: &[u8]| {
        out.extend(u32::try_from(bytes.len()).unwrap().to_be_bytes());
        out.extend(bytes);
    };
    let socket = place.keeper.socket("ssh-robot.sock");
    let ask = |message: &[u8]| {
        let mut stream = until("the socket", || UnixStream::connect(&socket).ok());
        let mut framed = Vec::new();
        put(&mut framed, message);
        stream.write_all(&framed).unwrap();
        let mut length = [0; 4];
        stream.read_exact(&mut length).unwrap();
        let mut answer = vec![0; u32::from_be_bytes(length) as usize];
        stream.read_exact(&mut answer).unwrap();
        answer
    };
    let list = ask(&[11]);
    assert_eq!(list[..5], [12, 0, 0, 0, 1]);
    let length = u32::from_be_bytes(list[5..9].try_into().unwrap()) as usize;
    let key = &list[9..9 + length];
    let mut data = Vec::new();
    put(&mut data, &[7; 32]);
    data.push(50);
    put(&mut data, place.user.as_bytes());
    put(&mut data, b"ssh-connection");
    put(&mut data, b"publickey");
    data.push(1);
    put(&mut data, b"ssh-ed25519");
    put(&mut data, key);
    let mut sign = vec![13];
    put(&mut sign, key);
    put(&mut sign, &data);
    sign.extend([0; 4]);
    assert_eq!(ask(&sign), [5]);
    // A binding whose signature is wrong.
    let mut bind = vec![27];
    put(&mut bind, b"session-bind@openssh.com");
    put(&mut bind, key);
    put(&mut bind, &[7; 32]);
    let mut signature = Vec::new();
    put(&mut signature, b"ssh-ed25519");
    put(&mut signature, &[1; 64]);
    put(&mut bind, &signature);
    bind.push(0);
    assert_eq!(ask(&bind), [5]);
}

/// A real login has the right form, so one more byte or a flag is the only difference.
#[test]
fn a_signature_with_flags_or_more_bytes_is_refused() {
    let place = Place::new();
    place.allow(&place.user, true);
    let real = place.keeper.socket("ssh-robot.sock");
    until("the socket", || real.exists().then_some(()));
    for (name, works) in [("same", true), ("flags", false), ("longer", false)] {
        let path = place.folder.join(format!("{name}.sock"));
        let listener = UnixListener::bind(&path).unwrap();
        let real = real.clone();
        std::thread::spawn(move || {
            for mut client in listener.incoming().flatten() {
                let mut agent = UnixStream::connect(&real).unwrap();
                while let Some(mut message) = frame(&mut client) {
                    if message[0] == 13 && name == "flags" {
                        *message.last_mut().unwrap() = 2;
                    }
                    if message[0] == 13 && name == "longer" {
                        message.push(0);
                    }
                    pass(&mut agent, &message);
                    let Some(answer) = frame(&mut agent) else {
                        break;
                    };
                    pass(&mut client, &answer);
                }
            }
        });
        let mut words = place.ssh(place.server.port, &[]);
        *words.last_mut().unwrap() = format!("IdentityAgent={}", path.display());
        let result = run(Command::new(&words[0])
            .args(&words[1..])
            .arg(format!("{}@127.0.0.1", place.user))
            .arg("true"));
        assert_eq!(result.0, works, "{name}: {}", result.1);
    }
}

fn pass(stream: &mut UnixStream, bytes: &[u8]) {
    let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
    stream.write_all(&[&length[..], bytes].concat()).unwrap();
}

fn frame(stream: &mut UnixStream) -> Option<Vec<u8>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).ok()?;
    let mut bytes = vec![0; u32::from_be_bytes(length) as usize];
    stream.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

#[test]
fn only_a_usable_key_gets_a_use_case() {
    let place = Place::new();
    let fingerprint = format!("fingerprint={}", place.server.fingerprints);
    place.keeper.add("word", "work", "no-key-at-all");
    assert!(
        !place
            .keeper
            .root(&["allow", "word", "ssh", "host=test", &fingerprint])
            .0
    );
    for words in [
        &["host=test"][..],
        &[&fingerprint],
        &["host=test", "fingerprint=SHA256:short"],
        &["host=test", &fingerprint, "port=1"],
    ] {
        assert!(
            !place
                .keeper
                .root(&[&["allow", "robot", "ssh"], words].concat())
                .0,
            "{words:?}"
        );
    }
}
