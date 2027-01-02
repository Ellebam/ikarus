//! One whole job with stand-ins for the app, the agents and GitHub. Each round cuts every command of
//! the job once, right when it calls an outside program for the nth time, and then repeats it.
//! `task test:job` runs all rounds. These variables choose others.
//! - `JOB_FROM` and `JOB_TO` name the first and the last round.
//! - `JOB_THREADS` says how many run at the same time.
//! - `JOB_SAVES` names a system call that gives a file its name or takes it away, such as `renameat`. Each
//!   command then ends right before its nth such call. This needs Linux with `strace`.
use super::{gates::freeze, *};
use std::os::unix::process::ExitStatusExt;

const NAME: &str = "slopmeister-job";
/// Counts the calls of the command and ends it at the one that `cut` names. The program that it
/// called goes on, as it does when somebody kills only the command.
const STEP: &str = r#"#!/bin/sh
if [ -e "$HOME/main" ]; then
    echo "${0##*/} $1 $2" >>"$HOME/steps"
    if [ -e "$HOME/cut" ] && [ "$(wc -l <"$HOME/steps")" -ge "$(cat "$HOME/cut")" ]; then
        rm -f "$HOME/cut" && kill -9 "$(cat "$HOME/main")"
    fi
fi
"#;
/// Git knows the repository under its address at GitHub and uses the one beside it.
const GIT: &str = r#"case "$1 $2" in
'remote get-url') echo https://github.com/example/demo.git; exit ;;
'push --no-follow-tags')
    for ref in "$@"; do :; done
    unset GIT_CONFIG_COUNT
    exec REAL push -q origin "$ref" ;;
esac
exec REAL "$@"
"#;
/// The app keeps the number of each mail.
const ORCA: &str = r#"last=
for a in "$@"; do
    [ "$last" != --retry-request ] || echo "$a" >>"$HOME/numbers"
    last=$a
done
exec node "$TEST_ORCA" "$@"
"#;
/// Codex is the worker in its tab and also the reviewer.
const CODEX: &str = r#"case "$*" in *exec*) ;; *) echo agent >>"$HOME/../state/calls"; exit ;; esac
printf 'OpenAI Codex v0.177.1\n--------\nworkdir: .\nmodel: gpt-6.2-sol\nreasoning effort: high\n--------\n' >&2
echo '{"passed":true}'
"#;
/// GitHub keeps one pull request and the head that was pushed.
const PULLS: &str = r#"for a in "$@"; do case "$a" in --title=*) title=${a#--title=} ;; --body=*) body=${a#--body=} ;; esac; done
case "$1 $2" in
'repo view') echo '{"nameWithOwner":"example/demo","defaultBranchRef":{"name":"main"}}'; exit ;;
'pr list')
    if [ -e "$HOME/pr" ]; then
        printf '[{"number":1,"state":"OPEN","url":"https://github.com/example/demo/pull/1","headRefOid":"%s","headRefName":"slopmeister-job","baseRefName":"main","headRepository":{"nameWithOwner":"example/demo"},"title":"Test","body":"Text"}]' \
            "$(REAL --git-dir="$TEST_REMOTE" rev-parse refs/heads/slopmeister-job)"
    else echo '[]'; fi
    exit ;;
'pr create') echo "$title $body" >>"$HOME/pr"; exit ;;
'pr view') echo '{"mergeable":"MERGEABLE"}'; exit ;;
esac
"#;

struct Job {
    world: World,
    /// The call at which each command ends, and the commands that it ended so far.
    at: usize,
    ended: Vec<String>,
}

