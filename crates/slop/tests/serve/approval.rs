//! A change that is too long for the phone, on the board that shows it.
use super::*;
use slop_core::api::{boardwire::ApprovalPage, hex};

const OWN: &str = "https://board.invalid";
const PHONE: &str = "Tailscale-User-Login: operator@example.invalid\r\nX-Forwarded-For: 192.0.2.2";

fn text(size: usize) -> String {
    let row = "<td>&amp; \"new\" row</td>";
    format!(
        "Why: Move the start\nOld: <script>alert(1)</script>\nNew (JSON): \"first\\nsecond\\\\n\\u202e {}\"\nDirectory: /work/demo",
        row.replace('"', "\\\"").repeat(size / row.len())
    )
}
fn page(size: usize) -> ApprovalPage {
    ApprovalPage {
        form: "confluence-write --change-page".into(),
        target: "7".into(),
        text: text(size),
        command: hex::sha256("demo"),
    }
}
fn open(b: &Board, page: &ApprovalPage, key: &str) -> Value {
    b.call("approval_open", json!({"page":page,"key":hex::sha256(key)}))
}
fn opened(b: &Board, page: &ApprovalPage, key: &str) -> String {
    let reply = open(b, page, key);
    let id = reply["id"].as_str().unwrap_or_else(|| panic!("{reply}"));
    assert!(hex::is_lower_hex(id, 32));
    assert_eq!(reply["url"], format!("{OWN}/approval/{id}"));
    id.to_owned()
}
fn ask(b: &Board, id: &str, key: &str) -> Value {
    b.call("approval_answer", json!({"id":id,"key":key}))
}
/// One request with exactly these headers behind the name of the board.
fn send(b: &Board, method: &str, id: &str, headers: &str, form: &str) -> (u16, String, String) {
    let socket = UnixStream::connect(b.home.join("run/web.sock")).unwrap();
    socket.set_read_timeout(Some(HANG)).unwrap();
    // Without more headers, a line break at the end would close the head too early.
    let headers = format!("Host: {HOST}\r\n{headers}");
    let path = format!("/approval/{id}");
    http(socket, method, &path, headers.trim_end(), form)
}
fn read(b: &Board, id: &str) -> (u16, String, String) {
    send(b, "GET", id, PHONE, "")
}
fn press(b: &Board, id: &str, token: &str, answer: &str) -> u16 {
    let headers = format!("{PHONE}\r\nOrigin: {OWN}");
    send(b, "POST", id, &headers, &form(token, answer)).0
}
fn form(token: &str, answer: &str) -> String {
    format!("token={token}&answer={answer}")
}
fn token(html: &str) -> &str {
    let (_, rest) = html.split_once("name=\"token\" value=\"").unwrap();
    rest.split_once('"').unwrap().0
}
fn plain(html: &str) -> String {
    let html = html.replace("&lt;", "<").replace("&gt;", ">");
    html.replace("&quot;", "\"").replace("&amp;", "&")
}

