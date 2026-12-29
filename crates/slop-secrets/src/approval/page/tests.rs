use super::super::{DENIED, Outcome, Route, encode, line};
use super::*;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Read, Write},
};

const PAGE: &str = "0123456789abcdef0123456789abcdef";
const UNREACHABLE: &str = "the decision board is unreachable, nothing was sent";
type Answer = std::result::Result<Option<bool>, &'static str>;

#[derive(Default)]
struct Fake {
    page: Option<(ApprovalPage, String)>,
    answers: Vec<Answer>,
    closed: usize,
    digest: Option<String>,
}
thread_local!(static FAKE: RefCell<Fake> = RefCell::default());

/// A board that gives the prepared answers and keeps the last one.
fn board(operation: Operation) -> std::result::Result<AgentReply, &'static str> {
    FAKE.with_borrow_mut(|fake| {
        let known = |key: &str| {
            let hash = &fake.page.as_ref().unwrap().1;
            assert_eq!(hash, &hex::sha256(key));
        };
        match operation {
            Operation::ApprovalOpen { page, key } => {
                fake.page = Some((*page, key));
                Ok(AgentReply::ApprovalOpened {
                    id: PAGE.into(),
                    url: format!("https://board.invalid/approval/{PAGE}"),
                })
            }
            Operation::ApprovalAnswer { key, .. } => {
                known(&key);
                let next = match fake.answers.len() {
                    0 => Ok(None),
                    1 => fake.answers[0],
                    _ => fake.answers.remove(0),
                };
                let shown = fake.page.as_ref().unwrap().0.digest();
                let digest = fake.digest.clone().unwrap_or(shown);
                next.map(|approved| AgentReply::ApprovalAnswer { digest, approved })
            }
            Operation::ApprovalClose { id, key } => {
                known(&key);
                fake.closed += 1;
                Ok(AgentReply::ApprovalClosed { closed: id })
            }
            _ => panic!("another request"),
        }
    })
}
fn unreachable(_: Operation) -> std::result::Result<AgentReply, &'static str> {
    Err("board unreachable")
}
fn older(_: Operation) -> std::result::Result<AgentReply, &'static str> {
    Err("board refused request")
}
fn elsewhere(_: Operation) -> std::result::Result<AgentReply, &'static str> {
    Ok(AgentReply::ApprovalOpened {
        id: PAGE.into(),
        url: "https://board.invalid/approval/other".into(),
    })
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| (*s).to_owned()).collect()
}
fn request<'a>(args: &'a [String], lines: &'a [(String, String)]) -> Request<'a> {
    Request {
        reason: "Move the start",
        args,
        lines,
        references: &[],
        files: &[],
        literals: &[],
    }
}
/// A change of `size` bytes with quotes and line breaks.
fn change(size: usize) -> (Vec<String>, Vec<(String, String)>) {
    let shown = strings(&["ikarus", "action", "confluence-write", "--change-page", "7"]);
    let new = "<p>\"one\"</p>\n".repeat(size / 13);
    (shown, vec![("New".into(), new)])
}

#[test]
fn the_page_shows_every_byte_and_belongs_to_one_command() {
    let (args, lines) = change(20_000);
    let r = request(&args, &lines);
    let sent = strings(&["--change-page", "7", &lines[0].1]);
    let cwd = Path::new("/work/demo");
    let page = document(&r, &sent, "demo", cwd).unwrap();
    assert!(page.text.contains(&line("New", &lines[0].1)));
    assert_eq!(
        (page.form.as_str(), page.target.as_str()),
        ("confluence-write --change-page", "7")
    );
    // One more sign in the command, in the text or in the name of the session makes another page.
    let mut other = sent.clone();
    other[2].push(' ');
    let (_, longer) = change(20_013);
    for changed in [
        document(&r, &other, "demo", cwd),
        document(&request(&args, &longer), &sent, "demo", cwd),
        document(&r, &sent, "other", cwd),
    ] {
        assert_ne!(changed.unwrap().digest(), page.digest());
    }
    let (_, over) = change(ApprovalPage::LIMIT);
    let over = document(&request(&args, &over), &sent, "demo", cwd);
    assert_eq!(over, Err(TOO_LONG));

    // A write without lines of its own shows each argument on one line.
    let args = strings(&[
        "ikarus",
        "action",
        "jira-write",
        "--comment",
        "DEMO-1",
        "--body",
        "one\u{202e}\ntwo",
    ]);
    let page = document(&request(&args, &[]), &args[3..], "demo", cwd).unwrap();
    let shown = "\nAction: ikarus action jira-write\n--comment: DEMO-1\n--body (JSON): \"one\\u202e\\ntwo\"\n";
    assert!(page.text.contains(shown), "{}", page.text);
    // The phone still gets no text of it.
    FAKE.set(Fake::default());
    let shown = Shown::open(board, page).unwrap();
    let message = shown.message(&request(&args, &[]), "demo", cwd).unwrap();
    assert!(message.contains("\nAction: ikarus action jira-write --comment DEMO-1\n"));
    assert!(!message.contains("two"), "{message}");
}

