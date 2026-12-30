//! Reads one request of the local program and refuses everything unusual.

use std::io::{self, Read};

use keyward_plugin::Allowed;

use crate::target::Target;

const MAX_HEAD: usize = 64 * 1024;
const MAX_BODY: usize = 32 * 1024 * 1024;
const MAX_HEADERS: usize = 100;

/// They belong to one connection or are set by the plugin itself. With a range, a program could
/// fetch an answer in pieces that are too short to find the password in.
const DROPPED: [&str; 15] = [
    "accept-encoding",
    "authorization",
    "connection",
    "content-length",
    "expect",
    "host",
    "if-range",
    "keep-alive",
    "proxy-authorization",
    "proxy-connection",
    "range",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// They make some servers do something else than the request line says.
const REFUSED: [&str; 7] = [
    "forwarded",
    "x-http-method",
    "x-http-method-override",
    "x-method-override",
    "x-original-method",
    "x-original-url",
    "x-rewrite-url",
];

/// An answer for the program without asking the server.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal(pub u16, pub &'static str);

#[derive(Debug)]
pub struct Request {
    pub method: String,
    /// The path with its query.
    pub path: String,
    pub headers: Vec<(String, Vec<u8>)>,
    pub authorization: Option<Vec<u8>>,
    pub body: Vec<u8>,
}

impl Request {
    /// A reading request with a body is unusual, and servers may do anything with it.
    pub fn changes(&self) -> bool {
        !matches!(self.method.as_str(), "GET" | "HEAD" | "OPTIONS") || !self.body.is_empty()
    }

    /// The path without its query, which can hold private words.
    pub fn place(&self) -> &str {
        self.path.split('?').next().unwrap_or_default()
    }

    /// The use case that allows this request. The error says whether at least reading fits.
    pub fn choose(&self, uses: &[Allowed]) -> Result<usize, &'static str> {
        let inside =
            |used: &&Allowed| Target::new(&used.settings).is_ok_and(|t| t.holds(self.place()));
        if !uses.iter().any(|used| inside(&used)) {
            return Err("no use case allows this path");
        }
        uses.iter()
            .position(|used| inside(&used) && (used.change || !self.changes()))
            .ok_or("this use case only reads")
    }
}

/// Ok(None) means that the program closed the connection without a request.
pub fn read(client: &mut impl Read) -> io::Result<Option<Result<Request, Refusal>>> {
    let mut bytes = Vec::new();
    let mut part = [0; 8 * 1024];
    let end = loop {
        let count = client.read(&mut part)?;
        if count == 0 {
            return Ok(None);
        }
        bytes.extend(&part[..count]);
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            break end + 4;
        }
        if bytes.len() > MAX_HEAD {
            return Ok(Some(Err(Refusal(431, "the request has too long headers"))));
        }
    };
    let mut body = bytes.split_off(end);
    let (mut request, length) = match parse(&bytes) {
        Ok(parsed) => parsed,
        Err(refusal) => return Ok(Some(Err(refusal))),
    };
    if body.len() > length {
        return Ok(Some(Err(Refusal(400, "more bytes follow the request"))));
    }
    let missing = length - body.len();
    client.take(missing as u64).read_to_end(&mut body)?;
    if body.len() != length {
        return Ok(None);
    }
    request.body = body;
    Ok(Some(Ok(request)))
}

fn parse(head: &[u8]) -> Result<(Request, usize), Refusal> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut parsed = httparse::Request::new(&mut headers);
    if !parsed.parse(head).is_ok_and(|status| status.is_complete()) {
        return Err(Refusal(400, "this is no HTTP request"));
    }
    let method = parsed.method.unwrap_or_default();
    if !["GET", "HEAD", "OPTIONS", "POST", "PUT", "PATCH", "DELETE"].contains(&method) {
        return Err(Refusal(405, "this method is not possible"));
    }
    let path = parsed.path.unwrap_or_default();
    check_path(path)?;
    let mut request = Request {
        method: method.into(),
        path: path.into(),
        headers: Vec::new(),
        authorization: None,
        body: Vec::new(),
    };
    let mut length = None;
    let mut own = Vec::new();
    for header in parsed.headers.iter() {
        let name = header.name.to_ascii_lowercase();
        // Some servers read an underscore as a dash, so it could hide another header.
        if name.contains('_') {
            return Err(Refusal(400, "a header has an underscore in its name"));
        }
        if REFUSED.contains(&name.as_str()) || name.starts_with("x-forwarded-") {
            return Err(Refusal(400, "a header would change the method or the path"));
        }
        match name.as_str() {
            "transfer-encoding" => {
                return Err(Refusal(411, "the request needs a Content-Length"));
            }
            "content-length" => {
                let text = std::str::from_utf8(header.value).unwrap_or_default();
                let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
                let number = text
                    .parse::<usize>()
                    .ok()
                    .filter(|_| digits && length.is_none());
                length = Some(number.ok_or(Refusal(400, "the length is wrong or there twice"))?);
            }
            "authorization" => {
                if request.authorization.replace(header.value.into()).is_some() {
                    return Err(Refusal(400, "the authorization is there twice"));
                }
            }
            "connection" => {
                let text = String::from_utf8_lossy(header.value).to_ascii_lowercase();
                own.extend(text.split(',').map(|name| name.trim().to_string()));
            }
            _ => {}
        }
        if !DROPPED.contains(&name.as_str()) {
            request.headers.push((name, header.value.into()));
        }
    }
    request.headers.retain(|(name, _)| !own.contains(name));
    let length = length.unwrap_or(0);
    if length > MAX_BODY {
        return Err(Refusal(413, "the request is longer than 32 MiB"));
    }
    Ok((request, length))
}

