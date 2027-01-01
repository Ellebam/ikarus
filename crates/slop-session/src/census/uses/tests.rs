use super::{
    Count, count,
    join::{read, report},
    lists::{KINDS, Kind, Lists, Name},
    shell,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, ops::Range, os::unix::fs::PermissionsExt, path::Path};

const SECRET: &str = "private-canary";

fn lists() -> Lists {
    let ikarus = json!({
        "commands": [
            {"words":["mail","send"],"on":["mac","linux"]},
            {"words":["mail","wait"],"on":["mac","linux"]},
            {"words":["mainframe","search"],"on":["mac","linux"]},
            {"words":["mainframe","sweep"],"on":["linux"]},
            {"words":["doctor"],"on":["mac","linux"]},
            {"words":["hook","guard"],"on":["mac","linux"]},
            {"words":["hook","state"],"on":["mac","linux"]},
            {"words":["meter","run"],"on":["mac","linux"]},
            {"words":["op","run"],"on":["mac","linux"]},
            {"words":["action","jira-write"],"on":["mac","linux"]},
            {"words":["hologram","build"],"on":["mac","linux"]},
        ],
        "old": [
            {"old":"cellar","now":"mainframe"},
            {"old":"bloom","now":"hologram"},
            {"old":"doctor --cellar","now":"doctor --mainframe"},
        ],
        "programs": [
            {"program":"op","word":"","now":"op"},
            {"program":"slop-cellar","word":"","now":"cellar"},
            {"program":"printer","word":"build","now":"hologram build"},
        ],
        "hooks": [{"calls":["~/.local/bin/ikarus hook guard"]},{"calls":["~/.claude/state.sh end"]}],
    });
    let orca = json!({"commands":[
        {"path":["status"],"aliases":[]},
        {"path":["orchestration","send"],"aliases":[]},
        {"path":["orchestration","check"],"aliases":[["orchestration","read"]]},
        {"path":["worktree","ps"],"aliases":[]},
    ]});
    Lists::new(&ikarus, &orca).unwrap()
}

fn span() -> Range<i128> {
    let day = |text| crate::census::stamp(text, true).unwrap();
    day("2026-01-01")..day("2026-01-31")
}

/// The commands that a text runs, with a mark for a clear end.
fn names(text: &str) -> Vec<String> {
    let found = shell::uses(text, &lists()).into_iter();
    let names = found.filter_map(|found| match found.name {
        Name::Listed(_, name, old) if old.is_empty() => Some(name),
        Name::Listed(_, name, old) => Some(format!("{name} ({})", old.join(", "))),
        Name::Unknown(kind, _, old) if old.is_empty() => Some(format!("unknown {kind:?}")),
        Name::Unknown(kind, _, old) => Some(format!("unknown {kind:?} ({})", old.join(", "))),
        Name::Skill(_) | Name::Asked => None,
    });
    names.collect()
}

