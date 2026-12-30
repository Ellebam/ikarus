//! The running service, asked by the real command and by a plugin that does what the test says.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use keyward_testkit::api::{Keeper, example, until};

const VALUE: &str = "invented-value-4711";

fn keeper() -> Keeper {
    let program = env!("CARGO_BIN_EXE_keyward");
    let keeper = Keeper::start(Path::new(program), &[("echo", example(program, "echo"))]);
    keeper.add("robot", "work", VALUE);
    keeper
}

fn good(result: (bool, String)) -> String {
    assert!(result.0, "{}", result.1);
    result.1
}

fn bad(result: (bool, String)) -> String {
    assert!(!result.0, "this must fail: {}", result.1);
    assert!(!result.1.contains(VALUE));
    result.1
}

#[test]
fn each_use_asks_until_the_area_is_free() {
    let keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    let mut talk = keeper.talk("echo-robot.sock");
    talk.say("read one \u{1b}[2J\u{202e}evil");
    let question = keeper.decide("yes");
    assert!(question.contains("use robot once, reads, allowed for: echo read to=here"));
    assert!(question.contains("the request: one ?[2J?evil"));
    assert_eq!(talk.hear(), format!("value {VALUE}"));
    // One yes is for one use.
    talk.say("read two");
    keeper.decide("no");
    assert!(talk.hear().starts_with("no "));
    good(keeper.root(&["level", "work", "free"]));
    assert_eq!(talk.ask("read three"), format!("value {VALUE}"));
    assert!(talk.ask("change four").contains("only reads"));
    good(keeper.root(&["deny", "robot"]));
    assert_eq!(talk.ask("read five"), "", "a running plugin must end too");
    until("the socket to go", || {
        (!keeper.socket("echo-robot.sock").exists()).then_some(())
    });
    let log = keeper.log();
    assert!(log.contains("used robot echo read one") && log.contains("refused 1 x"));
    assert!(!log.contains(VALUE));
}

#[test]
fn an_agent_cannot_open_the_keeper() {
    let keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    for words in [
        &["allow", "robot", "echo", "to=there"][..],
        &["allow", "robot", "value"],
        &["deny", "robot"],
        &["remove", "robot"],
        &["restore", "robot"],
        &["level", "work", "free"],
        &["grant", "all", "admin", "1h"],
        &["learn", "work", "1h"],
        &["keep", "robot"],
        &["yes", "1"],
        &["run", "--env", "X=robot", "--", "/usr/bin/env"],
    ] {
        bad(keeper.agent(words));
    }
    bad(keeper.add_as(&["--login"], "robot", "work", "other"));
    bad(keeper.add_as(&["--login"], "new", "work", "other"));
    good(keeper.agent(&["ask", "work", "free", "1h", "please"]));
    assert!(good(keeper.agent(&["status"])).contains("work: ask\n"));
    keeper.decide("yes");
    assert!(good(keeper.agent(&["status"])).contains("now free"));
    good(keeper.agent(&["end", "work"]));
    assert!(good(keeper.agent(&["status"])).contains("work: ask\n"));
}

#[test]
fn admin_ends_with_everything_it_allowed() {
    let keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    good(keeper.root(&["grant", "work", "admin", "1h"]));
    good(keeper.agent(&["allow", "robot", "echo", "--change", "to=there"]));
    good(keeper.add_as(&["--login"], "second", "work", "another"));
    good(keeper.agent(&["allow", "second", "echo", "to=there"]));
    for words in [
        &["remove", "robot"][..],
        &["allow", "robot", "value"],
        &["grant", "work", "admin", "2h"],
    ] {
        bad(keeper.agent(words));
    }
    bad(keeper.add_as(&["--login"], "third", "elsewhere", "another"));
    good(keeper.root(&["allow", "robot", "echo", "to=operator"]));
    let mut talk = keeper.talk("echo-robot.sock");
    assert_eq!(talk.ask("read one"), format!("value {VALUE}"));
    good(keeper.agent(&["end", "work"]));
    assert_eq!(
        talk.ask("read two"),
        "",
        "a running plugin must end with the access"
    );
    let status = good(keeper.agent(&["status"]));
    let now: Vec<_> = status
        .lines()
        .filter(|l| l.starts_with("    echo"))
        .collect();
    assert_eq!(now, ["    echo read to=here", "    echo read to=operator"]);
    assert!(status.contains("renew it") && status.contains("keep second"));
    good(keeper.root(&["keep", "second"]));
    assert!(good(keeper.agent(&["status"])).contains("\n    echo read to=there"));
}