/// Servers read unusual paths in different ways, so only plain ones pass.
fn check_path(path: &str) -> Result<(), Refusal> {
    let place = path.split('?').next().unwrap_or_default();
    let lower = place.to_ascii_lowercase();
    let odd = ["//", "\\", ";", "%2e", "%2f", "%5c", "%3b", "%25", "%00"];
    let good = place.starts_with('/')
        && path.bytes().all(|b| b.is_ascii_graphic() && b != b'#')
        && !odd.iter().any(|odd| lower.contains(odd))
        && !place.split('/').any(|part| part == "." || part == "..");
    if good {
        Ok(())
    } else {
        Err(Refusal(400, "the path has an unusual form"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Result<Request, Refusal> {
        read(&mut text.as_bytes()).unwrap().unwrap()
    }

    #[test]
    fn a_path_that_servers_read_differently_is_refused() {
        for path in [
            "/a/../b",
            "/a/./b",
            "//b",
            "/a//b",
            "/a/%2e%2E/b",
            "/a%2fb",
            "/a\\b",
            "/a%5Cb",
            "/a/..;/b",
            "/a%252fb",
            "http://other.example/a",
            "*",
            "/a#b",
        ] {
            let result = parsed(&format!("GET {path} HTTP/1.1\r\n\r\n"));
            assert_eq!(result.unwrap_err().0, 400, "{path}");
        }
        assert_eq!(
            parsed("GET /a/b?x=../y HTTP/1.1\r\n\r\n").unwrap().place(),
            "/a/b"
        );
    }

    #[test]
    fn a_request_that_means_two_things_is_refused() {
        for (text, code) in [
            (
                "POST /a HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 1\r\n\r\nx",
                400,
            ),
            ("POST /a HTTP/1.1\r\nContent-Length: +1\r\n\r\nx", 400),
            (
                "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
                411,
            ),
            ("GET /a HTTP/1.1\r\n\r\nGET /b HTTP/1.1\r\n\r\n", 400),
            (
                "GET /a HTTP/1.1\r\nX_HTTP-Method_Override: DELETE\r\n\r\n",
                400,
            ),
            ("GET /a HTTP/1.1\r\nX-Original-URL: /b\r\n\r\n", 400),
            ("GET /a HTTP/1.1\r\nX-Forwarded-Host: b\r\n\r\n", 400),
            ("GET /a HTTP/1.1\r\nForwarded: host=b\r\n\r\n", 400),
            ("GET /a HTTP/1.1\r\nTransfer_Encoding: chunked\r\n\r\n", 400),
            (
                "GET /a HTTP/1.1\r\nAuthorization:\r\nAuthorization: Bearer x\r\n\r\n",
                400,
            ),
            ("TRACE /a HTTP/1.1\r\n\r\n", 405),
            ("CONNECT other.example:443 HTTP/1.1\r\n\r\n", 405),
        ] {
            assert_eq!(parsed(text).unwrap_err().0, code, "{text}");
        }
    }

    #[test]
    fn headers_of_the_connection_stay_behind() {
        let text = "GET /a HTTP/1.1\r\nHost: x\r\nConnection: close, X-Own\r\nX-Own: 1\r\nRange: bytes=0-6\r\nIf-Range: x\r\nAccept: a/b\r\n\r\n";
        let request = parsed(text).unwrap();
        assert_eq!(request.headers, [("accept".to_string(), b"a/b".to_vec())]);
    }

    #[test]
    fn a_request_has_a_largest_size() {
        let post = |length: usize| {
            let head = format!("POST /a HTTP/1.1\r\nContent-Length: {length}\r\n\r\n");
            read(&mut head.as_bytes().chain(io::repeat(b'x').take(length as u64)))
        };
        let largest = 33_554_432;
        assert_eq!(post(largest).unwrap().unwrap().unwrap().body.len(), largest);
        assert_eq!(post(largest + 1).unwrap().unwrap().unwrap_err().0, 413);
        let get = |length: usize| {
            let start = "GET /a HTTP/1.1\r\nX: ";
            let text = format!("{start}{}", "x".repeat(length - start.len()));
            // The end comes after a pause, so the length counts without it.
            let mut whole = text.as_bytes().chain(&b"\r\n\r\n"[..]);
            read(&mut whole)
                .unwrap()
                .unwrap()
                .map(drop)
                .map_err(|e| e.0)
        };
        assert_eq!(get(65_536), Ok(()));
        assert_eq!(get(65_537), Err(431));
    }

    #[test]
    fn the_use_case_must_fit_the_path_and_the_change() {
        let used = |path: &str, change| Allowed {
            settings: [("host", "a.example"), ("path", path)]
                .map(|(a, b)| (a.into(), b.into()))
                .into(),
            change,
        };
        let uses = [used("/write", true), used("/read", false)];
        let get = |text: &str| parsed(text).unwrap().choose(&uses);
        assert_eq!(get("GET /read HTTP/1.1\r\n\r\n"), Ok(1));
        assert_eq!(get("DELETE /write HTTP/1.1\r\n\r\n"), Ok(0));
        for text in [
            "DELETE /read HTTP/1.1\r\n\r\n",
            "GET /read HTTP/1.1\r\nContent-Length: 1\r\n\r\nx",
            "GET /other HTTP/1.1\r\n\r\n",
        ] {
            assert!(get(text).is_err(), "{text}");
        }
    }
}