#[test]
fn the_shell_reader_finds_each_command_and_no_text() {
    for (text, expected) in [
        ("ikarus mail send --to x", vec!["mail send"]),
        (
            "cd /a && ~/.local/bin/ikarus --json mail send | jq .",
            vec!["mail send"],
        ),
        (
            "slop cellar search a",
            vec!["mainframe search (slop, cellar)"],
        ),
        (
            "slop-cellar search a",
            vec!["mainframe search (slop-cellar)"],
        ),
        ("printer build a", vec!["hologram build (printer)"]),
        (
            "printer private-canary; printer",
            vec!["unknown Ikarus (printer)", "unknown Ikarus (printer)"],
        ),
        // The program of 1Password has the same name.
        ("op item get; op --version", vec![]),
        ("ikarus doctor --cellar", vec!["doctor (doctor --cellar)"]),
        ("ikarus doctor --mainframe", vec!["doctor"]),
        (
            "orca-ide orchestration read --run x",
            vec!["orchestration check"],
        ),
        ("orca --environment far status", vec!["status"]),
        // Orca leaves this one out of its own list.
        ("orca bot item set 1 --ask x", vec!["bot item set"]),
        // Text, comments and here documents run nothing.
        (
            "echo 'ikarus mail send' \"orca status\" # ikarus doctor",
            vec![],
        ),
        (
            "cat <<'E' > f\nikarus mail send\nE\nikarus doctor",
            vec!["doctor"],
        ),
        ("bash <<E\nikarus mail send\nE", vec!["mail send"]),
        ("rg 'ikarus mail send|orca status' docs", vec![]),
        (
            "echo \"a; ikarus mail send\"; ikarus doctor",
            vec!["doctor"],
        ),
        ("echo it\\'s; ikarus doctor", vec!["doctor"]),
        ("echo \"a\\\"; ikarus mail send\"", vec![]),
        ("echo \"\\$(ikarus mail send)\"", vec![]),
        (
            "echo a#b; ikarus doctor # ; orca status\norca status",
            vec!["doctor", "status"],
        ),
        ("ikarus mail \\\n  send", vec!["mail send"]),
        ("ikarus mail &>/dev/null send", vec!["mail send"]),
        ("ikarus mail 2>&1 >f send <in", vec!["mail send"]),
        ("ikarus mail 2 send", vec!["unknown Ikarus"]),
        (
            "cat <<-\\E <<<word\n\tikarus doctor\n\tE\norca status",
            vec!["status"],
        ),
        (
            "cat <<A <<B; ikarus doctor\norca status\nA\norca status\nB\nikarus mail wait",
            vec!["doctor", "mail wait"],
        ),
        ("cat <<E\nikarus doctor", vec![]),
        ("a-b=c ikarus doctor; =c ikarus doctor", vec![]),
        // Commands in commands.
        (
            "x=\"$(ikarus mail wait)\"; `orca status`",
            vec!["mail wait", "status"],
        ),
        (
            "bash -lc 'ikarus doctor; orca status'",
            vec!["doctor", "status"],
        ),
        ("ssh -o A=b host 'ikarus mail send'", vec!["mail send"]),
        ("ssh host ikarus mail send", vec!["mail send"]),
        ("timeout 5 env A=b ikarus doctor", vec!["doctor"]),
        (
            "op run --env-file=x -- ikarus mail send",
            vec!["op run (op)", "mail send"],
        ),
        ("for a in 1 2; do ikarus doctor; done", vec!["doctor"]),
        (
            "if ! ikarus doctor 2>/dev/null; then exit 1; fi",
            vec!["doctor"],
        ),
        ("ikarus doctor \\\n  --mainframe", vec!["doctor"]),
        ("bash -c 'orca status' ikarus doctor", vec!["status"]),
        ("env ikarus mail send 'orca status'", vec!["mail send"]),
        ("'ikarus doctor' x", vec![]),
        // Only the program that is started counts, not its arguments.
        ("timeout -s 9 5 grep 'ikarus mail send' f", vec![]),
        ("sudo echo ikarus mail send", vec![]),
        ("xargs -n 1 rg 'ikarus doctor'", vec![]),
        ("env FOO='x; ikarus mail send' true", vec![]),
        ("ssh host echo 'ikarus doctor'", vec![]),
        (
            "command -v ikarus orca; command ikarus doctor",
            vec!["doctor"],
        ),
        ("sudo -u me nice -n 5 ikarus doctor", vec!["doctor"]),
        ("xargs -I {} ikarus mail send {}", vec!["mail send"]),
        ("timeout --kill-after=3 5m ikarus doctor", vec!["doctor"]),
        ("bash -euo pipefail -c 'ikarus doctor' x", vec!["doctor"]),
        ("bash run.sh -c 'ikarus doctor'", vec![]),
        (
            "eval 'ikarus mail' send; eval 'orca status'",
            vec!["mail send", "status"],
        ),
        ("ssh -p 22 host 'cd /x; ikarus doctor'", vec!["doctor"]),
        (
            "ikarus --json private-canary; orca --json private-canary",
            vec!["unknown Ikarus", "unknown Orca"],
        ),
        // Variables.
        ("O=orca; ${O} status", vec!["status"]),
        ("echo ${A:-$(ikarus doctor)}", vec!["doctor"]),
        (
            "O=/Applications/Orca.app/bin/orca\n\"$O\" status",
            vec!["status"],
        ),
        (
            "O='orca orchestration'; $O send",
            vec!["orchestration send"],
        ),
        ("\"$orca_cli\" worktree ps --json", vec!["worktree ps"]),
        ("$other status", vec![]),
        // Words in no list.
        (
            "ikarus private-canary x; orca private-canary",
            vec!["unknown Ikarus", "unknown Orca"],
        ),
        ("ikarus mail", vec!["unknown Ikarus"]),
        (
            "ikarus mail send --help; ikarus help; ikarus --version",
            vec![],
        ),
        ("'ikarus mail send'", vec!["mail send"]),
    ] {
        assert_eq!(names(text), expected, "{text}");
    }
    // A made-up text cannot end the program.
    for deep in [
        "$(",
        "env ",
        "O='$O a'; $O ",
        "bash -c '",
        "bash <<E\n",
        "eval ",
    ] {
        assert!(names(&deep.repeat(50_000)).is_empty(), "{deep}");
    }
    assert!(names(&"op run -- ".repeat(50_000)).len() < 20);
}