#[test]
fn access_for_a_while_ends_by_itself_also_over_a_restart() {
    let mut keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    good(keeper.root(&["grant", "all", "free", "3s"]));
    let mut talk = keeper.talk("echo-robot.sock");
    assert_eq!(talk.ask("read one"), format!("value {VALUE}"));
    keeper.restart();
    assert!(good(keeper.agent(&["status"])).contains("now free"));
    until("the end", || {
        good(keeper.agent(&["status"]))
            .contains("work: ask\n")
            .then_some(())
    });
    let mut talk = keeper.talk("echo-robot.sock");
    talk.say("read two");
    keeper.decide("no");
    assert!(talk.hear().starts_with("no "));
}

#[test]
fn learning_hands_out_only_there_and_then() {
    let keeper = keeper();
    keeper.add("other", "home", VALUE);
    let script = "test \"$X\" = invented-value-4711 && echo same";
    let run = |name: &str, words: &[&str]| {
        let env = format!("X={name}");
        keeper.agent(
            &[
                &["run", "--env", &env, "--", "/bin/sh", "-c", script],
                words,
            ]
            .concat(),
        )
    };
    good(keeper.root(&["learn", "work", "3s"]));
    assert_eq!(good(run("robot", &["push", "secret-word"])), "same\n");
    assert_eq!(good(run("robot", &["secret-word"])), "same\n");
    bad(run("other", &[]));
    let review = good(keeper.agent(&["review", "work"]));
    assert!(
        review.contains("1 x sh push\n") && review.contains("1 x sh\n"),
        "{review}"
    );
    assert!(review.contains("sudo keyward allow robot echo"));
    assert!(!review.contains("secret-word") && !keeper.log().contains("secret-word"));
    until("the end", || (!run("robot", &[]).0).then_some(()));
    good(keeper.root(&["allow", "robot", "value"]));
    good(keeper.root(&["level", "work", "free"]));
    assert_eq!(good(run("robot", &[])), "same\n");
    assert!(good(keeper.agent(&["status"])).contains("VALUE IS HANDED OUT"));
}

#[test]
fn a_decision_ends_learning_for_one_password() {
    let keeper = keeper();
    good(keeper.root(&["learn", "work", "1h"]));
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    bad(keeper.agent(&["run", "--env", "X=robot", "--", "/usr/bin/true"]));
}

#[test]
fn broken_huge_and_many_calls_do_not_stop_the_service() {
    let keeper = keeper();
    let path = keeper.socket("keyward.sock");
    for bytes in [
        &b"\xff\xff\xff\xff"[..],
        b"\x00\x00\x00\x02{}",
        b"\x00\x00\x00\x05\xff\xfe\x00\x01\x02",
        b"GET / HTTP/1.1\r\n\r\n",
        b"",
    ] {
        let mut stream = UnixStream::connect(&path).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        let _ = stream.write_all(bytes);
        let _ = stream.shutdown(std::net::Shutdown::Write);
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        assert!(answer.is_empty());
    }
    let nested = "[".repeat(200_000);
    let mut stream = UnixStream::connect(&path).unwrap();
    let _ = stream.write_all(&u32::try_from(nested.len()).unwrap().to_be_bytes());
    let _ = stream.write_all(nested.as_bytes());
    // More silent callers than places. The operator still gets through.
    let silent: Vec<_> = (0..90)
        .filter_map(|_| UnixStream::connect(&path).ok())
        .collect();
    good(keeper.root(&["level", "work", "free"]));
    drop(silent);
    until("a free place", || keeper.agent(&["status"]).0.then_some(()));
    // Each of these starts a plugin, and the service began with room for 128 open files.
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    let mut talks: Vec<_> = (0..60).map(|_| keeper.talk("echo-robot.sock")).collect();
    let last = talks.len() - 1;
    assert_eq!(talks[last].ask("read x"), format!("value {VALUE}"));
    for number in 0..20 {
        let name = format!("more{number}");
        keeper.add(&name, "work", VALUE);
        good(keeper.root(&["allow", &name, "echo", "to=here"]));
    }
    drop(talks);
    assert!(keeper.log().contains("a call that nobody understands"));
}

