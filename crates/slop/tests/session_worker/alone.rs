//! Workers without a manager on a computer where the person wants no bot.
use super::*;

const SESSION: &str = "00000000-0000-0000-0000-000000000001";
const LINE: &str = "Ikarus: this worker shows no progress.";

struct Alone {
    w: World,
    ws: PathBuf,
    tool: &'static str,
    session: &'static str,
}

impl Alone {
    fn new(bots: bool, manager: Value) -> Self {
        let w = World::new();
        let ws = w.home.join("demo");
        private_dir(&ws);
        recovery::prepare(&w, &ws, recovery::FAKE);
        identity(&ws, "codex", SESSION);
        let state = ws.join(".slopmeister-config/state.json");
        let mut saved: Value = load(&state).unwrap();
        saved["manager_run"] = manager;
        save(&state, &saved).unwrap();
        let settings = w.home.join(".config/ikarus/config.toml");
        private_dir(settings.parent().unwrap());
        write_file(&settings, format!("[features]\nbots = {bots}\n"), 0o600);
        let it = Self {
            w,
            ws,
            tool: "codex",
            session: SESSION,
        };
        it.notes("Nothing to wait for\n");
        it
    }
    /// Notes that nobody has touched for three hours.
    fn notes(&self, text: &str) {
        let path = self.ws.join("demo-NOTES.md");
        fs::write(&path, text).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 60 * 60);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(old)
            .unwrap();
    }
    fn file(&self) -> PathBuf {
        self.w.home.join(".local/state/slop/alone.json")
    }
    /// One run of the two-minute job, which sees the worker in this state or without an agent.
    fn look(&self, state: Option<&str>) -> String {
        let agent = |state| {
            json!({"agentType":self.tool,"orcaSessionId":self.session,"hasLivePty":true,"state":state,"agentWait":null,
            "lastAssistantMessage":"text","stateStartedAt":1,"updatedAt":10})
        };
        let agents: Vec<_> = state.map(agent).into_iter().collect();
        self.run(json!([{"path":self.ws,"hostId":"local","agents":agents}]))
    }
    /// One run with this list of the app. What it says to the person comes back.
    fn run(&self, trees: Value) -> String {
        let trees = json!({"truncated":false,"worktrees":trees});
        let mut cmd = self.w.slop(&["meter", "run"]);
        cmd.env_remove("XDG_STATE_HOME")
            .env("TEST_WORKERS", trees.to_string());
        let out = cmd.output().unwrap();
        let said = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(0), "{said}");
        said
    }
    /// Lets this much time go by for the saved clocks and the notes.
    fn later(&self, minutes: u64) {
        let notes = fs::File::options()
            .write(true)
            .open(self.ws.join("demo-NOTES.md"))
            .unwrap();
        let written = notes.metadata().unwrap().modified().unwrap();
        notes
            .set_modified(written - std::time::Duration::from_secs(minutes * 60))
            .unwrap();
        let mut data: Value = load(&self.file()).unwrap();
        for v in data["workers"][0]["stall"].as_array_mut().unwrap() {
            if let Some(at) = v.as_u64().filter(|at| *at > 1_000_000_000_000) {
                *v = (at - minutes * 60_000).into();
            }
        }
        for v in data["workers"][0]["wait"].as_object_mut().into_iter() {
            for v in v.values_mut() {
                if let Some(at) = v.as_u64().filter(|at| *at > 1_000_000_000_000) {
                    *v = (at - minutes * 60_000).into();
                }
            }
        }
        save(&self.file(), &data).unwrap();
    }
    fn went_on(&self) {
        fs::write(self.ws.join("demo-NOTES.md"), "went on\n").unwrap();
    }
    fn stalled(&self) -> String {
        self.look(Some("working"));
        self.later(16);
        self.look(Some("working"))
    }
    fn marks(&self) -> usize {
        let calls = fs::read_to_string(self.w.home.join("calls")).unwrap_or_default();
        calls.matches(" --unread").count()
    }
    fn card(&self) -> PathBuf {
        self.w.home.join("calls.card")
    }
    /// What the check of restarts leaves, the line on the card and its memory of it.
    fn restart(&self, line: &str) {
        fs::write(self.card(), line).unwrap();
        save(&self.ws.join(".slopmeister-config/card.json"), &[line]).unwrap();
    }
    fn line(&self) -> String {
        fs::read_to_string(self.card()).unwrap_or_default()
    }
}