#[test]
fn only_a_command_alone_fails_and_only_a_shown_end_is_good() {
    let ends = |text: &str| {
        let found = shell::uses(text, &lists()).into_iter();
        found.map(|f| (f.alone, f.shown)).collect::<Vec<_>>()
    };
    assert_eq!(ends("cd x && ikarus doctor"), [(true, true)]);
    assert_eq!(
        ends("ikarus doctor && orca status"),
        [(false, true), (false, true)]
    );
    assert_eq!(
        ends("ikarus doctor; orca status"),
        [(false, false), (true, true)]
    );
    assert_eq!(
        ends("set -e\nikarus doctor; orca status"),
        [(false, false), (false, true)]
    );
    assert_eq!(ends("bash -lc 'ikarus doctor'"), [(true, true)]);
    assert_eq!(ends("ls; ikarus doctor && cd x"), [(true, true)]);
    for text in [
        "ikarus doctor & orca status",
        "set -u\nikarus doctor; orca status",
        "ikarus doctor; orca status -e",
    ] {
        assert_eq!(ends(text), [(false, false), (true, true)], "{text}");
    }
    assert_eq!(ends("ikarus doctor | head"), [(false, false)]);
    assert_eq!(ends("ikarus doctor || true"), [(true, false)]);
}

fn write(path: &Path, rows: &[Value]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let text: String = rows.iter().map(|row| format!("{row}\n")).collect();
    fs::write(path, text).unwrap();
}

fn claude(id: &str, day: u8, name: &str, input: Value) -> Value {
    json!({"type":"assistant","timestamp":format!("2026-01-{day:02}T00:00:00Z"),"cwd":SECRET,
        "message":{"id":id,"model":"sample","content":[{"type":"tool_use","id":id,"name":name,"input":input}]}})
}

fn bash(id: &str, command: &str) -> Value {
    claude(
        id,
        2,
        "Bash",
        json!({"command":command,"description":SECRET}),
    )
}

fn end(id: &str, failed: bool) -> Value {
    json!({"type":"user","timestamp":"2026-01-02T00:00:01Z","message":{"content":[
        {"type":"tool_result","tool_use_id":id,"is_error":failed,"content":SECRET}]}})
}

fn says(text: &str) -> Value {
    json!({"type":"user","timestamp":"2026-01-02T00:00:02Z","message":{"content":text}})
}

/// The result of one home as it is printed.
fn result(home: &Path, computer: &str) -> Value {
    // The reader refuses links, and the macOS temp folder lies behind one.
    let home = home.canonicalize().unwrap();
    let lists = lists();
    let part = count(&home, &lists, &span());
    report(
        ["2026-01-01", "2026-01-31"],
        &BTreeMap::from([(computer, part)]),
        &lists,
    )
}

/// Used, failed and unclear.
fn three(value: &Value) -> [u64; 3] {
    ["used", "failed", "unclear"].map(|key| value[key].as_u64().unwrap_or_default())
}

