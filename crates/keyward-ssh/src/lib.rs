//! Signs SSH logins for one server. It speaks the protocol of the SSH agent.

mod keys;
mod wire;

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use keyward_plugin::{Allowed, Description, Keeper, Plugin, Settings, Value, Want};

use keys::{KIND, LoginKey, fingerprint, verify};
use wire::{Reader, put};

const MAX_MESSAGE: usize = 262_144;
/// So long may a caller say nothing.
const PATIENCE: Duration = Duration::from_secs(5 * 60);
const FAILURE: u8 = 5;
const SUCCESS: u8 = 6;
const LIST: u8 = 11;
const LIST_ANSWER: u8 = 12;
const SIGN: u8 = 13;
const SIGN_ANSWER: u8 = 14;
const EXTENSION: u8 = 27;
const LOGIN: u8 = 50;
const BIND: &[u8] = b"session-bind@openssh.com";
const HOST_BOUND: &[u8] = b"publickey-hostbound-v00@openssh.com";

pub struct Ssh;

/// The server that this connection talks to, proven by a signature with its host key.
struct Session {
    host_key: Vec<u8>,
    id: Vec<u8>,
}

/// What the one allowed kind of signature says.
struct Login<'a> {
    session: &'a [u8],
    user: &'a [u8],
    key: &'a [u8],
    host_key: Option<&'a [u8]>,
}

impl Plugin for Ssh {
    fn describe() -> Description {
        let words = ["clone", "fetch", "ls-remote", "pull", "push", "submodule"];
        let mut programs: std::collections::BTreeMap<_, _> =
            [("git".to_string(), words.map(String::from).to_vec())].into();
        for name in ["ssh", "scp", "sftp", "rsync"] {
            programs.insert(name.into(), Vec::new());
        }
        Description {
            socket: true,
            network: false,
            programs,
        }
    }

    fn check(mut settings: Settings, secret: &Value) -> Result<Settings, String> {
        let known = ["fingerprint", "host", "user"];
        if let Some(name) = settings.keys().find(|name| !known.contains(&name.as_str())) {
            return Err(format!(
                "ssh does not know the setting {name}. It knows {}.",
                known.join(", ")
            ));
        }
        if settings.get("host").is_none_or(String::is_empty) {
            return Err("Say which server, with host=NAME. It is only a name for you.".into());
        }
        let good = |text: &str| {
            text.strip_prefix("SHA256:")
                .is_some_and(|hash| hash.len() == 43)
        };
        if !settings
            .get("fingerprint")
            .is_some_and(|all| all.split(',').all(good))
        {
            return Err(
                "Say which host key the server has, with fingerprint=SHA256:... from its provider. \
                 Several are possible with commas."
                    .into(),
            );
        }
        settings
            .entry("user".into())
            .or_insert_with(|| "git".into());
        let key = LoginKey::read(secret)?;
        settings.insert("public".into(), STANDARD.encode(key.public));
        Ok(settings)
    }

    fn connect(
        uses: Vec<Allowed>,
        _token: Option<String>,
        mut client: UnixStream,
        keeper: &mut Keeper,
    ) -> io::Result<()> {
        client.set_read_timeout(Some(PATIENCE))?;
        let mut agent = Agent {
            uses,
            session: None,
            closed: false,
        };
        loop {
            let mut length = [0; 4];
            if client.read_exact(&mut length).is_err() {
                return Ok(());
            }
            let length = u32::from_be_bytes(length) as usize;
            if !(1..=MAX_MESSAGE).contains(&length) {
                return Err(io::Error::other("a message has a wrong length"));
            }
            let mut message = vec![0; length];
            client.read_exact(&mut message)?;
            let answer = agent.answer(&message, keeper)?;
            let mut bytes = Vec::with_capacity(answer.len() + 4);
            put(&mut bytes, &answer);
            client.write_all(&bytes)?;
        }
    }
}

struct Agent {
    uses: Vec<Allowed>,
    session: Option<Session>,
    /// Somebody tried to bind twice or to forward this connection. Nothing is signed any more.
    closed: bool,
}