impl Job {
    fn new(at: usize) -> Self {
        let mut t = World::new(NAME);
        t.kickoff = "Mode: spine\n\nCheck it.";
        t.env.insert("TEST_TOOL", "codex".into());
        // What a cut command leaves there goes with the test.
        let tmp = t.root.join("tmp");
        t.env.insert("TMPDIR", path(&tmp).into());
        put(
            t.home.join(".config/slop/spine.toml"),
            "[plot.slopmeister.gate]\ncommand=[\"test\",\"-s\",\"change\"]\ntimeout_s=10\n\
             [profile.default.end_reviewer]\nenabled=false\n",
        );
        let remote = t.origin(&t.repo);
        t.env.insert("TEST_REMOTE", path(&remote).into());
        let real = |name: &str| {
            let out = Command::new("sh")
                .args(["-c", &format!("command -v {name}")])
                .output();
            String::from_utf8(out.unwrap().stdout)
                .unwrap()
                .trim()
                .to_owned()
        };
        let git = real("git");
        let gh = super::claims::GH.trim_start_matches("#!/bin/sh\n");
        for (file, text) in [
            (t.tools.join("git"), GIT.replace("REAL", &git)),
            (t.tools.join("gh"), PULLS.replace("REAL", &git) + gh),
            (t.tools.join("orca"), ORCA.into()),
            (t.home.join(".local/bin/codex"), CODEX.into()),
        ] {
            let _ = fs::remove_file(&file);
            executable(file, STEP.to_owned() + &text);
        }
        Self {
            world: t,
            at,
            ended: vec![],
        }
    }
    fn file(&self, name: &str) -> PathBuf {
        self.world.home.join(name)
    }
    /// Runs one command, cuts it, and repeats it in the first of these ways that works.
    fn step(&mut self, cwd: &Path, name: &str, args: &[&str], ways: &[&[&str]]) -> Value {
        let t = &self.world;
        put(self.file("steps"), "");
        put(self.file("cut"), self.at.to_string());
        // Every program that the command started holds this pipe, so its end is the end of all.
        let (mut all, hold) = std::io::pipe().unwrap();
        let mut cmd = t.cmd(cwd, "sh");
        let program = match std::env::var("JOB_SAVES") {
            // Here strace ends the command, and the programs that it calls end nothing.
            Ok(call) => {
                fs::remove_file(self.file("cut")).unwrap();
                format!(
                    "strace -o \"$HOME/saves\" -e trace={call} -e inject={call}:signal=KILL:when={} \"$0\"",
                    self.at
                )
            }
            Err(_) => "\"$0\"".into(),
        };
        cmd.args([
            "-c",
            &format!("echo $$ >\"$HOME/main\"\nexec {program} --json \"$@\" 3>&2"),
            SLOP,
        ])
        .args(args);
        cmd.stderr(hold);
        let out = run_with_input(&mut cmd, text_for(args, t.kickoff));
        drop(cmd);
        let _ = fs::remove_file(self.file("main"));
        let mut said = String::new();
        std::io::Read::read_to_string(&mut all, &mut said).unwrap();
        let saves = fs::read_to_string(self.file("saves")).unwrap_or_default();
        let cut = if saves.is_empty() {
            !self.file("cut").exists()
        } else {
            out.status.signal() == Some(9)
        };
        let _ = fs::remove_file(self.file("cut"));
        if !cut {
            let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
            assert_eq!(v["ok"], true, "{name} {args:?} {v} {said}");
            return v["result"].clone();
        }
        assert_eq!(out.status.signal(), Some(9), "{name} {out:?} {said}");
        let steps = if saves.is_empty() {
            text(self.file("steps"))
        } else {
            saves
        };
        let call = steps
            .lines()
            .filter(|l| !l.starts_with("---"))
            .nth(self.at - 1)
            .unwrap()
            .to_owned();
        self.ended.push(format!("{name}: {call}"));
        let mut refused = vec![];
        for way in ways {
            let v = t.reply(cwd, way);
            if v["ok"] == true {
                return v["result"].clone();
            }
            refused.push(v["error"].clone());
        }
        panic!(
            "{name}, cut at {} ({call}), does not go on: {refused:#?}",
            self.at
        );
    }
}