#[test]
fn claude_calls_count_once_with_helpers_and_without_copies() {
    let home = tempfile::tempdir().unwrap();
    let logs = home.path().join(".claude/projects/demo");
    let first = [
        says("private-canary"),
        bash("t1", "ikarus mail send --to private-canary"),
        end("t1", false),
        bash("t2", "slop cellar search private-canary"),
        end("t2", true),
        bash("t3", "ikarus doctor; orca status"),
        end("t3", true),
        bash("t4", "ikarus private-canary"),
        bash("t6", "ikarus hook state"),
        end("t6", false),
        claude("t7", 2, "Bash", json!({"description":SECRET})),
        claude("t9", 2, "Skill", json!({"args":SECRET})),
        bash("t10", "slop private-canary"),
        end("t10", false),
        bash("t8", "cat /w/.claude/skills/slot/SKILL.md; ls gone"),
        end("t8", true),
        bash("", "ikarus meter run"),
        bash("", "ikarus meter run"),
        // Older than the span, and a copy of it with a new time in the second log.
        claude("old", 1, "Bash", json!({"command":"ikarus mail wait"})),
    ];
    let mut first = first.to_vec();
    // This one still runs in the background.
    first[9]["toolUseResult"] = json!({"backgroundTaskId":SECRET});
    first.last_mut().unwrap()["timestamp"] = "2025-12-01T00:00:00Z".into();
    write(&logs.join("one.jsonl"), &first);
    // A resumed session starts with the old rows, here without the last result.
    let mut second = first[..6].to_vec();
    second.push(claude(
        "old",
        3,
        "Bash",
        json!({"command":"ikarus mail wait"}),
    ));
    second.push(bash("t5", "ikarus mail send"));
    second.push(end("t5", false));
    write(&logs.join("two.jsonl"), &second);
    // A helper has a log of its own, and a copy of its rows can stand in the main log.
    let helper = bash("h1", "ikarus mail send");
    write(
        &logs.join("one/subagents/agent-1.jsonl"),
        &[helper.clone(), end("h1", false)],
    );
    write(&logs.join("three.jsonl"), &[helper]);

    let result = result(home.path(), "mac");
    let used = &result["used"];
    assert_eq!(three(&used["ikarus"]["mail send"]["mac"]), [3, 0, 0]);
    assert_eq!(three(&used["ikarus"]["mainframe search"]["sum"]), [1, 1, 0]);
    assert_eq!(three(&used["old_names"]["cellar"]["mac"]), [1, 1, 0]);
    assert_eq!(three(&used["old_names"]["slop"]["mac"]), [2, 1, 0]);
    assert_eq!(three(&used["ikarus"]["doctor"]["mac"]), [1, 0, 1]);
    assert_eq!(three(&used["orca"]["status"]["mac"]), [1, 1, 0]);
    assert_eq!(three(&used["ikarus"]["hook state"]["mac"]), [1, 0, 1]);
    assert_eq!(three(&used["ikarus"]["meter run"]["mac"]), [2, 0, 2]);
    assert_eq!(three(&used["skills"]["slot"]["mac"]), [1, 0, 1]);
    assert_eq!(result["coverage"]["mac"]["calls_without_text"], 2);
    assert_eq!(three(&result["unknown"]["ikarus"]["mac"]), [2, 0, 1]);
    assert_eq!(three(&result["totals"]["ikarus"]["mac"]), [10, 1, 5]);
    assert_eq!(three(&used["agents"]["claude"]["mac"]), [3, 0, 0]);
    assert!(used["ikarus"].get("mail wait").is_none());
    assert!(
        result["not_used"]["ikarus"]
            .as_array()
            .unwrap()
            .contains(&json!("mail wait"))
    );
    assert_eq!(result["complete"], true);
    assert!(!result.to_string().contains(SECRET));
}

#[test]
fn skills_count_by_name_and_others_only_as_a_number() {
    let home = tempfile::tempdir().unwrap();
    let logs = home.path().join(".claude/projects/demo");
    let typed = |text: &str, second: u8| {
        let mut row = says(text);
        row["timestamp"] = format!("2026-01-03T00:00:{second:02}Z").into();
        row
    };
    write(
        &logs.join("one.jsonl"),
        &[
            claude("s1", 2, "Skill", json!({"skill":"board","args":SECRET})),
            claude("s2", 2, "Skill", json!({"skill":"harvest"})),
            claude("s3", 2, "Skill", json!({"skill":"private-canary"})),
            claude("s4", 2, "Skill", json!({"skill":"private-canary"})),
            claude("s9", 2, "Skill", json!({"skill":"private-canary-2"})),
            claude(
                "s5",
                2,
                "Read",
                json!({"file_path":"/w/.claude/skills/board/SKILL.md"}),
            ),
            claude(
                "s6",
                2,
                "Read",
                json!({"file_path":"/w/assets/skills/board/SKILL.md"}),
            ),
            claude("s7", 2, "mcp__jira_write__run", json!({"args":[SECRET]})),
            claude("s8", 2, "mcp__private_canary__run", json!({})),
            typed(
                "<command-message>dock</command-message>\n<command-name>/dock</command-name>",
                1,
            ),
            typed("<command-name>/private-canary</command-name>", 2),
            // Two sessions at the same time.
            typed("<command-name>/slot</command-name>", 1),
            // The answer to a call of the tool, and a quoted row.
            typed("<command-name>board</command-name>", 3),
            typed("see <command-name>/board</command-name>", 4),
        ],
    );
    let result = result(home.path(), "linux");
    let skills = &result["used"]["skills"];
    assert_eq!(skills["board"]["linux"]["used"], 2);
    assert_eq!(skills["dock"]["linux"]["used"], 2);
    assert_eq!(skills["slot"]["linux"]["used"], 1);
    assert_eq!(skills.as_object().unwrap().len(), 3);
    assert_eq!(result["unknown"]["skills"]["linux"]["used"], 4);
    assert_eq!(result["other_skills"], json!({"linux":2}));
    assert_eq!(
        result["used"]["ikarus"]["action jira-write"]["sum"]["used"],
        1
    );
    assert!(!result.to_string().contains(SECRET));
}

