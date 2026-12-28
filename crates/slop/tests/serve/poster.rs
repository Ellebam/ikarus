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
        command
            .current_dir(&self.work)
            .env("SLOPMEISTER_SESSION_WORKSPACE", &self.work)
            .args(["board", args[0], "--board", "local", "--run", "run_abcdef"])
            .args(&args[1..]);
        let out = run_with_input(&mut command, input);
        let reply = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| json!({"error":String::from_utf8(out.stderr.clone()).unwrap()}));
        (out.status.success(), reply)
    }
    fn post(&self, action: &Value) -> u64 {
        let question = json!({"title":"Synthetic","actions":[action]});
        let (ok, reply) = self.board(&["post"], &question.to_string());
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
    let link = b.home.join("bin/ikarus");
    fs::remove_file(&link).unwrap();
    both("no second name");
    write_program(&link, "#!/bin/sh\n", 0o700);
    both("the second name is another program");
}

/// A board from before the second name refuses the word, or its refusal gets lost on the way.
#[test]
fn an_older_board_still_takes_the_question() {
    for lost in [false, true] {
        let sandbox = Sandbox::new(Path::new(SLOP)).unwrap();
        let w = Worker::new(&sandbox);
        let dir = sandbox.home().join("state/slopmeister/board");
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        let listener = std::os::unix::net::UnixListener::bind(dir.join("agent.sock")).unwrap();
        let board = std::thread::spawn(move || {
            let mut words = Vec::new();
            loop {
                let mut stream = listener.accept().unwrap().0;
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                let request: Value = serde_json::from_str(&line).unwrap();
                if request["op"] == "list" {
                    writeln!(stream, "{}", json!({"questions":[]})).unwrap();
                    continue;
                }
                let word = request["question"]["actions"][0].get("program").cloned();
                words.push(word.clone());
                if word.is_none() {
                    let reply = json!({"number":1,"url":"https://board.invalid/"});
                    writeln!(stream, "{reply}").unwrap();
                    return words;
                }
                if !lost {
                    writeln!(stream, "{}", json!({"error":"request refused"})).unwrap();
                }
            }
        });
        assert_eq!(w.post(&w.push()), 1);
        assert_eq!(board.join().unwrap(), [Some(json!("ikarus")), None]);
    }
}