#[test]
fn a_long_change_is_answered_once_and_only_on_the_phone() {
    let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
    let home = &sandbox.home().canonicalize().unwrap();
    setup(home, home.metadata().unwrap().uid());
    devices(home);
    let mut server = remote(&sandbox, home);
    let b = Board { home, port: None };

    // The whole text is there, as text. A marked line break starts a new line, a marked backslash does not.
    let long = page(20_000);
    let id = opened(&b, &long, "one");
    let (code, head, html) = read(&b, &id);
    assert_eq!(code, 200, "{html}");
    assert!(!html.contains("<script") && html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    let shown = plain(&html).replace("\\n\n", "\\n");
    assert!(plain(&html).contains("\"first\\n\nsecond\\\\n\\u202e "));
    for line in long.text.lines() {
        let line = line.split_once(": ").unwrap();
        assert!(shown.contains(&format!("<h2>{}</h2><pre>{}</pre>", line.0, line.1)));
    }
    for rule in [
        "default-src 'none'",
        "form-action 'self'",
        "frame-ancestors 'none'",
        "x-frame-options: deny",
        "cache-control: no-store",
        "referrer-policy: same-origin",
    ] {
        assert!(head.contains(rule), "{rule}: {head}");
    }
    assert!(!head.contains("access-control-allow-origin"));

    // The address alone shows nothing, and neither does another device, the Mac or the public internet.
    let mac = "X-Forwarded-For: 192.0.2.1";
    let form = form(token(&html), "yes");
    for who in [
        String::new(),
        LOGIN.to_owned(),
        mac.to_owned(),
        format!("{LOGIN}\r\n{mac}"),
        format!("{LOGIN}\r\nX-Forwarded-For: 192.0.2.3"),
        "X-Forwarded-For: 192.0.2.2".to_owned(),
        "Tailscale-User-Login: other@example.invalid\r\nX-Forwarded-For: 192.0.2.2".to_owned(),
        format!("{PHONE}\r\nTailscale-Funnel-Request: 1"),
    ] {
        let (code, _, body) = send(&b, "GET", &id, &who, "");
        assert_eq!((code, body.contains("Move")), (403, false), "{who}");
        let headers = format!("{who}\r\nOrigin: {OWN}");
        let headers = headers.trim_start();
        assert_eq!(send(&b, "POST", &id, headers, &form).0, 403, "{who}");
    }
    // Only a press on the page itself is an answer.
    for origin in ["", "\r\nOrigin: null", "\r\nOrigin: https://viewer.invalid"] {
        let headers = format!("{PHONE}{origin}");
        assert_eq!(send(&b, "POST", &id, &headers, &form).0, 403, "{origin}");
    }
    let foreign = format!("{PHONE}\r\nOrigin: {VIEWER}");
    assert_eq!(send(&b, "GET", &id, &foreign, "").0, 403);
    assert_eq!(
        send(&b, "GET", &format!("{id}?answer=yes"), PHONE, "").0,
        404
    );
    assert_eq!(ask(&b, &id, "one")["approved"], Value::Null);

    // Two pages wait at once. The value of one page is no answer on the other.
    let other = opened(&b, &page(10), "two");
    let theirs = read(&b, &other).2;
    assert_eq!(press(&b, &id, token(&theirs), "yes"), 400);
    assert_eq!(press(&b, &id, token(&html), "maybe"), 400);
    for (page, key) in [
        (&id, "two"),
        (&other, "one"),
        (&id, ""),
        (&"0".repeat(32), "one"),
    ] {
        assert!(ask(&b, page, key)["error"].is_string(), "{key}");
        let close = b.call("approval_close", json!({"id":page,"key":key}));
        assert!(close["error"].is_string(), "{key}");
    }

    // The Star Map lists both without their text, on the phone alone.
    let listed = |who: &str| {
        let (code, body) = b.remote("/api/questions", "", HOST, VIEWER, who);
        assert_eq!(code, 200);
        serde_json::from_str::<Value>(&body).unwrap()["approvals"].clone()
    };
    assert_eq!(listed(mac), Value::Null);
    let lines = listed(PHONE);
    assert_eq!(lines.as_array().unwrap().len(), 2);
    assert!(lines[0]["posted"].is_u64());
    assert_eq!(
        (&lines[0]["id"], &lines[0]["form"], &lines[0]["target"]),
        (&json!(id), &json!(long.form), &json!("7"))
    );
    assert!(!lines.to_string().contains("Move"));

    // The first answer stays. The text is gone with it, and the answer goes out once.
    assert_eq!(press(&b, &id, token(&html), "yes"), 200);
    for answer in ["yes", "no"] {
        assert_eq!(press(&b, &id, token(&html), answer), 404);
    }
    assert_eq!(read(&b, &id).0, 404);
    assert_eq!(listed(PHONE).as_array().unwrap().len(), 1);
    let answer = json!({"digest":long.digest(),"approved":true});
    assert_eq!(ask(&b, &id, "one"), answer);
    assert!(ask(&b, &id, "one")["error"].is_string());
    assert_eq!(press(&b, &other, token(&theirs), "no"), 200);
    assert_eq!(ask(&b, &other, "two")["approved"], false);

    // A page has a limit, and so has the number of open pages.
    let room = ApprovalPage::LIMIT - page(0).bytes().len();
    let mut full = page(0);
    full.text.push_str(&"a".repeat(room));
    let last = opened(&b, &full, "full");
    full.text.push('a');
    assert!(open(&b, &full, "full")["error"].is_string());
    // A form or target is one short line, and the key is a hash.
    let odd = |form: &str, target: &str| ApprovalPage {
        form: form.into(),
        target: target.into(),
        ..page(0)
    };
    let name = "a".repeat(1024);
    for (form, target) in [
        (&*format!("{name}a"), "7"),
        ("one\ntwo", "7"),
        ("one", &*format!("{name}a")),
        ("one", "7\n8"),
    ] {
        assert!(open(&b, &odd(form, target), "odd")["error"].is_string());
    }
    let plain_key = b.call("approval_open", json!({"page":page(0),"key":"plain"}));
    assert!(plain_key["error"].is_string());
    let longest = opened(&b, &odd(&name, &name), "longest");
    let closed = b.call("approval_close", json!({"id":longest,"key":"longest"}));
    assert_eq!(closed, json!({"closed":longest}));
    for i in 1..16 {
        opened(&b, &page(0), &format!("page {i}"));
    }
    assert!(open(&b, &page(0), "one more")["error"].is_string());
    let closed = b.call("approval_close", json!({"id":last,"key":"full"}));
    assert_eq!(closed, json!({"closed":last}));
    assert_eq!(read(&b, &last).0, 404);

    // A restart between the showing and the answer loses the page, and nothing of it was stored.
    let id = opened(&b, &long, "again");
    let html = read(&b, &id).2;
    server.0.kill().unwrap();
    server.0.wait().unwrap();
    for file in fs::read_dir(home.join("state")).unwrap() {
        let bytes = fs::read(file.unwrap().path()).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("Move the start"));
    }
    server = remote(&sandbox, home);
    assert_eq!(read(&b, &id).0, 404);
    assert_eq!(press(&b, &id, token(&html), "yes"), 404);
    assert!(ask(&b, &id, "again")["error"].is_string());
    drop(server);
}

#[test]
fn a_board_without_a_pinned_phone_shows_no_change() {
    for phone in [Value::Null, json!(""), json!("test-mac")] {
        let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
        let home = &sandbox.home().canonicalize().unwrap();
        setup(home, home.metadata().unwrap().uid());
        let path = home.join("config/board.json");
        let mut config: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        config["operator_phone_device_id"] = phone;
        save(&path, &config).unwrap();
        let _server = remote(&sandbox, home);
        let b = Board { home, port: None };
        assert!(open(&b, &page(0), "one")["error"].is_string());
    }
}
