use super::board::Board;
use super::*;
use slop_testkit::api::{run_with_input, write_program};

const NEW: &str = r#"{"permissions":{"allow":["Bash(slop deliver *)","Bash(ikarus deliver *)"]}}"#;
const OLD: &str = r#"{"permissions":{"allow":["Bash(slop deliver *)"]}}"#;

/// A worker with its workspace, its rules and the program under its second name.
struct Worker<'a> {
    sandbox: &'a Sandbox,
    work: std::path::PathBuf,
}

impl<'a> Worker<'a> {
    fn new(sandbox: &'a Sandbox) -> Self {
        let home = sandbox.home().canonicalize().unwrap();
        let work = home.join("work");
        fs::create_dir_all(work.join(".claude")).unwrap();
        symlink(SLOP, home.join("bin/ikarus")).unwrap();
        let worker = Self { sandbox, work };
        worker.rules(NEW);
        worker
    }
    fn rules(&self, text: &str) {
        let file = self.work.join(".claude/access-settings.json");
        fs::write(&file, text).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o644)).unwrap();
    }
    fn board(&self, args: &[&str], input: &str) -> (bool, Value) {
        let mut command = self.sandbox.command(SLOP);
        let home = self.work.parent().unwrap();
        let path = std::env::join_paths([home.join("bin"), home.join("real")]).unwrap();
        command
            .current_dir(&self.work)
            .env("PATH", path)
            .env("SLOPMEISTER_SESSION_WORKSPACE", &self.work)
            .args(["board", args[0], "--board", "local", "--run", "run_abcdef"])
            .args(&args[1..]);
        let out = run_with_input(&mut command, input);
        let reply = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| json!({"error":String::from_utf8(out.stderr.clone()).unwrap()}));
        (out.status.success(), reply)
    }
    fn ask(&self, title: &str, action: &Value) -> (bool, Value) {
        let question = json!({"title":title,"actions":[action]});
        self.board(&["post"], &question.to_string())
    }
    fn post(&self, action: &Value) -> u64 {
        let (ok, reply) = self.ask("Synthetic", action);
        assert!(ok, "{reply}");
        reply["number"].as_u64().unwrap()
    }
    fn push(&self) -> Value {
        json!({"kind":"push","target":{"directory":self.work,"branch":"task",
            "remote":"https://example.org/team/project","head":"a".repeat(40)}})
    }
}

fn command(b: &Board, number: u64) -> String {
    let list = b.call("list", json!({}));
    let rows = list["questions"].as_array().unwrap();
    let row = rows.iter().find(|q| q["number"] == number).unwrap();
    assert!(row["actions"][0].get("program").is_none(), "{row}");
    row["actions"][0]["command"].as_str().unwrap().to_owned()
}

/// Each worker gets a command that it can run, and a question that waits keeps its own.
pub(super) fn check(b: &Board, sandbox: &Sandbox) {
    let w = Worker::new(sandbox);
    let push = w.push();
    let deliver =
        |program: &str| format!("{program} deliver --push-only --cwd {}", w.work.display());
    let review = json!({"kind":"review","target":{"task":"demo","stage":"end","used":2}});
    // An older program says nothing about the name.
    let waiting = b.post(json!({"title":"Waiting","actions":[push]}));
    let answer = |number: u64, target: &Value| {
        let page = b.page();
        let rows = page["questions"].as_array().unwrap();
        let row = rows.iter().find(|q| q["number"] == number).unwrap();
        let form = format!("action=1&token={}", row["token"].as_str().unwrap());
        b.web(&format!("/api/answer/{number}"), &form, 200);
        let expect = w.work.join("expect.json");
        save(&expect, target).unwrap();
        let expect = expect.to_str().unwrap();
        let number = number.to_string();
        w.board(
            &["pickup", "--once", "--number", &number, "--expect", expect],
            "",
        )
    };

    let mut numbers = Vec::new();
    for (action, text) in [
        (&push, deliver("ikarus")),
        (&review, "ikarus review run --mode end".to_owned()),
    ] {
        let number = w.post(action);
        assert_eq!(command(b, number), text);
        numbers.push(number);
    }
    assert_eq!(command(b, waiting), deliver("slop"));
    for (number, text) in [(numbers[0], deliver("ikarus")), (waiting, deliver("slop"))] {
        let (ok, reply) = answer(number, &push);
        assert!(ok, "{reply}");
        assert_eq!(reply["approved"]["command"], text);
    }
    let mut changed = push.clone();
    changed["target"]["head"] = json!("b".repeat(40));
    let (ok, reply) = answer(w.post(&push), &changed);
    assert!(!ok && reply["approved"].is_null(), "{reply}");
    b.call("withdraw", json!({"number":numbers[1]}));

    // The file of the question cannot choose the name for an older session.
    let first = |action: &Value, text: &str, why: &str| {
        let mut action = action.clone();
        action["program"] = json!("ikarus");
        let number = w.post(&action);
        assert_eq!(command(b, number), text, "{why}");
        b.call("withdraw", json!({"number":number}));
    };
    let both = |why: &str| {
        first(&push, &deliver("slop"), why);
        first(&review, "slop review run --mode end", why);
    };
    w.rules(OLD);
    both("older rules");
    w.rules(NEW);
    let mut foreign = push.clone();
    foreign["target"]["directory"] = json!(b.home.join("bin"));
    let place = b.home.join("bin");
    let text = format!("slop deliver --push-only --cwd {}", place.display());
    first(&foreign, &text, "a target without rules");
    let twice = json!([push, {"kind":"push","program":"ikarus","target":push["target"]}]);
    let twice = json!({"title":"Twice","approve_all":true,"actions":twice});
    b.deny("post", json!({"question":twice}));
    // The shell skips a file that it cannot run.
    let link = b.home.join("bin/ikarus");
    let real = b.home.join("real");
    fs::create_dir(&real).unwrap();
    fs::rename(&link, real.join("ikarus")).unwrap();
    write_program(&link, "", 0o600);
    first(&push, &deliver("ikarus"), "a second name that cannot run");
    fs::remove_file(&link).unwrap();
    fs::remove_file(real.join("ikarus")).unwrap();
    both("no second name");
    write_program(&link, "#!/bin/sh\n", 0o700);
    both("the second name is another program");
}

