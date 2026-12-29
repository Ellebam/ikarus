use super::*;
fn args() -> Vec<String> {
    [
        "--update-page",
        "1,2,3",
        "--body",
        "demo",
        "--if-version",
        "1,1,1",
    ]
    .map(String::from)
    .to_vec()
}
#[test]
fn stale_last_target_stops_every_write() {
    let result = apply("confluence-write", &args(), |method, path, _| {
        assert_eq!(method, "GET");
        let id = path.split('?').next().unwrap().rsplit('/').next().unwrap();
        Ok(json!({"id":id,"version":{"number":if id=="3"{2}else{1}},"title":"demo"}))
    });
    assert_eq!(result, Err("CONTENT_CHANGED"));
}
#[test]
fn second_failure_and_lost_response_are_not_retried() {
    for fail in [1, 2, 4] {
        let mut writes = 0;
        let mut reads = 0;
        let result = apply("confluence-write", &args(), |method, path, _| {
            let id = path.split('?').next().unwrap().rsplit('/').next().unwrap();
            if method == "GET" {
                reads += 1;
                return Ok(json!({"id":id,"version":{"number":1},"title":"demo"}));
            }
            assert_eq!(reads, 3);
            writes += 1;
            if writes == fail {
                return Err("NETWORK_OR_TLS_FAILED");
            }
            Ok(json!({"id":id,"version":{"number":2}}))
        })
        .unwrap();
        assert_eq!(writes, fail.min(3));
        let code = i32::from(fail <= 3);
        assert!(checked("confluence-write", &args(), Some(code), result.clone()).is_ok());
        assert!(checked("confluence-write", &args(), Some(1 - code), result.clone()).is_err());
        assert_eq!(result["written"].as_array().unwrap().len(), fail - 1);
        assert_eq!(
            result["result"],
            if fail == 4 {
                "CONFLUENCE_WRITE_PASS"
            } else {
                "WRITE_INCOMPLETE"
            }
        );
        if fail > 1 {
            assert_eq!(result["written"][0]["version"], 2);
            assert_eq!(
                result["written"][0]["payload_sha256"]
                    .as_str()
                    .unwrap()
                    .len(),
                64
            );
        }
    }
}

#[test]
fn invalid_or_cancelled_requests_cannot_start() {
    for (i, bad) in [(0, "--delete"), (1, "1,1,3"), (1, "1,2,3,4"), (5, "1,1")] {
        let mut a = args();
        a[i] = bad.into();
        assert!(apply("confluence-write", &a, |_, _, _| panic!()).is_err());
    }
    let mut a = args();
    a[3] = "x".repeat(LIMIT);
    assert!(apply("confluence-write", &a, |_, _, _| panic!()).is_err());
    let mut calls = 0;
    assert_eq!(
        apply("confluence-write", &args(), |method, _, _| {
            assert_eq!(method, "GET");
            calls += 1;
            Err("CANCELLED")
        }),
        Err("CANCELLED")
    );
    assert_eq!(calls, 1);
}

#[test]
fn jira_transition_keeps_uncertain_version() {
    let a = [
        "--transition",
        "DEMO-7",
        "--to",
        "Done",
        "--if-updated",
        "2026-01-01T00:00:00.000+0000",
    ]
    .map(String::from);
    let mut methods = Vec::new();
    let result = apply("jira-write", &a, |method, path, body| {
        methods.push(method.to_owned());
        match methods.len() {
            1 => Ok(json!({"key":"DEMO-7","fields":{"updated":a[5]}})),
            2 => Ok(json!({"transitions":[{"id":"7","name":"Done"}]})),
            3 => {
                assert_eq!(path, "rest/api/2/issue/DEMO-7/transitions");
                assert_eq!(body.unwrap()["transition"]["id"], "7");
                Ok(Value::Null)
            }
            _ => Err("NETWORK_OR_TLS_FAILED"),
        }
    })
    .unwrap();
    assert_eq!(methods, ["GET", "GET", "POST", "GET"]);
    assert_eq!(result["written"][0]["version_unconfirmed"], true);
}