#[test]
fn codex_and_agy_calls_count_by_their_own_rows() {
    let home = tempfile::tempdir().unwrap();
    let at = "2026-01-02T00:00:00Z";
    let item = |payload: Value| json!({"type":"response_item","timestamp":at,"payload":payload});
    let call = |id: &str, command: &str| {
        let arguments = json!({"cmd":command}).to_string();
        item(
            json!({"type":"function_call","name":"exec_command","call_id":id,"arguments":arguments}),
        )
    };
    let script = |id: &str, input: &str| {
        item(json!({"type":"custom_tool_call","name":"exec","call_id":id,"input":input}))
    };
    let output =
        |id: &str, kind: &str, text: &str| item(json!({"type":kind,"call_id":id,"output":text}));
    let direct = |id: &str, command: Value| {
        let arguments = json!({"command":command}).to_string();
        item(json!({"type":"function_call","name":"shell","call_id":id,"arguments":arguments}))
    };
    let (plain, custom) = ("function_call_output", "custom_tool_call_output");
    let rows = [
        json!({"type":"session_meta","timestamp":at,"payload":{"id":"c","cwd":SECRET}}),
        call("c1", "ikarus mail send --to private-canary"),
        output("c1", plain, "Process exited with code 0\nprivate-canary"),
        call("c2", "ikarus mail send"),
        output("c2", plain, "Process exited with code 3\nexit_code=0"),
        call("c3", "ikarus mail send"),
        script(
            "c4",
            "await tools.exec_command({cmd: \"ikarus doctor \\\"private-canary\\\"\"})",
        ),
        output("c4", custom, "{\"exit_code\":1}"),
        script(
            "c5",
            "run({cmd:'orca status'}); run({cmd:`orca worktree ps`}); run({cmd: later})",
        ),
        output("c5", custom, "Exit code: 1"),
        script(
            "c6",
            "await tools.mcp__jira_write__run({args:[\"private-canary\"]})",
        ),
        item(json!({"type":"message","role":"user","content":[
            {"type":"input_text","text":"<skill>\n<name>board</name>\nprivate-canary</skill>"}]})),
        item(json!({"type":"message","role":"assistant","content":[]})),
        direct(
            "s1",
            json!(["bash", "-lc", "ikarus hook state; ikarus meter run 'it'"]),
        ),
        direct(
            "s2",
            json!(["orca", "orchestration", "send", "it's private-canary"]),
        ),
        direct("s3", Value::Null),
        json!({"type":"event_msg","timestamp":at,"payload":{"type":"exec_command_end","command":"ikarus mail send"}}),
    ];
    let logs = home.path().join(".codex/sessions/2026");
    write(&logs.join("rollout-1.jsonl"), &rows);
    write(
        &logs.join("rollout-2.jsonl"),
        &[
            json!({"type":"session_meta","timestamp":at,"payload":{"id":"d","source":{"subagent":{}}}}),
            rows[1].clone(),
            call("d1", "cat /w/.agents/skills/dock/SKILL.md"),
        ],
    );

    // A patch and an answer hold text and run nothing. A session without an answer failed.
    let says = |role: &str| {
        let text = "<skill>\n<name>board</name>";
        item(json!({"type":"message","role":role,"content":[{"type":"input_text","text":text}]}))
    };
    let patch = json!({"type":"custom_tool_call","name":"apply_patch","call_id":"p1",
        "input":"cmd: \"ikarus mail send\""});
    write(
        &logs.join("rollout-3.jsonl"),
        &[item(patch), says("assistant")],
    );
    write(&logs.join("rollout-4.jsonl"), &[says("developer")]);

    let root = home.path().join(".gemini/antigravity-cli");
    let ids = [1, 2, 3, 4].map(|n| format!("00000000-0000-4000-8000-00000000000{n}"));
    let step = json!({"type":"PLANNER_RESPONSE","created_at":at,"step_index":4,"tool_calls":[
        {"name":"run_command","args":{"CommandLine":"ikarus mail send private-canary"}},
        {"name":"view_file","args":{"AbsolutePath":"/w/.agents/skills/dock/SKILL.md"}}]});
    let hidden = json!({"type":"PLANNER_RESPONSE","created_at":at,"step_index":5,
        "tool_calls":[{"name":"run_command","args":{}}]});
    for id in &ids[..2] {
        let log = format!("brain/{id}/.system_generated/logs/transcript_full.jsonl");
        // The log can hold a step twice.
        write(
            &root.join(log),
            &[step.clone(), step.clone(), hidden.clone()],
        );
    }
    let silent = json!({"type":"USER_INPUT","created_at":at,"step_index":0});
    write(
        &root.join(format!(
            "brain/{}/.system_generated/logs/transcript_full.jsonl",
            ids[2]
        )),
        &[silent],
    );
    store(&root, &ids);

    let result = result(home.path(), "mac");
    let used = &result["used"];
    assert_eq!(three(&used["ikarus"]["mail send"]["mac"]), [5, 1, 3]);
    assert_eq!(three(&used["ikarus"]["doctor"]["mac"]), [1, 1, 0]);
    assert_eq!(three(&used["orca"]["status"]["mac"]), [1, 0, 1]);
    assert_eq!(three(&used["orca"]["worktree ps"]["mac"]), [1, 0, 1]);
    assert_eq!(
        three(&used["ikarus"]["action jira-write"]["mac"]),
        [1, 0, 1]
    );
    assert_eq!(used["skills"]["board"]["mac"]["used"], 1);
    assert_eq!(used["skills"]["dock"]["mac"]["used"], 3);
    assert_eq!(result["coverage"]["mac"]["calls_without_text"], 4);
    for (kind, name) in [
        ("ikarus", "hook state"),
        ("ikarus", "meter run"),
        ("orca", "orchestration send"),
    ] {
        assert_eq!(three(&used[kind][name]["mac"]), [1, 0, 1], "{name}");
    }
    // A helper is no session of its own. An old conversation without a log is not missed.
    assert_eq!(three(&used["agents"]["codex"]["mac"]), [3, 1, 0]);
    assert_eq!(three(&used["agents"]["agy"]["mac"]), [2, 1, 0]);
    assert_eq!(result["coverage"]["mac"]["unread_files"], 0);
    assert!(!result.to_string().contains(SECRET));
}

