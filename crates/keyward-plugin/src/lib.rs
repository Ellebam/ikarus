//! What a plugin of the keeper needs: its job from the service, the caller's connection and one secret for one action.
//! It knows no part of the keeper itself. The keeper speaks the same way with it.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use zeroize::Zeroizing;

/// The target of a use case as the operator wrote it. Only the plugin knows what the names mean.
pub type Settings = BTreeMap<String, String>;

const MAX_FRAME: usize = 256 * 1024;

/// A secret value. It never appears in debug output and its memory is wiped.
#[derive(Clone, PartialEq, Eq)]
pub struct Value(Zeroizing<Vec<u8>>);

impl Value {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(Zeroizing::new(bytes))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a secret")
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&Zeroizing::new(STANDARD.encode(self.bytes())))
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = Zeroizing::new(String::deserialize(deserializer)?);
        STANDARD
            .decode(text.as_bytes())
            .map(Self::new)
            .map_err(|_| serde::de::Error::custom("a value is not base64"))
    }
}

/// What a plugin says about itself.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Description {
    /// Clients speak to it through a socket of its own for every secret, as SSH does.
    pub socket: bool,
    /// It reaches its target by itself. Without this the system gives it no network.
    pub network: bool,
    /// Programs that need this plugin, each with the subcommands that a learning record may name.
    pub programs: BTreeMap<String, Vec<String>>,
}

#[derive(Serialize, Deserialize)]
pub enum Job {
    /// Check and complete the settings of a new use case.
    Check { settings: Settings, secret: Value },
    /// Serve one connection. The secret follows for each action.
    Connect {
        uses: Vec<Allowed>,
        token: Option<String>,
    },
}

/// One use case of the secret.
#[derive(Clone, Serialize, Deserialize)]
pub struct Allowed {
    pub settings: Settings,
    pub change: bool,
}

/// The plugin wants to do one thing for the use case with this number. No number means that none fits,
/// and the keeper then only notes the refusal.
#[derive(Serialize, Deserialize)]
pub struct Want {
    pub number: Option<usize>,
    pub change: bool,
    pub text: String,
}

pub trait Plugin {
    fn describe() -> Description;
    fn check(settings: Settings, secret: &Value) -> Result<Settings, String>;
    fn connect(
        uses: Vec<Allowed>,
        token: Option<String>,
        client: UnixStream,
        keeper: &mut Keeper,
    ) -> io::Result<()>;
}

/// The way from a plugin back to the service.
pub struct Keeper(UnixStream);

impl Keeper {
    pub fn new(stream: UnixStream) -> Self {
        Self(stream)
    }

    /// Ask for the secret for one action. The error says why the keeper refused.
    pub fn ask(&mut self, want: &Want) -> io::Result<Result<Value, String>> {
        send(&mut self.0, want)?;
        receive(&mut self.0)
    }

    /// Tell the keeper that no use case fits. The text must not repeat what the caller sent.
    pub fn refuse(&mut self, text: &str) -> io::Result<()> {
        let want = Want {
            number: None,
            change: false,
            text: text.into(),
        };
        self.ask(&want).map(drop)
    }
}

/// The whole `main` of a plugin. The service passes its own connection as input and the caller's as output.
pub fn run<P: Plugin>() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("describe") {
        println!("{}", serde_json::to_string(&P::describe())?);
        return Ok(());
    }
    let mut keeper = UnixStream::from(io::stdin().as_fd().try_clone_to_owned()?);
    match receive(&mut keeper)? {
        Job::Check { settings, secret } => send(&mut keeper, &P::check(settings, &secret)),
        Job::Connect { uses, token } => {
            let client = UnixStream::from(io::stdout().as_fd().try_clone_to_owned()?);
            P::connect(uses, token, client, &mut Keeper::new(keeper))
        }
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

/// Text that can hold secrets, with empty bytes in front and room behind.
/// It gets its whole room at once, because a growing buffer leaves copies behind.
#[doc(hidden)]
pub fn plain_text(
    message: &impl Serialize,
    front: usize,
    behind: usize,
) -> io::Result<Zeroizing<Vec<u8>>> {
    let mut length = Length(front + behind);
    serde_json::to_writer(&mut length, message)?;
    let mut text = Zeroizing::new(Vec::with_capacity(length.0));
    text.resize(front, 0);
    serde_json::to_writer(&mut *text, message)?;
    Ok(text)
}

/// Send one message with its length in front.
pub fn send(stream: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut bytes = plain_text(message, 4, 0)?;
    let length = bytes.len() - 4;
    if length > MAX_FRAME {
        return Err(io::Error::other("the message is too long"));
    }
    bytes[..4].copy_from_slice(&u32::try_from(length).unwrap_or(u32::MAX).to_be_bytes());
    stream.write_all(&bytes)
}

/// Read exactly one message, so that following bytes stay for the plugin.
pub fn receive<T: DeserializeOwned>(stream: &mut impl Read) -> io::Result<T> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > MAX_FRAME {
        return Err(io::Error::other("the message is too long"));
    }
    let mut bytes = Zeroizing::new(vec![0; length]);
    stream.read_exact(&mut bytes)?;
    serde_json::from_slice(&bytes).map_err(|_| io::Error::other("the message has a wrong form"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_with_secrets_gets_its_room_at_once() {
        let value = Value::new(vec![b'x'; 65_536]);
        // A buffer that grew would have more room than somebody asked for.
        let text = plain_text(&value, 4, 16).unwrap();
        assert_eq!(text[4..], serde_json::to_vec(&value).unwrap());
        assert_eq!(
            (&text[..4], text.capacity()),
            (&[0; 4][..], text.len() + 16)
        );
    }

    #[test]
    fn a_message_has_a_longest_length() {
        // Two characters are the quotes of the text.
        let mut wire = Vec::new();
        send(&mut wire, &"x".repeat(MAX_FRAME - 2)).unwrap();
        assert_eq!(wire.len(), 4 + MAX_FRAME);
        let back: String = receive(&mut &wire[..]).unwrap();
        assert_eq!(back.len(), MAX_FRAME - 2);
        for more in [1, 2] {
            let mut wire = Vec::new();
            assert!(send(&mut wire, &"x".repeat(MAX_FRAME - 2 + more)).is_err());
            assert!(wire.is_empty());
        }
        let long = u32::try_from(MAX_FRAME + 1).unwrap().to_be_bytes();
        let wire = [&long[..], &b"1".repeat(MAX_FRAME + 1)].concat();
        let error = receive::<Value>(&mut &wire[..]).unwrap_err();
        assert_eq!(error.to_string(), "the message is too long");
    }

    #[test]
    fn a_refusal_names_no_use_case_and_a_value_never_shows() {
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        let answer: Result<Value, String> = Err("noted".into());
        send(&mut theirs, &answer).unwrap();
        Keeper::new(ours).refuse("another server").unwrap();
        let want: Want = receive(&mut theirs).unwrap();
        assert_eq!((want.number, want.change), (None, false));
        assert_eq!(want.text, "another server");
        assert_eq!(
            format!("{:?}", Value::new(b"invented".to_vec())),
            "a secret"
        );
    }
}