#[test]
fn jira_create_preserves_key_when_version_read_fails() {
    let a = ["--create", "DEMO", "--fields", r#"{"summary":"demo"}"#].map(String::from);
    let mut calls = vec![];
    let result = apply("jira-write", &a, |method, path, _| {
        calls.push(method.to_owned());
        match (method, path) {
            ("POST", "rest/api/2/issue") => Ok(json!({"key":"DEMO-9"})),
            ("GET", "rest/api/2/issue/DEMO-9?fields=updated") => Err("NETWORK_OR_TLS_FAILED"),
            _ => panic!(),
        }
    })
    .unwrap();
    let receipt = checked("jira-write", &a, Some(0), result).unwrap();
    assert_eq!(calls, ["POST", "GET"]);
    assert_eq!(receipt["written"][0]["created"], "DEMO-9");
    assert_eq!(receipt["written"][0]["version_unconfirmed"], true);
}

fn change(id: &str, title: &str, changes: &Value) -> Vec<String> {
    let changes = changes.to_string();
    [
        "--change-page",
        id,
        "--title",
        title,
        "--changes",
        &changes,
        "--if-version",
        "4",
    ]
    .map(String::from)
    .to_vec()
}
/// A page of a made-up server, with the bodies that it was sent.
struct Page {
    version: u64,
    body: String,
    sent: Vec<Value>,
}
impl Page {
    fn new(body: &str) -> Self {
        Self {
            version: 4,
            body: body.into(),
            sent: vec![],
        }
    }
    fn answer(&self) -> Value {
        json!({"id":"7","type":"page","title":"Demo","version":{"number":self.version},"body":storage(&self.body)})
    }
    fn send(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        if method == "GET" {
            assert_eq!(path, "rest/api/content/7?expand=version,space,body.storage");
            return Ok(self.answer());
        }
        let body = body.unwrap();
        self.sent.push(body.clone());
        if body["version"]["number"] != self.version + 1 {
            return Err("HTTP_STATUS_REFUSED");
        }
        self.version += 1;
        self.body = body["body"]["storage"]["value"].as_str().unwrap().into();
        Ok(self.answer())
    }
}
const TARGET: &str = concat!(
    r#"<p>We start on Monday, see <a href="https://demo.invalid/a">the list</a>. "#,
    r#"<ac:inline-comment-marker ac:ref="0a1b">Ask the team</ac:inline-comment-marker> first.</p>"#,
);

#[test]
fn a_long_page_changes_in_one_place_and_is_read_back() {
    let filler = "<p>Nothing to see in this line of text.</p>".repeat(370);
    let mut page = Page::new(&format!("{filler}{TARGET}{filler}"));
    assert!((31_000..33_000).contains(&page.body.len()));
    let old = page.body.clone();
    let a = change(
        "7",
        "Demo",
        &json!([{"old":"on Monday","new":"on Tuesday"},{"old":" first.","new":" soon."}]),
    );
    let result = apply("confluence-write", &a, |m, p, b| page.send(m, p, b)).unwrap();
    let receipt = checked("confluence-write", &a, Some(0), result).unwrap();
    assert_eq!(receipt["written"][0]["read_back"], "same");
    assert_eq!(receipt["written"][0]["version"], 5);
    assert_eq!(page.sent.len(), 1);
    assert_eq!(page.sent[0]["title"], "Demo");
    let place = TARGET
        .replace("on Monday", "on Tuesday")
        .replace(" first.", " soon.");
    assert_eq!(page.body, old.replace(TARGET, &place));
}

#[test]
fn a_change_that_does_not_fit_the_page_sends_nothing() {
    let good = json!([{"old":"on Monday","new":"on Tuesday"}]);
    let stops = |a: &[String], page: &mut Page| {
        let answer = page.answer();
        let result = apply("confluence-write", a, |m, p, b| page.send(m, p, b));
        assert!(page.sent.is_empty());
        // The check without a request gives the same reason, and the agent gets to see it.
        assert_eq!(
            dry("confluence-write", a, &answer),
            result.clone().map(|_| ())
        );
        let reason = result.unwrap_err();
        assert_eq!(stop(reason), Some(reason));
        reason
    };
    let mut page = Page::new(TARGET);
    for (title, changes, reason) in [
        ("Other", &good, "TITLE_DIFFERS"),
        (
            "Demo",
            &json!([{"old":"on Friday","new":"x"}]),
            "TEXT_NOT_FOUND",
        ),
        ("Demo", &json!([{"old":"t","new":"x"}]), "TEXT_NOT_UNIQUE"),
        (
            "Demo",
            &json!([{"old":"team</ac:inline-comment-marker>","new":"x"}]),
            "CHANGE_CUTS_MARKUP",
        ),
    ] {
        assert!(
            stops(&change("7", title, changes), &mut page).starts_with(reason),
            "{reason}"
        );
    }
    let a = change("7", "Demo", &good);
    page.version = 5;
    assert_eq!(stops(&a, &mut page), CHANGED);

    // Somebody saves between the last look and the sending. The server refuses the old version.
    let mut page = Page::new(TARGET);
    let result = apply("confluence-write", &a, |m, p, b| {
        if m == "PUT" {
            page.version += 1;
        }
        page.send(m, p, b)
    })
    .unwrap();
    assert_eq!((page.sent.len(), page.body.as_str()), (1, TARGET));
    assert_eq!(result["result"], INCOMPLETE);
    assert!(checked("confluence-write", &a, Some(1), result).is_ok());
    for bad in [
        change("7,8", "Demo", &good),
        change("7", "Demo", &json!([])),
    ] {
        assert!(apply("confluence-write", &bad, |_, _, _| panic!()).is_err());
    }
    // One approval never covers two pages, also with a version for each.
    let mut two = change("7,8", "Demo", &good);
    assert!(validate("confluence-write", &change("7", "Demo", &good)).is_ok());
    *two.last_mut().unwrap() = "4,4".into();
    assert_eq!(validate("confluence-write", &two), Err(INVALID));
}

#[test]
fn a_sent_change_is_never_reported_as_a_failure() {
    let a = change(
        "7",
        "Demo",
        &json!([{"old":"on Monday","new":"on Tuesday"}]),
    );
    for (rewrite, state) in [(true, READ_BACK[1]), (false, READ_BACK[2])] {
        let mut page = Page::new(TARGET);
        let result = apply("confluence-write", &a, |m, p, b| {
            if m == "GET" && !page.sent.is_empty() {
                if !rewrite {
                    return Err("NETWORK_OR_TLS_FAILED");
                }
                page.body = page
                    .body
                    .replace("<p>We", "<p id=\"x\">We")
                    .replace("first", "First");
            }
            page.send(m, p, b)
        })
        .unwrap();
        assert_eq!(page.sent.len(), 1);
        let line = checked("confluence-write", &a, Some(0), result).unwrap()["written"][0].clone();
        assert_eq!(line["read_back"], state);
        if rewrite {
            assert_eq!(
                line["differs"],
                json!([
                    {"sent":"<p>We start on Tuesday, see ","found":"<p id=\"x\">We start on Tuesday, see "},
                    {"sent":"</ac:inline-comment-marker> first.","found":"</ac:inline-comment-marker> First."},
                ])
            );
        }
    }
}

#[test]
fn a_ticket_field_changes_in_one_place() {
    let updated = "2026-01-01T00:00:00.000+0000";
    let changes = r#"[{"in":["h2. Plan"],"old":"on Monday","new":"on Tuesday"}]"#;
    let form = |field| {
        [
            "--change",
            "DEMO-7",
            "--field",
            field,
            "--title",
            "Demo",
            "--changes",
            changes,
            "--if-updated",
            updated,
        ]
        .map(String::from)
    };
    let mut text = Value::from("h2. Plan\r\nWe start on Monday.\r\nh2. Old\r\nIt was on Monday.");
    let mut sent = 0;
    let result = apply("jira-write", &form("description"), |method, path, body| {
        if method == "GET" {
            assert!(path.starts_with("rest/api/2/issue/DEMO-7?fields=updated"));
            let fields = json!({"updated":updated,"summary":"Demo","description":text});
            return Ok(json!({"key":"DEMO-7","fields":fields}));
        }
        sent += 1;
        text = body.unwrap()["fields"]["description"].clone();
        Ok(Value::Null)
    })
    .unwrap();
    assert_eq!(sent, 1);
    assert_eq!(
        text,
        "h2. Plan\r\nWe start on Tuesday.\r\nh2. Old\r\nIt was on Monday."
    );
    let receipt = checked("jira-write", &form("description"), Some(0), result).unwrap();
    assert_eq!(receipt["written"][0]["read_back"], "same");
    assert!(validate("jira-write", &form("summary")).is_err());
    let mut two = form("description");
    two[1] = "DEMO-7,DEMO-8".into();
    two[9] = format!("{updated},{updated}");
    assert_eq!(validate("jira-write", &two), Err(INVALID));
    for (key, now, result) in [
        ("DEMO-7", updated, Ok(())),
        ("DEMO-7", "2026-01-01T00:00:01.000+0000", Err(CHANGED)),
        ("DEMO-7", "2026-01-01T00:00:00.000+0100", Err(CHANGED)),
        ("DEMO-8", updated, Err(RESPONSE)),
    ] {
        let fields = json!({"updated":now,"summary":"Demo","description":"h2. Plan\non Monday"});
        let read = json!({"key":key,"fields":fields});
        assert_eq!(
            dry("jira-write", &form("description"), &read),
            result,
            "{now}"
        );
    }
    let empty =
        json!({"key":"DEMO-7","fields":{"updated":updated,"summary":"Demo","environment":null}});
    assert_eq!(
        dry("jira-write", &form("environment"), &empty),
        Err(NO_TEXT)
    );
}

#[test]
fn a_person_sees_every_part_of_a_change() {
    let a = change(
        "7",
        "Demo",
        &json!([{"in":["<h2>Plan</h2>","two"],"old":"open","new":"done"},{"after":"x","old":"","new":"y"},{"old":"z","new":""}]),
    );
    let (command, lines) = shown("confluence-write", &a).unwrap();
    assert_eq!(
        command.join(" "),
        "ikarus action confluence-write --change-page 7 --if-version 4"
    );
    let lines = lines.iter().map(|(label, text)| format!("{label}={text}"));
    assert_eq!(
        lines.collect::<Vec<_>>(),
        [
            "Title=Demo",
            "1. In=<h2>Plan</h2>",
            "1. In=two",
            "1. Old=open",
            "1. New=done",
            "2. After=x",
            "2. Insert=y",
            "3. Remove=z"
        ]
    );
    let (command, lines) = shown("confluence-write", &args()).unwrap();
    assert!(lines.is_empty() && command[3..] == args());
}

#[test]
fn each_place_that_differs_is_named_once() {
    let line = |n: usize| format!("<p>{n}</p>");
    let text = |range: std::ops::Range<usize>| range.map(line).collect::<String>();
    let place = |sent: &str, found: &str| json!({"sent":sent,"found":found});
    for (sent, found, expected) in [
        (text(0..3), text(0..3), json!([])),
        (text(0..3), text(0..2), json!([place("<p>2</p>", "")])),
        (text(0..2), text(0..3), json!([place("", "<p>2</p>")])),
        (String::new(), text(0..1), json!([place("", "<p>0</p>")])),
        // One element more at the front leaves the rest equal.
        (text(1..90), text(0..90), json!([place("", "<p>0</p>")])),
        (
            "a\nb\nc".into(),
            "a\nx\nc".into(),
            json!([place("\nb", "\nx")]),
        ),
    ] {
        assert_eq!(compare::places(&sent, &found), expected);
    }
    let odd = |n: usize| text(0..n).replace("<p>", "<p class=\"x\">");
    let many = compare::places(&text(0..10), &odd(10));
    assert_eq!(many.as_array().unwrap().len(), 10);
    let many = compare::places(&text(0..11), &odd(11));
    assert_eq!(many.as_array().unwrap().len(), 11);
    assert_eq!(many[10], "more places differ");
    let long = compare::places(&"ä".repeat(201), &"ö".repeat(200));
    let (sent, found) = (format!("{}…", "ä".repeat(200)), "ö".repeat(200));
    assert_eq!(long, json!([place(&sent, &found)]));
}

#[test]
fn a_new_version_counts_only_when_the_server_names_it() {
    let a = change(
        "7",
        "Demo",
        &json!([{"old":"on Monday","new":"on Tuesday"}]),
    );
    for (answer, version) in [
        (json!({"id":"7","version":{"number":5}}), json!(5)),
        (json!({"id":"8","version":{"number":5}}), Value::Null),
        (json!({"id":"7","version":{"number":6}}), Value::Null),
    ] {
        let mut page = Page::new(TARGET);
        let result = apply("confluence-write", &a, |m, p, b| {
            let real = page.send(m, p, b)?;
            Ok(if m == "PUT" { answer.clone() } else { real })
        })
        .unwrap();
        let line = &result["written"][0];
        assert_eq!(line["version"], version);
        assert_eq!(line["version_unconfirmed"] == true, version.is_null());
        assert!(line.get("created").is_none());
        // A receipt of this form says whether the text was read back, and only of this form.
        let mut bare = result.clone();
        bare["written"][0]
            .as_object_mut()
            .unwrap()
            .remove("read_back");
        assert!(checked("confluence-write", &a, Some(0), bare.clone()).is_err());
        assert!(checked("confluence-write", &a, Some(0), result.clone()).is_ok());
        let update = ["--update-page", "7", "--body", "x", "--if-version", "4"].map(String::from);
        assert!(checked("confluence-write", &update, Some(0), bare).is_ok());
        assert!(checked("confluence-write", &update, Some(0), result).is_err());
    }
}