#[test]
fn a_plugin_with_its_own_socket_does_not_work_with_open() {
    let keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    let text = bad(keeper.agent(&[
        "open",
        "robot",
        "--plugin",
        "echo",
        "--env",
        "X={url}",
        "--",
        "/usr/bin/true",
    ]));
    assert!(text.contains("does not work with open"), "{text}");
}

#[test]
fn less_access_ends_running_plugins() {
    let keeper = keeper();
    keeper.add("other", "home", VALUE);
    for (name, area) in [("robot", "work"), ("other", "home")] {
        good(keeper.root(&["allow", name, "echo", "to=here"]));
        good(keeper.root(&["level", area, "free"]));
    }
    for words in [
        &["level", "work", "ask"][..],
        &["deny", "robot"],
        &["remove", "robot"],
    ] {
        good(keeper.root(&["allow", "robot", "echo", "to=here"]));
        let mut talk = keeper.talk("echo-robot.sock");
        let mut other = keeper.talk("echo-other.sock");
        assert_eq!(talk.ask("nothing"), "no such word");
        assert_eq!(other.ask("nothing"), "no such word");
        good(keeper.root(words));
        assert_eq!(talk.ask("nothing"), "", "{words:?}");
        assert_eq!(other.ask("read one"), format!("value {VALUE}"), "{words:?}");
    }
}