/// The list of agy with a main conversation, a helper and an old one.
fn store(root: &Path, ids: &[String; 4]) {
    let db = root.join("conversation_summaries.db");
    let [main, helper, silent, old] = ids;
    let connection = rusqlite::Connection::open(&db).unwrap();
    connection
        .execute_batch(&format!(
            "CREATE TABLE conversation_summaries(conversation_id TEXT PRIMARY KEY,
            parent_conversation_id TEXT,workspace_uris TEXT,last_modified_time TEXT);
            INSERT INTO conversation_summaries VALUES ('{main}','','[]','2026-01-02T00:00:00Z'),
            ('{helper}','{main}','[]','2026-01-02T00:00:00Z'),
            ('{silent}','','[]','2025-01-02T00:00:00Z'),('{old}','','[]','2025-01-02T00:00:00Z')"
        ))
        .unwrap();
    drop(connection);
    for path in [root, &*db] {
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn what_could_not_be_seen_is_not_called_unused() {
    let home = tempfile::tempdir().unwrap();
    let put = |path: &str, text: &str| {
        let path = home.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    put(
        ".config/systemd/user/a.service",
        "[Service]\nExecStart=\"%h/slop\" meter run\n",
    );
    put(
        "Library/LaunchAgents/b.plist",
        "<key>Label</key><string>x</string><key>ProgramArguments</key><array><string>/b/ikarus</string><string>mail</string><string>wait</string></array>",
    );
    put(".claude/state.sh", "#!/bin/sh\nexec ikarus hook state\n");
    put(
        ".config/systemd/user/c.service",
        "ExecStart=%h/bin/sync all\nExecStart=/bin/sh '%h/My Files/x.sh'\n",
    );
    put("bin/sync", "#!/bin/sh\nikarus mainframe search\n");
    put("My Files/x.sh", "#!/bin/sh\norca worktree ps\n");
    put(
        ".config/systemd/user/other.timer",
        "ExecStart=ikarus doctor\n",
    );
    // A pipe would never end.
    let pipe = home.path().join("Library/LaunchAgents/pipe.plist");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    fs::create_dir_all(home.path().join(".codex")).unwrap();
    std::os::unix::fs::symlink("gone", home.path().join(".codex/sessions")).unwrap();
    let result = result(home.path(), "mac");
    let seen = result["not_seen"].as_object().unwrap();
    let names: Vec<_> = seen.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "agents codex",
            "ikarus hook guard",
            "ikarus hook state",
            "ikarus mail wait",
            "ikarus mainframe search",
            "ikarus mainframe sweep",
            "ikarus meter run",
            "old_names slop",
            "orca worktree ps",
        ]
    );
    let unused = result["not_used"]["ikarus"].as_array().unwrap();
    assert!(unused.contains(&json!("doctor")) && !unused.contains(&json!("meter run")));
    assert_eq!(
        result["not_used"]["agents"],
        json!(["agy", "claude", "opencode"])
    );
    assert_eq!(result["complete"], false);
}