/// Plays the whole job and returns the commands that were cut.
fn whole_job(at: usize) -> Vec<String> {
    let mut job = Job::new(at);
    let (home, ws, repo) = (
        job.world.home.clone(),
        job.world.ws.clone(),
        job.world.repo.clone(),
    );
    let start = [
        "launch",
        path(&repo),
        "slopmeister",
        NAME,
        "--issue-id",
        "17",
        "--tool",
        "codex",
        "--model",
        "fixture-model",
        "--confirm-timeout",
        "10",
    ];
    let confirm = [
        "launch",
        path(&repo),
        "slopmeister",
        NAME,
        "--confirm",
        "--confirm-timeout",
        "10",
    ];
    let again = [
        "launch",
        path(&repo),
        "slopmeister",
        NAME,
        "--redispatch",
        "--confirm-timeout",
        "10",
    ];
    job.step(&home, "start", &start, &[&start, &confirm, &again]);
    let phase = |job: &Job| read(job.world.config(&ws).join("issue.json"))["phase"].clone();
    if phase(&job) != "claimed" {
        job.world
            .ok(&home, &["claims", "reconcile", "--workspace", path(&ws)]);
    }
    assert_eq!(phase(&job), "claimed");

    let request = "00000000-0000-4000-8000-0000000000aa";
    let mail = [
        "mail",
        "send",
        "--workspace",
        path(&ws),
        "--to",
        "run:run_other1",
        "--subject",
        "test",
        "--body",
        "ready",
        "--wait-ms",
        "0",
        "--retry-request",
        request,
    ];
    job.world
        .env
        .insert("ORCA_TERMINAL_HANDLE", "term_fixture".into());
    job.step(&ws, "mail", &mail, &[&mail]);

    freeze(&job.world, &ws, "one");
    let guide = job.file("guide");
    put(&guide, "### Scenario one: Look at the change\nIt says one.");
    let review = [
        "review",
        "run",
        "--mode",
        "diff",
        "--guide",
        path(&guide),
        "--prompt",
        "Check",
    ];
    job.step(&ws, "review", &review, &[&review]);
    let gate = ["spine", "gate"];
    job.step(&ws, "gate", &gate, &[&gate]);

    job.world.env.remove("ORCA_TERMINAL_HANDLE");
    let calls = job.world.state.join("calls");
    let tabs = || text(&calls).matches("terminal create").count();
    let old = tabs();
    job.step(&home, "restart", &again, &[&again, &confirm]);
    assert!(tabs() > old, "the old worker goes on {:#?}", job.ended);

    let body = job.file("body");
    put(&body, "Text");
    let deliver = ["deliver", "--title", "Test", "--body-file", path(&body)];
    job.step(&ws, "delivery", &deliver, &[&deliver]);
    let head = job.world.git(&ws, &["rev-parse", "HEAD"]);
    let remote = job.world.env["TEST_REMOTE"].clone();
    let sent = job.world.git(
        &home,
        &[
            "--git-dir",
            &remote,
            "rev-parse",
            &format!("refs/heads/{NAME}"),
        ],
    );
    assert_eq!(sent, head);
    assert_eq!(text(job.file("pr")), "Test Text\n", "one pull request");

    // The pull request is merged, which closes the issue, and the agent has ended.
    job.world.git(
        &home,
        &["--git-dir", &remote, "update-ref", "refs/heads/main", &head],
    );
    job.world.git(&repo, &["fetch", "-q", "origin"]);
    put(job.world.state.join("closed"), "");
    fs::remove_file(job.world.state.join("live")).unwrap();
    let close = ["claims", "close", "--workspace", path(&ws)];
    job.step(&home, "ticket", &close, &[&close]);
    assert!(!job.world.state.join("claimed").exists());
    // A gate that failed once leaves its log.
    put(home.join(format!(".slop-gate-{NAME}/failure-1.log")), "red");
    let remove = ["workspace", "remove", path(&ws)];
    job.step(&home, "clean-up", &remove, &[&remove]);

    // A write that was cut before its rename leaves a file with such a name, which nothing reads.
    let writes = std::env::var_os("JOB_SAVES").is_some();
    let names = |dir: PathBuf| {
        let mut names: Vec<_> = dir
            .read_dir()
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|name| !(writes && name.starts_with(".tmp")))
            .collect();
        names.sort();
        names
    };
    let t = &job.world;
    let saved = t.home.join(".local/state/slop");
    for (dir, left) in [
        (repo.join(".worktrees"), &[][..]),
        (saved.join("launch"), &[]),
        (saved.join("launch-refs"), &[]),
        (repo.join(".git/slopmeister-claims"), &["17.lock"]),
        (t.state.clone(), &["calls", "closed", "sent"]),
    ] {
        assert_eq!(names(dir.clone()), left, "{dir:?} {:#?}", job.ended);
    }
    let mut hidden = names(home.clone());
    hidden.retain(|name| name.starts_with('.'));
    assert_eq!(hidden, [".config", ".gitconfig", ".local"]);
    let trees = t.git(&repo, &["worktree", "list", "--porcelain"]);
    assert_eq!(trees.matches("worktree ").count(), 1, "{trees}");
    assert_eq!(t.git(&repo, &["rev-parse", NAME]), head, "the work stays");

    let numbers = text(job.file("numbers"));
    assert!(!numbers.is_empty() && numbers.lines().all(|n| n == request));
    // One tab at a time, and in the last one exactly one agent.
    let (mut open, mut agents) = (false, 0);
    let calls = text(calls);
    for call in calls.lines() {
        match call {
            "terminal create" => {
                assert!(!open, "a second tab\n{calls}");
                (open, agents) = (true, 0);
            }
            "terminal close" => open = false,
            "agent" => {
                agents += 1;
                assert!(open && agents == 1, "a second agent\n{calls}");
            }
            _ => (),
        }
    }
    assert!(open && agents == 1, "no agent\n{calls}");
    job.ended
}

