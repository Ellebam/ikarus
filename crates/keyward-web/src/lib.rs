//! Passes requests of a local program to one web service and adds the password on the way.

mod request;
mod scan;
mod target;

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use keyward_plugin::{Allowed, Description, Keeper, Plugin, Settings, Value, Want};
use ureq::config::AutoHeaderValue;
use ureq::http;
use ureq::tls::{Certificate, RootCerts, TlsConfig};

use request::{Refusal, Request, read};
use scan::Scan;
use target::Target;

const CONNECT_TIME: Duration = Duration::from_secs(30);
const HEAD_TIME: Duration = Duration::from_secs(10);

pub struct Web;

impl Plugin for Web {
    fn describe() -> Description {
        let programs = ["curl", "http", "mcp-atlassian", "wget", "xh"];
        Description {
            socket: false,
            network: true,
            programs: programs.map(|name| (name.to_string(), Vec::new())).into(),
        }
    }

    fn check(settings: Settings, secret: &Value) -> Result<Settings, String> {
        let target = Target::new(&settings)?;
        target.authorization(secret)?;
        if secret.bytes().len() < 8 {
            return Err("The password is too short to look for it in answers.".into());
        }
        if let Some(ca) = target.ca {
            Certificate::from_pem(ca.as_bytes())
                .map_err(|_| "The setting ca is no certificate in PEM form.")?;
        }
        Ok(settings)
    }

    fn connect(
        uses: Vec<Allowed>,
        token: Option<String>,
        mut client: UnixStream,
        keeper: &mut Keeper,
    ) -> io::Result<()> {
        client.set_read_timeout(Some(HEAD_TIME))?;
        let request = match read(&mut client)? {
            Some(Ok(request)) => request,
            Some(Err(refusal)) => {
                keeper.refuse(refusal.1)?;
                return answer(&mut client, &refusal);
            }
            None => return Ok(()),
        };
        let result = serve(&uses, token.as_deref(), &request, &mut client, keeper)?;
        if let Err(refusal) = result {
            answer(&mut client, &refusal)?;
        }
        client.shutdown(Shutdown::Both)
    }
}

type Outcome = io::Result<Result<(), Refusal>>;

fn serve(
    uses: &[Allowed],
    token: Option<&str>,
    request: &Request,
    client: &mut UnixStream,
    keeper: &mut Keeper,
) -> Outcome {
    let given = request.authorization.as_deref().unwrap_or_default();
    if !token.is_some_and(|token| knows(given, token)) {
        keeper.refuse("a web request without the one-time password")?;
        return Ok(Err(Refusal(
            401,
            "the one-time password of this start is missing",
        )));
    }
    // One local address stands for one server, so a request can never land at another one by accident.
    let mut servers: Vec<_> = uses
        .iter()
        .filter_map(|used| Some(Target::new(&used.settings).ok()?.server))
        .collect();
    servers.dedup();
    if servers.len() != 1 {
        keeper.refuse("the use cases name several servers")?;
        return Ok(Err(Refusal(409, "store the password once for each server")));
    }
    let number = match request.choose(uses) {
        Ok(number) => number,
        Err(text) => {
            keeper.refuse(text)?;
            return Ok(Err(Refusal(403, text)));
        }
    };
    let target = Target::new(&uses[number].settings).map_err(io::Error::other)?;
    let text = format!("{} {}", request.method, request.place());
    let want = Want {
        number: Some(number),
        change: request.changes(),
        text,
    };
    let Ok(secret) = keeper.ask(&want)? else {
        return Ok(Err(Refusal(403, "the keeper did not allow this")));
    };
    // From here on the program only waits. When it leaves, nobody needs the answer any more.
    let mut gone = client.try_clone()?;
    gone.set_read_timeout(None)?;
    std::thread::spawn(move || {
        let _ = gone.read(&mut [0]);
        std::process::exit(0);
    });
    let Ok(response) = send(&target, request, &secret) else {
        return Ok(Err(Refusal(
            502,
            "the server did not answer over a trusted connection",
        )));
    };
    pass(
        &target,
        response,
        Scan::new(target.needles(&secret)),
        client,
    )
}

/// Programs send the one-time password as a token or as the password of any user.
fn knows(authorization: &[u8], token: &str) -> bool {
    let Some((kind, rest)) = std::str::from_utf8(authorization)
        .ok()
        .and_then(|text| text.split_once(' '))
    else {
        return false;
    };
    let given = match kind.to_ascii_lowercase().as_str() {
        "bearer" => rest.trim().as_bytes().to_vec(),
        "basic" => STANDARD
            .decode(rest.trim())
            .ok()
            .and_then(|pair| pair.splitn(2, |b| *b == b':').nth(1).map(<[u8]>::to_vec))
            .unwrap_or_default(),
        _ => return false,
    };
    aws_lc_rs::constant_time::verify_slices_are_equal(&given, token.as_bytes()).is_ok()
}