#[test]
fn a_lost_file_and_a_broken_row_are_numbers_and_the_rest_counts() {
    let home = tempfile::tempdir().unwrap();
    let logs = home.path().join(".claude/projects/demo");
    write(&logs.join("one.jsonl"), &[bash("t1", "ikarus doctor")]);
    let whole = result(home.path(), "mac");
    assert_eq!(whole["complete"], true);
    fs::write(
        logs.join("two.jsonl"),
        format!("private-canary\n{}\n{{\"open", bash("t2", "ikarus doctor")),
    )
    .unwrap();
    let broken = result(home.path(), "mac");
    assert_eq!(broken["complete"], false);
    fs::write(
        logs.join("two.jsonl"),
        format!("{}\n", bash("t2", "ikarus doctor")),
    )
    .unwrap();
    let lost = logs.join("three.jsonl");
    fs::write(&lost, "private-canary").unwrap();
    fs::set_permissions(&lost, fs::Permissions::from_mode(0o000)).unwrap();
    let result = result(home.path(), "mac");
    assert_eq!(result["used"]["ikarus"]["doctor"]["mac"]["used"], 2);
    // A call without a time belongs to no day.
    let mut undated = bash("t3", "ikarus doctor");
    undated.as_object_mut().unwrap().remove("timestamp");
    fs::write(logs.join("two.jsonl"), format!("{undated}\n{undated}\n")).unwrap();
    let without = self::result(home.path(), "mac");
    assert_eq!(without["coverage"]["mac"]["calls_without_time"], 2);
    assert_eq!(without["used"]["ikarus"]["doctor"]["mac"]["used"], 1);
    assert_eq!(broken["used"], result["used"]);
    assert_eq!(broken["coverage"]["mac"]["skipped_rows"], 1);
    assert_eq!(result["coverage"]["mac"]["unread_files"], 1);
    assert_eq!(result["coverage"]["mac"]["logs_read"], 2);
    assert_eq!(result["complete"], false);
    assert!(!result.to_string().contains(SECRET));
}

