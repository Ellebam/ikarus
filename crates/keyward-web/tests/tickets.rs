//! A program and an MCP server reach an invented ticket service through the keeper.
#![cfg(target_os = "macos")]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use keyward_testkit::api::{Keeper, example, until};
use serde_json::{Value, json};

const PROGRAM: &str = env!("CARGO_BIN_EXE_keyward-web");
const SECRET: &str = "invented-ticket-token-4711";

struct Place {
    keeper: Keeper,
    server: Child,
    port: String,
    ca: String,
}

fn beside(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(name)
}

/// A certificate authority and a server certificate that live as long as the test.
fn certificates(folder: &Path) {
    let script = "
        set -e
        openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -days 2 -subj '/CN=test ca' 2>&1
        openssl req -newkey rsa:2048 -nodes -keyout server.key -out server.csr -subj '/CN=localhost' 2>&1
        printf 'subjectAltName=DNS:localhost\\nbasicConstraints=CA:FALSE\\n' > server.ext
        openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 2 -extfile server.ext -out server.crt 2>&1
        cat server.key server.crt > server.pem";
    let output = Command::new("/bin/sh")
        .args(["-c", script])
        .current_dir(folder)
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

impl Place {
    fn new() -> Self {
        let keeper = Keeper::start(&example(PROGRAM, "web_keeper"), &[("web", PROGRAM.into())]);
        let folder = &keeper.folder;
        certificates(folder);
        let server = Command::new("python3")
            .arg("-I")
            .arg(beside("tickets.py"))
            .args([
                folder.join("server.pem"),
                folder.join("seen"),
                SECRET.into(),
                folder.join("port"),
            ])
            .stdin(Stdio::null())
            .spawn()
            .unwrap();
        let port = until("the ticket service", || {
            fs::read_to_string(folder.join("port"))
                .ok()
                .filter(|text| text.ends_with('\n'))
        });
        let ca = format!("ca={}", fs::read_to_string(folder.join("ca.pem")).unwrap());
        keeper.add("tickets", "work", SECRET);
        good(keeper.root(&["level", "work", "free"]));
        Self {
            server,
            port: format!("port={}", port.trim()),
            ca,
            keeper,
        }
    }

    fn allow(&self, more: &[&str]) {
        let words = [
            "allow",
            "tickets",
            "web",
            "host=localhost",
            "path=/rest/api",
            &self.port,
            &self.ca,
        ];
        good(self.keeper.root(&[&words[..], more].concat()));
    }

    /// Run a shell script that knows $URL and $TOKEN.
    fn open(&self, script: &str) -> String {
        let (_, text) = self.keeper.agent(&[
            "open",
            "tickets",
            "--env",
            "URL={url}",
            "--env",
            "TOKEN={token}",
            "--",
            "/bin/sh",
            "-c",
            script,
        ]);
        assert!(!text.contains(SECRET), "the password came back");
        text
    }

    /// The status and the text for one request with curl.
    fn curl(&self, words: &str, path: &str) -> String {
        self.open(&format!(
            "curl -q -s -m 20 --path-as-is -w ' %{{http_code}}' -H \"Authorization: Bearer $TOKEN\" {words} \"$URL{path}\""
        ))
    }

    fn seen(&self) -> String {
        fs::read_to_string(self.keeper.folder.join("seen")).unwrap_or_default()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

fn good(result: (bool, String)) -> String {
    assert!(result.0, "{}", result.1);
    result.1
}

#[test]
fn an_mcp_server_works_without_the_password() {
    let place = Place::new();
    place.allow(&[]);
    let start = || {
        let mut child = place
            .keeper
            .command(&[
                "--login",
                "open",
                "tickets",
                "--env",
                "TICKETS_URL={url}",
                "--env",
                "TICKETS_TOKEN={token}",
            ])
            .args(["--", "python3", "-I"])
            .arg(beside("mcp.py"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (mut input, output) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let mut output = BufReader::new(output);
        let mut number = 0;
        let ask = move |method: &str, params: Value| -> Value {
            number += 1;
            let message =
                json!({"jsonrpc": "2.0", "id": number, "method": method, "params": params});
            writeln!(input, "{message}").unwrap();
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            serde_json::from_str::<Value>(&line).unwrap()["result"].clone()
        };
        (child, ask)
    };
    let (mut child, mut ask) = start();
    ask(
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}),
    );
    assert_eq!(
        ask("tools/list", json!({}))["tools"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let read = json!({"name": "get_ticket", "arguments": {"number": "1"}});
    assert!(
        ask("tools/call", read)["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("printer")
    );
    let create = json!({"name": "create_ticket", "arguments": {"title": "New one"}});
    assert_eq!(
        ask("tools/call", create.clone())["isError"],
        true,
        "this use case only reads"
    );
    place.allow(&["--change"]);
    let created = ask("tools/call", create);
    assert!(
        created["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("number"),
        "{created}"
    );
    drop(ask);
    assert!(child.wait().unwrap().success());
    assert!(!place.seen().contains("False"));
    let log = place.keeper.log();
    assert!(log.contains("used tickets web read GET /rest/api/tickets/1"));
    assert!(
        log.contains("used tickets web change POST /rest/api/tickets") && !log.contains(SECRET)
    );
}

#[test]
fn requests_outside_the_use_case_never_reach_the_server() {
    let place = Place::new();
    place.allow(&[]);
    assert!(place.curl("", "/rest/api/tickets/1").ends_with(" 200"));
    let before = place.seen();
    for (words, path, code) in [
        ("", "/", 403),
        ("", "/rest/apis", 403),
        ("", "/rest/api/../admin", 400),
        ("", "/rest/api/%2e%2e/admin", 400),
        ("", "/rest/api//admin", 400),
        ("-X TRACE", "/rest/api/tickets/1", 405),
        ("-X DELETE", "/rest/api/tickets/1", 403),
        ("-d x=1", "/rest/api/tickets", 403),
        ("-X GET -d x=1", "/rest/api/tickets/1", 403),
        (
            "-H 'X-HTTP-Method-Override: DELETE'",
            "/rest/api/tickets/1",
            400,
        ),
        (
            "-H 'Transfer-Encoding: chunked' -d x=1",
            "/rest/api/tickets",
            411,
        ),
        (
            "-H 'Authorization: Bearer other'",
            "/rest/api/tickets/1",
            400,
        ),
    ] {
        let text = place.curl(words, path);
        assert!(
            text.ends_with(&format!(" {code}")),
            "{words} {path}: {text}"
        );
    }
    let alone = place.open("curl -q -s -m 20 -w ' %{http_code}' \"$URL/rest/api/tickets/1\"");
    assert!(alone.ends_with(" 401"), "{alone}");
    let wrong = place
        .open("curl -q -s -m 20 -w ' %{http_code}' -u robot:guess \"$URL/rest/api/tickets/1\"");
    assert!(wrong.ends_with(" 401"), "{wrong}");
    assert_eq!(place.seen(), before);
    // The caller's host and proxy change nothing.
    let text = place.curl("-H 'Host: other.example'", "/rest/api/tickets/1");
    assert!(text.ends_with(" 200"), "{text}");
    assert!(
        place
            .seen()
            .lines()
            .all(|line| line.contains(" localhost:"))
    );
}

#[test]
fn an_answer_with_the_password_is_stopped() {
    let place = Place::new();
    for auth in ["auth=bearer", "auth=basic:robot"] {
        good(place.keeper.root(&["deny", "tickets"]));
        place.allow(&[auth]);
        assert!(
            place.curl("", "/rest/api/tickets/1").ends_with(" 200"),
            "{auth}"
        );
        let part = place.curl("-r 0-6", "/rest/api/echo");
        assert!(part.ends_with(" 502"), "a range must not cut it: {part}");
        for path in ["echo", "echo-header", "echo-gzip"] {
            let text = place.curl("", &format!("/rest/api/{path}"));
            assert!(text.ends_with(" 502"), "{auth} {path}: {text}");
        }
        let text = place.curl("", "/rest/api/echo-pieces");
        assert!(
            text.contains("start") && !text.contains("invented-ticket-token"),
            "{auth}: {text}"
        );
        assert!(!text.contains("cm9ib3Q6aW52ZW50ZWQ"), "{auth}: {text}");
    }
}

#[test]
fn a_redirect_is_not_followed() {
    let place = Place::new();
    place.allow(&[]);
    let away = place.curl("-i", "/rest/api/elsewhere");
    assert!(
        away.contains("302") && away.contains("https://other.example/"),
        "{away}"
    );
    let same = place.curl("-L", "/rest/api/moved");
    assert!(same.contains("printer"), "{same}");
    assert!(
        place
            .seen()
            .lines()
            .all(|line| line.contains(" True localhost:"))
    );
}

#[test]
fn a_server_without_a_trusted_certificate_gets_nothing() {
    let place = Place::new();
    good(
        place
            .keeper
            .root(&["allow", "tickets", "web", "host=localhost", &place.port]),
    );
    assert!(place.curl("", "/rest/api/tickets/1").ends_with(" 502"));
    assert_eq!(place.seen(), "");
}

#[test]
fn a_long_answer_ends_with_the_access() {
    let place = Place::new();
    place.allow(&[]);
    good(place.keeper.root(&["level", "work", "ask"]));
    good(place.keeper.root(&["grant", "work", "free", "3s"]));
    let text = place.curl("", "/rest/api/long");
    let parts = text.matches("part").count();
    assert!((1..100).contains(&parts), "{parts} of 300 parts");
}

#[test]
fn one_address_never_stands_for_two_servers() {
    let place = Place::new();
    place.allow(&[]);
    good(
        place
            .keeper
            .root(&["allow", "tickets", "web", "host=other.example"]),
    );
    assert!(place.curl("", "/rest/api/tickets/1").ends_with(" 409"));
    assert_eq!(place.seen(), "");
}
