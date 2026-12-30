//! The one server and path of a use case, and how the password goes into a request.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use keyward_plugin::{Settings, Value};
use zeroize::Zeroizing;

const KNOWN: [&str; 5] = ["auth", "ca", "host", "path", "port"];

#[derive(Debug, PartialEq, Eq)]
pub struct Target<'a> {
    /// The host with its port, unless it is the usual one.
    pub server: String,
    path: &'a str,
    /// None means a bearer token.
    user: Option<&'a str>,
    pub ca: Option<&'a str>,
}

impl<'a> Target<'a> {
    pub fn new(settings: &'a Settings) -> Result<Self, String> {
        if let Some(name) = settings.keys().find(|name| !KNOWN.contains(&name.as_str())) {
            return Err(format!(
                "web does not know the setting {name}. It knows {}.",
                KNOWN.join(", ")
            ));
        }
        let get = |name: &str| settings.get(name).map(String::as_str);
        let host = get("host").unwrap_or_default();
        let good = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-';
        if host.is_empty() || !host.chars().all(good) {
            return Err(
                "Say which server, with host=NAME in small letters and without https.".into(),
            );
        }
        let server = match get("port").map(str::parse::<u16>) {
            None | Some(Ok(443)) => host.into(),
            Some(Ok(port)) if port > 0 => format!("{host}:{port}"),
            Some(_) => return Err("The port is no number of a port.".into()),
        };
        let path = get("path").unwrap_or("/");
        let plain = |c: char| c.is_ascii_alphanumeric() || "/-._~".contains(c);
        if !path.starts_with('/')
            || !path.chars().all(plain)
            || path.contains("//")
            || path.split('/').any(|part| part == "." || part == "..")
        {
            return Err(
                "The path must be plain and start with a slash, such as path=/rest/api.".into(),
            );
        }
        let user = match get("auth").unwrap_or("bearer").split_once(':') {
            None if get("auth").is_none_or(|auth| auth == "bearer") => None,
            Some(("basic", user))
                if !user.is_empty() && !user.contains(|c: char| c == ':' || c.is_control()) =>
            {
                Some(user)
            }
            _ => return Err("Write auth=bearer or auth=basic:USER.".into()),
        };
        Ok(Self {
            server,
            path: path.trim_end_matches('/'),
            user,
            ca: get("ca"),
        })
    }

    /// True for the path itself and everything below it.
    pub fn holds(&self, place: &str) -> bool {
        place
            .strip_prefix(self.path)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    pub fn authorization(&self, secret: &Value) -> Result<Zeroizing<Vec<u8>>, String> {
        let value = secret.bytes();
        if !value.iter().all(u8::is_ascii_graphic) {
            return Err("The password has characters that a header cannot carry.".into());
        }
        let (kind, rest) = match self.user {
            None => (&b"Bearer "[..], Zeroizing::new(value.to_vec())),
            Some(user) => (
                &b"Basic "[..],
                Zeroizing::new(basic(user, value).as_bytes().to_vec()),
            ),
        };
        Ok(Zeroizing::new([kind, &rest].concat()))
    }

    /// Everything that must not come back in an answer.
    pub fn needles(&self, secret: &Value) -> Vec<Zeroizing<Vec<u8>>> {
        let mut needles = vec![Zeroizing::new(secret.bytes().to_vec())];
        if let Some(user) = self.user {
            let text = basic(user, secret.bytes());
            needles.push(Zeroizing::new(
                text.trim_end_matches('=').as_bytes().to_vec(),
            ));
        }
        needles
    }
}

fn basic(user: &str, value: &[u8]) -> Zeroizing<String> {
    let pair = Zeroizing::new([user.as_bytes(), b":", value].concat());
    Zeroizing::new(STANDARD.encode(&*pair))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(pairs: &[(&str, &str)]) -> Settings {
        pairs
            .iter()
            .map(|(a, b)| ((*a).into(), (*b).into()))
            .collect()
    }

    #[test]
    fn a_path_ends_at_a_slash() {
        let settings = settings(&[("host", "tickets.example"), ("path", "/rest/api/")]);
        let target = Target::new(&settings).unwrap();
        assert!(target.holds("/rest/api") && target.holds("/rest/api/1"));
        assert!(!target.holds("/rest/apis") && !target.holds("/rest") && !target.holds("/"));
    }

    #[test]
    fn unclear_targets_are_refused() {
        for (name, value) in [
            ("host", "https://a.example"),
            ("host", "a.example/x"),
            ("host", "user@a.example"),
            ("port", "0"),
            ("port", "99999"),
            ("path", "rest"),
            ("path", "/a/../b"),
            ("path", "/a%2f"),
            ("auth", "basic"),
            ("auth", "basic:"),
            ("auth", "digest"),
            ("redirect", "yes"),
        ] {
            let mut all = settings(&[("host", "a.example")]);
            all.insert(name.into(), value.into());
            assert!(Target::new(&all).is_err(), "{name}={value}");
        }
    }
}