fn send(
    target: &Target<'_>,
    request: &Request,
    secret: &Value,
) -> Result<http::Response<ureq::Body>, ureq::Error> {
    let roots = match target.ca {
        Some(ca) => RootCerts::new_with_certs(&[Certificate::from_pem(ca.as_bytes())?]),
        None => RootCerts::WebPki,
    };
    let agent = ureq::Agent::config_builder()
        .https_only(true)
        .proxy(None)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .user_agent(AutoHeaderValue::None)
        .accept(AutoHeaderValue::None)
        .accept_encoding(AutoHeaderValue::None)
        .timeout_connect(Some(CONNECT_TIME))
        .tls_config(TlsConfig::builder().root_certs(roots).build())
        .build()
        .new_agent();
    let mut authorization = target
        .authorization(secret)
        .ok()
        .and_then(|bytes| http::HeaderValue::from_bytes(&bytes).ok())
        .ok_or(ureq::Error::BadUri("authorization".into()))?;
    authorization.set_sensitive(true);
    let mut out = http::Request::builder()
        .method(request.method.as_str())
        .uri(format!("https://{}{}", target.server, request.path))
        .header(http::header::AUTHORIZATION, authorization)
        // Compressed text could hide the password.
        .header(http::header::ACCEPT_ENCODING, "identity");
    for (name, value) in &request.headers {
        out = out.header(name, value.as_slice());
    }
    if request.changes() {
        agent.run(out.body(request.body.as_slice())?)
    } else {
        agent.run(out.body(())?)
    }
}

/// Give the answer to the program, unless the password is in it.
fn pass(
    target: &Target<'_>,
    response: http::Response<ureq::Body>,
    mut scan: Scan,
    client: &mut UnixStream,
) -> Outcome {
    const LEAK: Refusal = Refusal(
        502,
        "the server sent the password back, so the answer was stopped",
    );
    let (parts, mut body) = response.into_parts();
    let mut head = format!("HTTP/1.1 {}\r\n", parts.status.as_u16()).into_bytes();
    for (name, value) in &parts.headers {
        let mut value = value.as_bytes();
        match name.as_str() {
            "connection" | "keep-alive" | "trailer" | "transfer-encoding" | "upgrade" => continue,
            "content-encoding" if value != b"identity" => {
                return Ok(Err(Refusal(502, "the server compressed its answer")));
            }
            // The same server stays behind the local address. Nobody follows here.
            "location" => {
                let own = format!("https://{}", target.server);
                if let Some(rest) = value
                    .strip_prefix(own.as_bytes())
                    .filter(|r| r.starts_with(b"/"))
                {
                    value = rest;
                }
            }
            _ => {}
        }
        for part in [name.as_str().as_bytes(), b": ", value, b"\r\n"] {
            head.extend(part);
        }
    }
    if scan.found(&head) {
        return Ok(Err(LEAK));
    }
    head.extend(b"Connection: close\r\n\r\n");
    let mut reader = body.as_reader();
    let mut part = [0; 16 * 1024];
    // Look at the first part before anything leaves, so that a short answer can still become an error.
    loop {
        let count = reader.read(&mut part)?;
        if count == 0 {
            head.extend(scan.finish());
            client.write_all(&head)?;
            return Ok(Ok(()));
        }
        let Some(text) = scan.pass(&part[..count]) else {
            // After the first part the only way to say no is to end the connection.
            let started = head.is_empty();
            return if started {
                Err(io::Error::other(LEAK.1))
            } else {
                Ok(Err(LEAK))
            };
        };
        head.extend(text);
        client.write_all(&std::mem::take(&mut head))?;
    }
}

fn answer(client: &mut UnixStream, refusal: &Refusal) -> io::Result<()> {
    let text = format!("keyward: {}\n", refusal.1);
    let headers: BTreeMap<_, _> = [
        ("Connection", "close".to_string()),
        ("Content-Length", text.len().to_string()),
        ("Content-Type", "text/plain".into()),
    ]
    .into();
    let mut out = format!("HTTP/1.1 {}\r\n", refusal.0);
    for (name, value) in headers {
        out += &format!("{name}: {value}\r\n");
    }
    client.write_all(format!("{out}\r\n{text}").as_bytes())
}