/// Answers like a board until a post gets a number, and returns the name that each post asked for.
fn board(home: &Path, reply: impl Fn(&Value) -> String + Send + 'static) -> Names {
    let dir = home.join("state/slopmeister/board");
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let listener = std::os::unix::net::UnixListener::bind(dir.join("agent.sock")).unwrap();
    std::thread::spawn(move || {
        let mut names = Vec::new();
        loop {
            let mut stream = listener.accept().unwrap().0;
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let request: Value = serde_json::from_str(&line).unwrap();
            if request["op"] == "post" {
                names.push(request["question"]["actions"][0]["program"].clone());
            }
            let text = reply(&json!({"request":request,"posts":names.len()}));
            stream.write_all(text.as_bytes()).unwrap();
            if text.contains("\"url\"") {
                return names;
            }
        }
    })
}
type Names = std::thread::JoinHandle<Vec<Value>>;

/// A board from before the second name refuses the word, or its refusal gets lost on the way.
#[test]
fn an_older_board_still_takes_the_question() {
    for refusal in ["{\"error\":\"request refused\"}\n", ""] {
        let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
        let w = Worker::new(&sandbox);
        let board = board(sandbox.home(), move |seen| {
            let request = &seen["request"];
            if request["op"] == "list" {
                "{\"questions\":[]}\n".into()
            } else if request["question"]["actions"][0]["program"].is_null() {
                "{\"number\":1,\"url\":\"https://board.invalid/\"}\n".into()
            } else {
                refusal.into()
            }
        });
        assert_eq!(w.post(&w.push()), 1);
        assert_eq!(board.join().unwrap(), [json!("ikarus"), Value::Null]);
    }
}

/// The reply got lost after the board stored the question. The same question from before the update still waits.
#[test]
fn a_lost_reply_finds_the_question_under_its_own_name() {
    let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
    let w = Worker::new(&sandbox);
    let push = w.push();
    let row = |number: u64, command: &str| {
        let mut action = push.clone();
        action["text"] = json!("");
        action["command"] = json!(format!("{command} deliver"));
        json!({"number":number,"state":"open","title":"Synthetic","actions":[action]})
    };
    let list = json!({"questions":[row(1, "slop"), row(2, "ikarus")]});
    let board = board(sandbox.home(), move |seen| {
        if seen["request"]["op"] == "list" {
            format!("{list}\n")
        } else if seen["posts"] == 1 {
            String::new()
        } else {
            "{\"number\":2,\"url\":\"https://board.invalid/\"}\n".into()
        }
    });
    assert_eq!(w.post(&push), 2);
    assert_eq!(board.join().unwrap(), [json!("ikarus"), json!("ikarus")]);
}

/// The board stored the question in another form than the worker sent it. A second one would ask twice for one push.
#[test]
fn a_lost_reply_never_asks_twice() {
    let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
    let w = Worker::new(&sandbox);
    let mut action = w.push();
    action["command"] = json!("ikarus deliver");
    let row = json!({"number":1,"state":"open","title":"Synthetic","actions":[action]});
    let (posts, seen) = std::sync::mpsc::channel();
    let _board = board(sandbox.home(), move |all| {
        if all["request"]["op"] == "list" {
            return format!("{}\n", json!({"questions":[row]}));
        }
        posts.send(all["posts"].clone()).unwrap();
        if all["posts"] == 1 {
            String::new()
        } else {
            "{\"number\":2,\"url\":\"https://board.invalid/\"}\n".into()
        }
    });
    let (ok, reply) = w.ask(" Synthetic ", &w.push());
    assert!(!ok, "{reply}");
    assert_eq!(seen.try_iter().count(), 1);
}
