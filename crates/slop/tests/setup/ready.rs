use super::*;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

const PROGRAMS: [&str; 6] = ["claude", "codex", "agy", "opencode", "gh", "glab"];

/// Runs the doctor with a search path that holds the made-up programs and Git, so no real program is asked.
fn doctor(t: &Setup, made: &Path) -> String {
    let mut cmd = t.cmd(&t.slop);
    cmd.arg("doctor")
        .env("PATH", made)
        .env("NO_PROXY", "example.invalid");
    t.run(cmd, "", "")
}

fn made(t: &Setup) -> PathBuf {
    let made = t.root.join("made");
    fs::create_dir(&made).unwrap();
    symlink("/usr/bin/git", made.join("git")).unwrap();
    made
}

/// The app runs the same list in fork/test/ready.test.mjs, so both say the same.
#[test]
fn doctor_reads_the_state_of_each_made_up_program_as_the_app_does() {
    let list: serde_json::Value =
        serde_json::from_str(include_str!("../../../../fork/test/ready-cases.json")).unwrap();
    let mut rounds: BTreeMap<&str, Vec<&serde_json::Value>> = BTreeMap::new();
    for case in list["cases"].as_array().unwrap() {
        rounds
            .entry(case["program"].as_str().unwrap())
            .or_default()
            .push(case);
    }
    assert_eq!(rounds.len(), PROGRAMS.len());
    let t = minimal();
    let made = made(&t);
    for n in 0..rounds.values().map(Vec::len).max().unwrap() {
        for (program, cases) in &rounds {
            let file = made.join(program);
            let _ = fs::remove_file(&file);
            if let Some(script) = cases.get(n).and_then(|case| case["script"].as_str()) {
                write_program(&file, format!("#!/bin/sh\n{script}\n"), 0o700);
                // macOS checks a new program at its first start, and the doctor waits only a few seconds.
                let _ = Command::new(&file).output();
            }
        }
        let report = doctor(&t, &made);
        for (program, cases) in &rounds {
            let Some(case) = cases.get(n) else { continue };
            let state = case["state"].as_str().unwrap().replace('-', " ");
            let wanted = if case["checked"] == false {
                format!("state:{program}: {state}, not checked")
            } else {
                format!("state:{program}: {state}")
            };
            assert!(
                report.lines().any(|line| line == wanted),
                "{program} {}: {wanted}\n{report}",
                case["what"]
            );
        }
        assert!(!report.contains("made@example.invalid"), "{report}");
    }
}

#[test]
fn doctor_asks_side_by_side_and_one_that_hangs_holds_up_no_other() {
    let t = minimal();
    let made = made(&t);
    for program in PROGRAMS {
        write_program(
            &made.join(program),
            "#!/bin/sh\nPATH=/usr/bin:/bin\necho '{\"loggedIn\":true} Signed in Logged in to'\nsleep 30\n",
            0o700,
        );
    }
    write_program(
        &made.join("codex"),
        "#!/bin/sh\necho 'Not logged in'\nexit 1\n",
        0o700,
    );
    // Its answer counts below, and the first start of a new program on macOS can outlast the doctor.
    let _ = Command::new(made.join("codex")).output();
    let start = Instant::now();
    let report = doctor(&t, &made);
    // One after the other takes more than 30 seconds, side by side as long as glab may take.
    assert!(
        start.elapsed() < Duration::from_secs(25),
        "{:?}",
        start.elapsed()
    );
    assert!(
        report.lines().any(|l| l == "state:codex: signed out"),
        "{report}"
    );
    for program in PROGRAMS.iter().filter(|p| **p != "codex") {
        assert!(
            report
                .lines()
                .any(|l| l == format!("state:{program}: no answer")),
            "{program}\n{report}"
        );
    }
}