/// Answers the question and each look at it like Home Assistant. Returns what was posted.
fn phone(looks: &'static [&'static str]) -> (Route, std::thread::JoinHandle<Vec<Value>>) {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let route = Route {
        ask_url: format!("{url}/ask"),
        answer_url: format!("{url}/answer"),
        token: "inert".into(),
    };
    let seen = std::thread::spawn(move || {
        let (mut posted, mut looks) = (vec![], looks.iter());
        loop {
            let (mut client, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&client);
            let (mut head, mut size) = (String::new(), 0);
            while !head.ends_with("\r\n\r\n") {
                let start = head.len();
                assert_ne!(reader.read_line(&mut head).unwrap(), 0);
                let field = head[start..].to_ascii_lowercase();
                if let Some(value) = field.strip_prefix("content-length:") {
                    size = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; size];
            reader.read_exact(&mut body).unwrap();
            let reply = if head.starts_with("POST") {
                posted.push(serde_json::from_slice::<Value>(&body).unwrap());
                json!({"accepted":true})
            } else {
                match looks.next() {
                    Some(&"") | None => json!({"decisions":{}}),
                    Some(verdict) => json!({"decisions":{"request":verdict}}),
                }
            }
            .to_string();
            let size = reply.len();
            write!(
                client,
                "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n\r\n{reply}"
            )
            .unwrap();
            if posted.last().unwrap()["withdraw"] == true {
                return posted;
            }
        }
    });
    (route, seen)
}

#[test]
fn only_the_answer_on_the_page_sends() {
    let (args, lines) = change(20_000);
    let r = request(&args, &lines);
    let cwd = Path::new("/work/demo");
    type Case = (&'static [&'static str], Vec<Answer>, Result<()>, usize);
    let cases: [Case; 5] = [
        // Approve on the phone sends nothing. The page decides, also after it.
        (&["approved"], vec![Ok(None), Ok(Some(true))], Ok(()), 0),
        (&["approved"], vec![Ok(Some(false))], Err(DENIED), 0),
        (&["denied"], vec![Ok(Some(true))], Err(DENIED), 1),
        (&[""], vec![Err("board refused request")], Err(GONE), 1),
        (&[""], vec![Ok(Some(true))], Ok(()), 0),
    ];
    for (looks, answers, expected, closed) in cases {
        FAKE.set(Fake {
            answers,
            ..Fake::default()
        });
        let page = document(&r, &args, "demo", cwd).unwrap();
        let shown = Shown::open(board, page.clone()).unwrap();
        let message = shown.message(&r, "demo", cwd).unwrap();
        let (route, posted) = phone(looks);
        let body = encode("demo", "request", &message);
        let result = route.exchange("request", &body, Some(&shown), || false);
        assert_eq!(
            result.map(|o| assert!(matches!(o, Outcome::Approved))),
            expected
        );
        drop(shown);
        // The question always leaves the phone, and a page without an answer leaves the board.
        let posted = posted.join().unwrap();
        assert_eq!(posted.len(), 2);
        assert_eq!(FAKE.with_borrow(|f| f.closed), closed);
        // The phone gets the address and the target, and nothing of the change.
        assert!(body.len() < super::super::MAX_MESSAGE);
        let text = posted[0]["message"].as_str().unwrap();
        assert!(text.starts_with("Open the page to answer."), "{text}");
        assert!(text.contains(&format!(
            "\nAction: ikarus action confluence-write --change-page 7\nPage: https://board.invalid/approval/{PAGE}\n"
        )));
        assert!(!text.contains("one"), "{text}");
    }
}

#[test]
fn a_page_that_cannot_answer_sends_nothing() {
    let (args, lines) = change(20_000);
    let r = request(&args, &lines);
    let page = || document(&r, &args, "demo", Path::new("/work/demo")).unwrap();
    // A board that is away or older than this program shows no page, and an odd address reaches no phone.
    for (board, error) in [
        (unreachable as Board, UNREACHABLE),
        (
            older,
            "the decision board cannot show this change, nothing was sent",
        ),
        (elsewhere, GONE),
    ] {
        assert_eq!(Shown::open(board, page()).err(), Some(error));
    }
    let answers = |answers: Vec<Answer>| {
        FAKE.set(Fake {
            answers,
            ..Fake::default()
        });
        Shown::open(board, page()).unwrap()
    };
    // Two lost looks are no answer. The third one in a row ends the request.
    let lost = Err("board unreachable");
    let mut shown = answers(vec![lost, lost, Ok(None), lost]);
    for _ in 0..5 {
        assert!(matches!(shown.answer(), Ok(Poll::Pending)));
    }
    assert_eq!(shown.answer().err(), Some(SILENT));
    // At its end the page is gone, and the request ends as timed out.
    shown.opened = clock().saturating_sub(WINDOW);
    assert!(matches!(shown.answer(), Ok(Poll::Pending)));
    // A yes for another text is none.
    drop(shown);
    let shown = answers(vec![Ok(Some(true))]);
    FAKE.with_borrow_mut(|f| f.digest = Some(hex::sha256("other")));
    assert_eq!(shown.answer().err(), Some(OTHER));
    let mut changed = page();
    assert_eq!(shown.covers(&changed), Ok(()));
    changed.command = hex::sha256("other");
    assert_eq!(shown.covers(&changed), Err(OTHER));
}