#[test]
fn two_computers_add_up_and_a_changed_file_is_refused() {
    let home = tempfile::tempdir().unwrap();
    let logs = home.path().join(".claude/projects/demo");
    write(
        &logs.join("one.jsonl"),
        &[
            bash("t1", "ikarus doctor"),
            end("t1", true),
            bash("t2", "orca status"),
        ],
    );
    write(
        &logs.join("two.jsonl"),
        &[claude("t3", 2, "Skill", json!({"skill":"private-canary"}))],
    );
    let lists = lists();
    // Only the other computer has this service.
    let unit = home.path().join(".config/systemd/user/a.service");
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    fs::write(&unit, "ExecStart=ikarus meter run\n").unwrap();
    let linux = result(home.path(), "linux");
    fs::remove_file(&unit).unwrap();
    assert!(
        result(home.path(), "mac")["not_seen"]
            .get("ikarus meter run")
            .is_none()
    );
    let file = home.path().join("linux.json");
    let add = |value: &Value| {
        fs::write(&file, value.to_string()).unwrap();
        read(&file, &span(), &lists).map_err(|error| error.to_string())
    };
    let (computer, part) = add(&json!({"v":1,"ok":true,"result":linux})).ok().unwrap();
    assert_eq!(computer, "linux");
    let here = count(&home.path().canonicalize().unwrap(), &lists, &span());
    let parts = BTreeMap::from([(computer, part), ("mac", here)]);
    let both = report(["2026-01-01", "2026-01-31"], &parts, &lists);
    let doctor = &both["used"]["ikarus"]["doctor"];
    assert_eq!(doctor["linux"], json!({"used":1,"failed":1,"unclear":0}));
    assert_eq!(doctor["sum"], json!({"used":2,"failed":2,"unclear":0}));
    assert_eq!(both["computers"], json!(["linux", "mac"]));
    assert_eq!(both["other_skills"], json!({"linux":1,"mac":1}));
    assert!(both["not_seen"]["ikarus meter run"].is_string());
    assert!(!both.to_string().contains(SECRET));

    // A name that is in no list here counts as unknown and is not shown.
    let mut other = linux.clone();
    let names = other["used"]["orca"].as_object_mut().unwrap();
    let row = names.remove("status").unwrap();
    names.insert(SECRET.into(), row);
    let (_, part) = add(&other).ok().unwrap();
    assert_eq!(
        part.unknown[&Kind::Orca],
        Count {
            used: 1,
            failed: 0,
            unclear: 1
        }
    );
    let text = report(
        ["2026-01-01", "2026-01-31"],
        &BTreeMap::from([("linux", part)]),
        &lists,
    );
    assert!(!text.to_string().contains(SECRET));

    let refused = |path: &str, value: Value, error: &str| {
        let mut changed = linux.clone();
        *changed.pointer_mut(path).unwrap() = value;
        assert_eq!(add(&changed).err().as_deref(), Some(error), "{path}");
    };
    let sum = "the numbers in --add do not add up";
    // These numbers add up, but sums with them would not fit.
    let mut large = linux.clone();
    for place in ["unknown/skills", "totals/skills"] {
        for of in ["linux", "sum"] {
            let number = large.pointer_mut(&format!("/{place}/{of}/used"));
            *number.unwrap() = u64::MAX.into();
        }
    }
    assert_eq!(add(&large).err().as_deref(), Some(sum));
    refused("/used/ikarus/doctor/linux/used", 7.into(), sum);
    refused("/used/ikarus/doctor/sum/used", 7.into(), sum);
    refused("/used/ikarus/doctor/linux/failed", 0.into(), sum);
    refused("/unknown/ikarus/linux/used", 7.into(), sum);
    refused("/totals/skills/linux/used", 7.into(), sum);
    refused("/coverage/linux/opencode_sessions", 7.into(), sum);
    refused("/coverage/linux/unread_files", u64::MAX.into(), sum);
    refused("/other_skills", json!({"linux":1,"private-canary":1}), sum);
    refused("/coverage/linux/sources/claude", SECRET.into(), sum);
    refused(
        "/span/1",
        "2026-01-30".into(),
        "--add has another span of days",
    );
    refused(
        "/computers",
        json!(["linux", "mac"]),
        "--add takes the result of one computer",
    );
    refused(
        "/computers/0",
        SECRET.into(),
        "--add takes the result of one computer",
    );
    refused("/list", SECRET.into(), "--add is no result of --used");
    refused("/other_skills", json!({"private-canary":1}), sum);
}

#[test]
fn every_kind_has_names_and_every_delivered_skill_its_old_one() {
    let lists = lists();
    for (kind, label) in KINDS {
        assert!(!lists.names[&kind].is_empty(), "{label}");
    }
    assert_eq!(lists.skill("harvest"), Name::Skill("dock".into()));
    assert!(Lists::new(&json!({}), &json!({})).is_err());
}

#[test]
fn open_code_counts_by_sessions_and_says_so() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let folder = home.join(".local/share/opencode");
    fs::create_dir_all(&folder).unwrap();
    let db = folder.join("opencode.db");
    let milliseconds = |day: &str| crate::census::stamp(day, true).unwrap() / 1_000_000;
    let store = rusqlite::Connection::open(&db).unwrap();
    store
        .execute_batch(
            "CREATE TABLE session(id TEXT,parent_id TEXT,time_created INT,time_updated INT)",
        )
        .unwrap();
    let add = |from: &str, to: &str, parent: &str| {
        store
            .execute_batch(&format!(
                "INSERT INTO session VALUES ('private-canary',{parent},{},{})",
                milliseconds(from),
                milliseconds(to)
            ))
            .unwrap();
    };
    add("2025-12-01", "2025-12-02", "NULL");
    add("2026-01-31", "2026-02-02", "NULL");
    add("2026-01-02", "2026-01-02", "'private-canary'");
    for path in [&folder, &db] {
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let before = result(&home, "mac");
    assert!(
        before["not_used"]["agents"]
            .as_array()
            .unwrap()
            .contains(&json!("opencode"))
    );
    assert_eq!(before["coverage"]["mac"]["sources"]["opencode"], "present");
    // An older session that goes on, and a new one.
    add("2025-12-01", "2026-01-02", "NULL");
    add("2026-01-03", "2026-02-02", "NULL");
    let result = result(&home, "mac");
    assert_eq!(
        three(&result["used"]["agents"]["opencode"]["mac"]),
        [2, 0, 2]
    );
    assert_eq!(result["coverage"]["mac"]["opencode_sessions"], 2);
    assert!(!result.to_string().contains(SECRET));
}