impl Agent {
    fn answer(&mut self, message: &[u8], keeper: &mut Keeper) -> io::Result<Vec<u8>> {
        let mut rest = Reader(&message[1..]);
        Ok(match message[0] {
            LIST => self.list(),
            EXTENSION if rest.string() == Some(BIND) => {
                let bound = self.bind(rest).is_some();
                self.closed |= !bound;
                vec![if bound { SUCCESS } else { FAILURE }]
            }
            SIGN => self.sign(rest, keeper)?.unwrap_or_else(|| vec![FAILURE]),
            _ => vec![FAILURE],
        })
    }

    fn list(&self) -> Vec<u8> {
        let mut keys: Vec<_> = self.uses.iter().filter_map(public).collect();
        keys.sort();
        keys.dedup();
        let mut answer = vec![LIST_ANSWER];
        answer.extend(u32::try_from(keys.len()).unwrap_or(0).to_be_bytes());
        for key in keys {
            put(&mut answer, &key);
            put(&mut answer, b"keyward");
        }
        answer
    }

    fn bind(&mut self, mut rest: Reader<'_>) -> Option<()> {
        let (host_key, id, signature) = (rest.string()?, rest.string()?, rest.string()?);
        let forwarding = rest.byte()?;
        rest.end()?;
        if self.closed || self.session.is_some() || forwarding != 0 || id.is_empty() {
            return None;
        }
        verify(host_key, id, signature)?;
        self.session = Some(Session {
            host_key: host_key.into(),
            id: id.into(),
        });
        Some(())
    }

    fn sign(&self, mut rest: Reader<'_>, keeper: &mut Keeper) -> io::Result<Option<Vec<u8>>> {
        let Some((number, data)) = self.fits(&mut rest) else {
            keeper.refuse("a signature for another server, user or purpose")?;
            return Ok(None);
        };
        let settings = &self.uses[number].settings;
        let text = format!("sign in as {} on {}", settings["user"], settings["host"]);
        // Nobody can see what a login does later, so it counts as a change.
        let want = Want {
            number: Some(number),
            change: true,
            text,
        };
        let Ok(secret) = keeper.ask(&want)? else {
            return Ok(None);
        };
        let key = LoginKey::read(&secret).map_err(io::Error::other)?;
        let mut answer = vec![SIGN_ANSWER];
        put(&mut answer, &key.sign(data));
        Ok(Some(answer))
    }

    /// The use case that allows this signature.
    fn fits<'a>(&self, rest: &mut Reader<'a>) -> Option<(usize, &'a [u8])> {
        let (key, data, flags) = (rest.string()?, rest.string()?, rest.number()?);
        rest.end()?;
        // Flags choose a kind of RSA signature.
        if flags != 0 {
            return None;
        }
        let session = self.session.as_ref().filter(|_| !self.closed)?;
        let login = parse(data)?;
        if login.session != session.id
            || login.key != key
            || login.host_key.is_some_and(|host| host != session.host_key)
        {
            return None;
        }
        let server = fingerprint(&session.host_key);
        let number = self.uses.iter().position(|used| {
            let setting = |name: &str| used.settings.get(name).map_or("", String::as_str);
            used.change
                && setting("fingerprint")
                    .split(',')
                    .any(|known| known == server)
                && setting("user").as_bytes() == login.user
                && public(used).as_deref() == Some(key)
        })?;
        Some((number, data))
    }
}

fn public(used: &Allowed) -> Option<Vec<u8>> {
    STANDARD.decode(used.settings.get("public")?).ok()
}