/// Plays these rounds, several at the same time, until one cuts nothing any more or ten have failed.
/// Returns how many commands each round cut.
fn rounds(all: impl Iterator<Item = usize> + Send, threads: usize) -> BTreeMap<usize, usize> {
    let all = std::sync::Mutex::new(all.fuse());
    let ended = std::sync::Mutex::new((BTreeMap::new(), vec![]));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let Some(at) = all.lock().unwrap().next() else {
                        break;
                    };
                    let cut = std::panic::catch_unwind(|| whole_job(at));
                    let (good, wrong) = &mut *ended.lock().unwrap();
                    if let Ok(cut) = cut {
                        println!("{at} cut {}: {}", cut.len(), cut.join(" | "));
                        good.insert(at, cut.len());
                    } else {
                        wrong.push(at);
                    }
                    if wrong.len() > 9 || good.values().any(|cut| *cut == 0) {
                        break;
                    }
                }
            });
        }
    });
    let (good, wrong) = ended.into_inner().unwrap();
    assert!(wrong.is_empty(), "these rounds do not end well: {wrong:?}");
    good
}

#[test]
fn a_whole_job_goes_on_after_a_cut() {
    // Round 1 cuts all eight commands. On 2 January 2027 the others cut the label of the ticket, the
    // push, the pull request and the tabs of start and restart.
    let cut = rounds([1, 8, 30, 56, 61, 91].into_iter(), 4);
    assert!(
        cut.len() == 6 && cut[&1] == 8 && !cut.values().any(|n| *n == 0),
        "choose rounds that cut something: {cut:?}"
    );
}

#[test]
#[ignore = "cuts the job at every call, which takes minutes"]
fn a_whole_job_goes_on_after_every_cut() {
    let number =
        |name: &str, other: usize| std::env::var(name).map_or(other, |v| v.parse().unwrap());
    let (from, to) = (number("JOB_FROM", 1), number("JOB_TO", usize::MAX));
    let cut = rounds(from..=to, number("JOB_THREADS", 4));
    assert_ne!(cut[&from], 0, "the first round cuts nothing");
}