#[test]
fn a_stall_marks_the_card_once_and_goes_when_the_worker_goes_on() {
    let a = Alone::new(false, Value::Null);
    a.look(Some("working"));
    assert_eq!(a.marks(), 0, "a worker that just began is not stalled");
    a.later(14);
    a.look(Some("working"));
    assert_eq!(a.marks(), 0);
    a.later(2);
    a.look(Some("working"));
    assert_eq!(a.marks(), 1);
    assert!(a.line().starts_with(LINE), "{}", a.line());
    // The person opened the card. While nothing changes it stays read, also after many hours.
    for _ in 0..3 {
        a.later(9 * 60);
        a.look(Some("working"));
    }
    assert_eq!(a.marks(), 1);
    // New work takes the line away, and the next stall counts again.
    fs::write(a.ws.join("demo-NOTES.md"), "went on\n").unwrap();
    a.look(Some("working"));
    assert_eq!((a.marks(), a.line().as_str()), (1, ""));
    a.notes("went on\n");
    a.later(16);
    a.look(Some("working"));
    assert_eq!(a.marks(), 2);
}

#[test]
fn a_finished_turn_and_a_closed_chat_are_no_alarm_but_a_lost_agent_is() {
    let a = Alone::new(false, Value::Null);
    for state in [Some("done"), None] {
        for _ in 0..2 {
            a.look(state);
            a.later(60);
        }
    }
    assert_eq!(a.marks(), 0);
    // The person writes after a long pause, and the clock starts with that.
    a.look(Some("done"));
    a.later(300);
    a.look(Some("working"));
    assert_eq!(a.marks(), 0);
    a.look(None);
    a.later(16);
    a.look(None);
    assert_eq!(a.marks(), 1);
    assert!(
        a.line().contains("no agent runs here any more"),
        "{}",
        a.line()
    );
}

#[test]
fn a_wait_that_is_over_marks_the_card_once() {
    let a = Alone::new(false, Value::Null);
    a.notes("Waiting on: the other change, look again 00:01 UTC\n");
    a.look(Some("done"));
    let first = a.marks();
    let mut data: Value = load(&a.file()).unwrap();
    data["workers"][0]["wait"]["due"] = 1.into();
    save(&a.file(), &data).unwrap();
    a.look(Some("done"));
    a.look(Some("done"));
    assert_eq!(a.marks(), 1, "{first}");
    assert!(a.line().contains("still waits"), "{}", a.line());
    a.notes("Nothing to wait for\n");
    a.look(Some("done"));
    assert_eq!(a.line(), "");
}

#[test]
fn a_line_of_somebody_else_stays_on_the_card() {
    let a = Alone::new(false, Value::Null);
    fs::write(a.card(), "my own line").unwrap();
    a.look(Some("working"));
    a.later(16);
    a.look(Some("working"));
    assert_eq!((a.marks(), a.line().as_str()), (1, "my own line"));
    fs::write(a.ws.join("demo-NOTES.md"), "went on\n").unwrap();
    a.look(Some("working"));
    assert_eq!(a.line(), "my own line");
}

/// One alarm for each time the sign-in ends, however often the worker tries again.
#[test]
fn an_ended_sign_in_marks_the_card_once() {
    let mut a = Alone::new(false, Value::Null);
    a.tool = "claude";
    identity(&a.ws, "claude", SESSION);
    let log =
        a.w.home
            .join(format!(".claude/projects/demo/{SESSION}.jsonl"));
    let mut text = String::new();
    for (minute, ended, marks) in [
        (50, false, 0),
        (40, true, 1),
        (30, true, 1),
        (20, false, 1),
        (10, true, 2),
    ] {
        let mut row = json!({"type":"assistant","cwd":a.ws,"sessionId":SESSION,"timestamp":watch::iso(minute),"message":{"model":"sample","content":[{"type":"text","text":"text"}]}});
        if ended {
            row["isApiErrorMessage"] = true.into();
            row["error"] = "authentication_failed".into();
            row["message"]["model"] = "<synthetic>".into();
        }
        text.push_str(&format!("{row}\n"));
        write_file(&log, &text, 0o600);
        a.look(Some("done"));
        a.look(Some("done"));
        assert_eq!(a.marks(), marks, "{minute}");
        assert_eq!(a.line().contains("sign-in"), ended, "{}", a.line());
    }
}