/// Read a login request as RFC 4252 defines it. Every other text is refused, so nothing else gets signed.
fn parse(data: &[u8]) -> Option<Login<'_>> {
    let mut data = Reader(data);
    let session = data.string()?;
    if data.byte()? != LOGIN {
        return None;
    }
    let (user, service, method) = (data.string()?, data.string()?, data.string()?);
    if service != b"ssh-connection" || data.byte()? != 1 || data.string()? != KIND {
        return None;
    }
    let key = data.string()?;
    let host_key = match method {
        b"publickey" => None,
        HOST_BOUND => Some(data.string()?),
        _ => return None,
    };
    data.end()?;
    Some(Login {
        session,
        user,
        key,
        host_key,
    })
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

    use super::*;

    fn text(parts: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        parts.iter().for_each(|part| put(&mut out, part));
        out
    }

    struct Host(Ed25519KeyPair);

    impl Host {
        fn new() -> Self {
            Self(Ed25519KeyPair::generate().unwrap())
        }

        fn key(&self) -> Vec<u8> {
            text(&[KIND, self.0.public_key().as_ref()])
        }

        fn binding(&self, id: &[u8], forwarding: u8) -> Vec<u8> {
            let signature = text(&[KIND, self.0.sign(id).as_ref()]);
            let mut message = vec![EXTENSION];
            message.extend(text(&[BIND, &self.key(), id, &signature]));
            message.push(forwarding);
            message
        }
    }

    const KEY: &[u8] = b"the login key";

    fn agent(host: &Host) -> Agent {
        let settings = [
            ("fingerprint", fingerprint(&host.key())),
            ("user", "git".into()),
            ("public", STANDARD.encode(KEY)),
        ];
        Agent {
            uses: vec![Allowed {
                settings: settings.map(|(a, b)| (a.to_string(), b)).into(),
                change: true,
            }],
            session: None,
            closed: false,
        }
    }

    fn bind(agent: &mut Agent, message: &[u8]) -> bool {
        let (stream, _other) = UnixStream::pair().unwrap();
        // The keeper is not asked for a binding.
        agent.answer(message, &mut Keeper::new(stream)).unwrap() == [SUCCESS]
    }

    fn login(session: &[u8], key: &[u8], method: &[u8], host: Option<&[u8]>) -> Vec<u8> {
        let mut data = text(&[session]);
        data.push(LOGIN);
        data.extend(text(&[b"git", b"ssh-connection", method]));
        data.push(1);
        data.extend(text(&[KIND, key]));
        data.extend(host.map(|host| text(&[host])).unwrap_or_default());
        data
    }

    fn signs(agent: &Agent, data: &[u8]) -> bool {
        let mut rest = text(&[KEY, data]);
        rest.extend([0; 4]);
        agent.fits(&mut Reader(&rest)).is_some()
    }

    #[test]
    fn only_a_login_of_the_bound_session_fits() {
        let host = Host::new();
        let mut agent = agent(&host);
        let plain = login(b"one", KEY, b"publickey", None);
        assert!(!signs(&agent, &plain), "not bound yet");
        assert!(bind(&mut agent, &host.binding(b"one", 0)));
        assert!(signs(&agent, &plain));
        let bound = |key: &[u8]| login(b"one", KEY, HOST_BOUND, Some(key));
        assert!(signs(&agent, &bound(&host.key())));
        assert!(!signs(&agent, &bound(&Host::new().key())));
        assert!(!signs(&agent, &login(b"two", KEY, b"publickey", None)));
        assert!(!signs(&agent, &login(b"one", b"other", b"publickey", None)));
        assert!(!signs(&agent, &login(b"one", KEY, b"password", None)));
        assert!(!signs(&agent, &[&plain[..], b"x"].concat()));
    }

    #[test]
    fn a_second_forwarded_or_wrong_binding_closes_the_agent() {
        let host = Host::new();
        let plain = login(b"one", KEY, b"publickey", None);
        let mut wrong = host.binding(b"one", 0);
        let last = wrong.len() - 2;
        wrong[last] ^= 1;
        let longer = [host.binding(b"one", 0), vec![0]].concat();
        for bad in [
            host.binding(b"two", 0),
            host.binding(b"one", 1),
            wrong,
            longer,
        ] {
            let mut agent = agent(&host);
            assert!(bind(&mut agent, &host.binding(b"one", 0)));
            assert!(!bind(&mut agent, &bad));
            assert!(!signs(&agent, &plain));
        }
        for bad in [host.binding(b"one", 1), host.binding(b"", 0)] {
            let mut agent = agent(&host);
            assert!(!bind(&mut agent, &bad));
            assert!(!bind(&mut agent, &host.binding(b"one", 0)));
            assert!(!signs(&agent, &plain));
        }
    }
}