/// What `plugin add` and `plugin remove` send. The commands themselves need the real root.
fn reload(keeper: &Keeper, name: &str) -> UnixStream {
    let mut admin = UnixStream::connect(keeper.socket("admin.sock")).unwrap();
    let message = format!(r#"{{"Reload":{{"name":"{name}"}}}}"#);
    admin
        .write_all(&u32::try_from(message.len()).unwrap().to_be_bytes())
        .unwrap();
    admin.write_all(message.as_bytes()).unwrap();
    admin
}

#[test]
fn a_plugin_that_starts_before_its_new_description_ends() {
    let program = env!("CARGO_BIN_EXE_keyward");
    let keeper = Keeper::start(
        Path::new(program),
        &[("echolate", example(program, "echo"))],
    );
    keeper.add("robot", "work", VALUE);
    good(keeper.root(&["level", "work", "free"]));
    good(keeper.root(&["allow", "robot", "echolate", "to=here"]));
    let mut admin = reload(&keeper, "echolate");
    // The keeper reads the description for a second now, and only the old one is known.
    std::thread::sleep(Duration::from_millis(100));
    let mut talk = keeper.talk("echolate-robot.sock");
    admin.read_exact(&mut [0; 4]).unwrap();
    assert_eq!(talk.ask("read one"), "", "it kept the old description");
    let mut talk = keeper.talk("echolate-robot.sock");
    assert_eq!(talk.ask("read two"), format!("value {VALUE}"));
}

#[test]
fn a_plugin_that_changes_during_its_start_ends() {
    let program = env!("CARGO_BIN_EXE_keyward");
    let keeper = Keeper::start(
        Path::new(program),
        &[("echoslow", example(program, "echo"))],
    );
    keeper.add("robot", "work", VALUE);
    good(keeper.root(&["level", "work", "free"]));
    // On macOS the job is longer than what a socket holds, so the service waits until the plugin reads it.
    let long = format!("to={}", "x".repeat(100_000));
    good(keeper.root(&["allow", "robot", "echoslow", &long]));
    let mut talk = keeper.talk("echoslow-robot.sock");
    assert_eq!(talk.hear(), "started");
    reload(&keeper, "echoslow").read_exact(&mut [0; 4]).unwrap();
    assert_eq!(talk.ask("read one"), "", "the old program still works");
    let mut talk = keeper.talk("echoslow-robot.sock");
    assert_eq!(talk.hear(), "started");
    assert_eq!(talk.ask("read two"), format!("value {VALUE}"));
}

fn questions(keeper: &Keeper) -> usize {
    let status = good(keeper.agent(&["status"]));
    status
        .lines()
        .filter(|l| l.starts_with("question "))
        .count()
}

#[test]
fn a_question_ends_with_its_caller() {
    let keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    keeper.talk("echo-robot.sock");
    let half: &[bool] = if cfg!(target_os = "macos") {
        &[false, true]
    } else {
        &[false]
    };
    for half in half {
        let mut caller = UnixStream::connect(keeper.socket("echo-robot.sock")).unwrap();
        caller.write_all(b"read one\n").unwrap();
        until("the question", || (questions(&keeper) == 1).then_some(()));
        // The command open passes on in this way that its program gave up.
        let rest = half.then(|| {
            caller.shutdown(std::net::Shutdown::Write).unwrap();
            caller.try_clone().unwrap()
        });
        drop(caller);
        until("its end", || (questions(&keeper) == 0).then_some(()));
        drop(rest);
    }
}

#[test]
fn a_caller_that_says_more_is_not_gone() {
    let keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    let mut talk = keeper.talk("echo-robot.sock");
    talk.say("read one");
    until("the question", || (questions(&keeper) == 1).then_some(()));
    talk.say("nothing");
    // The keeper looks after its callers once a second.
    std::thread::sleep(Duration::from_millis(2500));
    keeper.decide("yes");
    assert_eq!(talk.hear(), format!("value {VALUE}"));
    assert_eq!(talk.hear(), "no such word");
}

#[test]
fn less_access_ends_a_waiting_question() {
    let keeper = keeper();
    for words in [
        &["level", "work", "ask"][..],
        &["end", "work"],
        &["deny", "robot"],
        &["remove", "robot"],
    ] {
        good(keeper.root(&["allow", "robot", "echo", "to=here"]));
        let mut talk = keeper.talk("echo-robot.sock");
        talk.say("read one");
        until("the question", || (questions(&keeper) == 1).then_some(()));
        good(keeper.root(words));
        assert_eq!(talk.hear(), "", "{words:?}");
        until("its end", || (questions(&keeper) == 0).then_some(()));
    }
}

#[test]
fn a_missing_key_changes_nothing() {
    let mut keeper = keeper();
    let before = fs::read(keeper.folder.join("data/store")).unwrap();
    let away = keeper.folder.join("key/away");
    fs::rename(keeper.folder.join("key/key"), &away).unwrap();
    keeper.restart();
    let text = bad(keeper.root(&["status"]));
    assert!(text.contains("no new key was made"), "{text}");
    bad(keeper.add_as(&[], "robot", "work", "other"));
    assert!(!keeper.folder.join("key/key").exists());
    assert_eq!(fs::read(keeper.folder.join("data/store")).unwrap(), before);
    fs::rename(away, keeper.folder.join("key/key")).unwrap();
    keeper.restart();
    good(keeper.root(&["status"]));
}

#[test]
fn nothing_on_the_disk_shows_a_value() {
    let keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    good(keeper.root(&["level", "work", "free"]));
    keeper.talk("echo-robot.sock").ask("read one");
    let encoded = "aW52ZW50ZWQtdmFsdWUtNDcxMQ";
    for name in ["data/store", "data/log", "key/key"] {
        let bytes = fs::read(keeper.folder.join(name)).unwrap();
        for text in [VALUE, encoded] {
            assert!(
                !bytes
                    .windows(text.len())
                    .any(|part| part == text.as_bytes()),
                "{name}"
            );
        }
    }
    assert_eq!(fs::read_dir(keeper.folder.join("data")).unwrap().count(), 2);
}

#[cfg(target_os = "macos")]
#[test]
fn a_plugin_is_locked_away_from_the_keeper() {
    let keeper = keeper();
    good(keeper.root(&["allow", "robot", "echo", "to=here"]));
    let mut talk = keeper.talk("echo-robot.sock");
    let at = |name: &str| keeper.folder.join(name).display().to_string();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    for line in [
        format!("open {}", at("data/store")),
        format!("open /System/Volumes/Data{}", at("data/store")),
        format!("open {}", at("key/key")),
        format!("list {}", at("data")),
        format!("write {}", at("plugins/echo")),
        format!("write {}", at("new")),
        format!("socket {}", at("run/admin.sock")),
        format!("net {}", listener.local_addr().unwrap()),
        "start /usr/bin/true".into(),
    ] {
        let answer = talk.ask(&line);
        assert!(
            answer.starts_with("closed ") && answer.contains("not permitted"),
            "{line}: {answer}"
        );
    }
    assert_eq!(
        talk.ask("open /etc/hosts"),
        "open",
        "the test itself must work"
    );
}