/// The restart check writes its own line, and a new chat ends it.
#[test]
fn the_line_about_a_restart_goes_with_the_new_chat() {
    let mut a = Alone::new(false, Value::Null);
    a.look(Some("done"));
    let line = "Ikarus: Restart check refuses a worker";
    a.restart(line);
    a.look(Some("done"));
    assert_eq!(a.line(), line);
    a.session = "00000000-0000-0000-0000-000000000002";
    a.look(Some("working"));
    assert_eq!((a.marks(), a.line().as_str()), (0, ""));
}

/// Both jobs write on one card. The end of a stall takes only the line about the stall away.
#[test]
fn the_end_of_a_stall_leaves_the_line_about_a_restart() {
    let mut a = Alone::new(false, Value::Null);
    a.look(Some("working"));
    a.later(16);
    a.look(Some("working"));
    assert!(a.line().starts_with(LINE), "{}", a.line());
    let line = "Ikarus: Automatic restart failed";
    a.restart(line);
    fs::write(a.ws.join("demo-NOTES.md"), "went on\n").unwrap();
    a.look(Some("working"));
    a.look(Some("working"));
    assert_eq!((a.marks(), a.line().as_str()), (1, line));
    a.session = "00000000-0000-0000-0000-000000000002";
    a.look(Some("working"));
    assert_eq!((a.marks(), a.line().as_str()), (1, ""));
}

/// The alarm waits for an app that does not answer and comes with the next run.
#[test]
fn a_mark_that_the_app_refuses_is_tried_again() {
    let a = Alone::new(false, Value::Null);
    a.look(Some("working"));
    a.later(16);
    let closed = a.w.home.join("calls.closed");
    fs::write(&closed, "").unwrap();
    a.look(Some("working"));
    assert_eq!(a.line(), "");
    fs::remove_file(closed).unwrap();
    a.look(Some("working"));
    assert!(a.line().starts_with(LINE), "{}", a.line());
}

#[test]
fn with_bots_or_a_manager_nothing_changes() {
    for (bots, manager) in [
        (true, Value::Null),
        (true, "bot:Demo".into()),
        (false, "bot:Demo".into()),
    ] {
        let a = Alone::new(bots, manager);
        a.look(Some("working"));
        if a.file().exists() {
            assert_eq!(load::<Value>(&a.file()).unwrap()["workers"], json!([]));
        }
        assert!(
            !fs::read_to_string(a.w.home.join("calls"))
                .unwrap_or_default()
                .contains("worktree set")
        );
    }
}

/// Agents often leave the line of an old wait in their notes.
#[test]
fn a_worker_that_goes_on_after_a_late_wait_is_watched_again() {
    let a = Alone::new(false, Value::Null);
    let wait = "Waiting on: the other change, look again 00:01 UTC\n";
    a.notes(wait);
    a.look(Some("working"));
    let mut data: Value = load(&a.file()).unwrap();
    data["workers"][0]["wait"]["due"] = 1.into();
    save(&a.file(), &data).unwrap();
    a.look(Some("working"));
    assert!(a.line().contains("still waits"), "{}", a.line());
    fs::write(a.ws.join("demo-NOTES.md"), format!("{wait}went on\n")).unwrap();
    a.look(Some("working"));
    assert_eq!((a.marks(), a.line().as_str()), (1, ""));
    a.stalled();
    a.look(Some("working"));
    assert_eq!(a.marks(), 2);
    assert!(a.line().starts_with(LINE), "{}", a.line());
}

#[test]
fn what_the_person_writes_behind_the_line_stays() {
    let a = Alone::new(false, Value::Null);
    // The app takes a word that begins with two dashes for a switch.
    let (own, line) = ("--Call Bob on Monday", "Ikarus: Automatic restart failed");
    a.restart(line);
    fs::write(a.card(), format!("{line} {own}")).unwrap();
    // An alarm takes the place of the line before it only.
    a.stalled();
    assert!(a.line().starts_with(LINE), "{}", a.line());
    assert!(a.line().ends_with(own), "{}", a.line());
    a.went_on();
    a.look(Some("working"));
    assert_eq!((a.marks(), a.line().as_str()), (1, own));
    // A saved line that Ikarus never writes counts for nothing.
    save(&a.ws.join(".slopmeister-config/card.json"), &["--"]).unwrap();
    fs::remove_file(a.file()).unwrap();
    a.look(Some("working"));
    assert_eq!(a.line(), own);
    // A line that only begins like one of Ikarus is not one.
    for own in [own, "Ikarus: ask Bob about it"] {
        fs::write(a.card(), own).unwrap();
        a.notes("went on\n");
        let marks = a.marks();
        a.stalled();
        assert_eq!((a.marks(), a.line().as_str()), (marks + 1, own));
        a.went_on();
        a.look(Some("working"));
        assert_eq!(a.line(), own);
    }
}

/// Damage costs at most the clocks. It never ends the alarms.
#[test]
fn a_damaged_memory_starts_anew_and_says_so() {
    use std::os::unix::fs::PermissionsExt;
    for damage in [
        "empty", "cut", "mode", "row", "[]", "5", "\"x\"", "null", "{}", "folder",
    ] {
        let a = Alone::new(false, Value::Null);
        a.look(Some("working"));
        let text = fs::read_to_string(a.file()).unwrap();
        match damage {
            "empty" => fs::write(a.file(), "").unwrap(),
            "cut" => fs::write(a.file(), &text[..text.len() / 2]).unwrap(),
            "mode" => fs::set_permissions(a.file(), fs::Permissions::from_mode(0o644)).unwrap(),
            "row" => {
                let mut data: Value = load(&a.file()).unwrap();
                data["workers"][0]["stall"] = "no clock".into();
                save(&a.file(), &data).unwrap();
            }
            "folder" => {
                fs::remove_file(a.file()).unwrap();
                fs::create_dir(a.file()).unwrap();
                fs::write(a.file().join("note"), "text").unwrap();
            }
            text => fs::write(a.file(), text).unwrap(),
        }
        let said = a.look(Some("working"));
        assert!(said.contains("alone.json"), "{damage}: {said}");
        a.stalled();
        assert_eq!(a.marks(), 1, "{damage}");
    }
}

/// The line needs its memory, the mark does not.
#[test]
fn a_card_memory_that_cannot_be_saved_still_gives_the_mark() {
    use std::os::unix::fs::PermissionsExt;
    for damage in ["mode", "link", "folder"] {
        let a = Alone::new(false, Value::Null);
        let file = a.ws.join(".slopmeister-config/card.json");
        match damage {
            "mode" => {
                fs::write(&file, "[]").unwrap();
                fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
            }
            "link" => symlink("gone", &file).unwrap(),
            _ => fs::create_dir(&file).unwrap(),
        }
        let said = a.stalled();
        assert_eq!((a.marks(), a.line().as_str()), (1, ""), "{damage}: {said}");
        let file = file.to_str().unwrap();
        assert!(said.contains(file), "{damage}: {said}");
        a.look(Some("working"));
        assert_eq!(a.marks(), 1, "{damage}");
    }
}

#[test]
fn a_lost_memory_leaves_no_line_behind() {
    let a = Alone::new(false, Value::Null);
    a.stalled();
    assert!(a.line().starts_with(LINE), "{}", a.line());
    fs::remove_file(a.file()).unwrap();
    a.went_on();
    a.look(Some("working"));
    assert_eq!((a.marks(), a.line().as_str()), (1, ""));
}

/// An app that just started can show no worker at all for a moment.
#[test]
fn an_empty_answer_of_the_app_forgets_no_worker() {
    let a = Alone::new(false, Value::Null);
    a.stalled();
    a.run(json!([]));
    a.later(16);
    a.look(Some("working"));
    assert_eq!(a.marks(), 1, "nothing changed, so there is no second alarm");
    a.went_on();
    a.look(Some("working"));
    assert_eq!(a.line(), "");
}
