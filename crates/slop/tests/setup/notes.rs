use super::*;
use std::collections::BTreeMap;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

const QUESTION: &str = "Where should your notes live?";
pub(super) const BOTS: &str = "Do you want bots?";

fn answered(t: &Setup, answers: &[&str]) -> String {
    talk(t, answers, "")
}

/// Runs the set-up in a terminal. Each answer waits for its question, every other one gets Enter.
pub(super) fn talk(t: &Setup, answers: &[&str], bots: &str) -> String {
    let mut cmd = t.cmd("script");
    if cfg!(target_os = "macos") {
        cmd.args(["-q", "/dev/null"]).arg(&t.slop).arg("onboard");
    } else {
        let run = r#""$SLOP" onboard"#;
        cmd.env("SLOP", &t.slop).args(["-qc", run, "/dev/null"]);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // BSD script drops queued input when its stdin closes, so it stays open.
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let (send, chunks) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut chunk = [0; 4096];
        while let Ok(n @ 1..) = stdout.read(&mut chunk) {
            send.send(chunk[..n].to_vec()).unwrap();
        }
    });
    let (mut output, mut seen) = (String::new(), 0);
    let mut answers = answers.iter();
    // Several answers to the question about bots stand between bars.
    let mut bots = bots.split('|');
    loop {
        match chunks.recv_timeout(Duration::from_secs(60)) {
            Ok(chunk) => output.push_str(&String::from_utf8_lossy(&chunk)),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("no known question and no end: {output}");
            }
        }
        let next = [QUESTION, "Enter to finish.", "[y/N]"]
            .into_iter()
            .filter_map(|text| Some((seen + output[seen..].find(text)? + text.len(), text)))
            .min();
        if let Some((end, text)) = next {
            // The question is complete when its last space is there.
            if !output[end..].ends_with(' ') {
                continue;
            }
            seen = output.len();
            let asked = &output[output[..end].rfind('\n').unwrap_or(0)..end];
            let answer = match text {
                QUESTION => answers.next().expect("one question too many"),
                _ if asked.contains(BOTS) => bots.next().expect("bots were asked too often"),
                _ => "",
            };
            stdin.write_all(format!("{answer}\n").as_bytes()).unwrap();
        }
    }
    child.wait().unwrap();
    assert!(answers.next().is_none(), "a question is missing: {output}");
    output
}

/// Files, links, rights and times. Git keeps its own folder, so only its names count.
fn all(dir: &Path) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    let mut open = vec![dir.to_owned()];
    while let Some(folder) = open.pop() {
        for entry in folder.read_dir().unwrap() {
            let path = entry.unwrap().path();
            let meta = path.symlink_metadata().unwrap();
            let data = if meta.is_dir() {
                open.push(path.clone());
                String::new()
            } else if meta.is_symlink() {
                format!("{:?}", path.read_link().unwrap())
            } else {
                format!(
                    "{:?} {:?}",
                    fs::read(&path).unwrap(),
                    meta.modified().unwrap()
                )
            };
            let mode = meta.permissions().mode();
            found.insert(path, format!("{mode:o} {data}"));
        }
    }
    found
}

fn notes_line(out: &str) -> &str {
    out.lines()
        .find(|line| line.starts_with("Notes: "))
        .unwrap_or_else(|| panic!("no line about the notes: {out}"))
        .trim_end()
}

fn agents(t: &Setup) -> PathBuf {
    t.home.join(".slopmeister/vault").canonicalize().unwrap()
}

fn place(t: &Setup) -> String {
    t.ok(&["mainframe", "place"])
}

/// Without a person the proposal counts, and the run says what it took.
#[test]
fn without_a_person_the_proposal_is_taken_and_named() {
    let t = onboard::empty();
    let out = t.ok(&["onboard", "--headless"]);
    let folder = t.home.join("Mainframe");
    assert!(
        notes_line(&out).contains(folder.to_str().unwrap()) && out.contains("nobody was asked"),
        "{out}"
    );
    assert!(folder.join("README.md").is_file() && agents(&t) == folder.canonicalize().unwrap());
    assert!(t.home.join(".local/share/slop/cellar.git").is_dir());
    let doctor = t.ok(&["doctor"]);
    for row in ["mainframe: ok", "vault: ok"] {
        assert!(doctor.lines().any(|line| line == row), "{doctor}");
    }
    let first = snapshot(&t.home);
    let again = t.ok(&["onboard", "--headless"]);
    assert!(!again.contains("nobody was asked"), "{again}");
    assert!(first == snapshot(&t.home), "the second run changed a file");
}

/// The place that the settings name wins over the proposal, also as the answer to Enter.
#[test]
fn the_settings_win_over_the_proposal() {
    for asked in [false, true] {
        let t = onboard::empty();
        let folder = t.home.join("named here");
        let settings = format!("[paths]\ncellar = {folder:?}\n");
        put(t.home.join(".config/ikarus/config.toml"), settings);
        if asked {
            answered(&t, &[""]);
        } else {
            t.ok(&["onboard", "--headless"]);
        }
        assert!(folder.join("README.md").is_file() && agents(&t) == folder.canonicalize().unwrap());
        assert!(!t.home.join("Mainframe").exists());
    }
}

/// Settings that a person wrote get no line without their word. The place that they give is used.
#[test]
fn without_a_person_their_settings_stay_as_they_are() {
    let t = onboard::empty();
    let settings = t.home.join(".config/ikarus/config.toml");
    put(&settings, "[features]\ncore = true\n");
    let out = t.ok(&["onboard", "--headless"]);
    let folder = t.home.join(".slop/cellar");
    assert!(notes_line(&out).contains(folder.to_str().unwrap()), "{out}");
    assert_eq!(text(settings), "[features]\ncore = true\n");
    assert!(folder.join("README.md").is_file() && agents(&t) == folder.canonicalize().unwrap());
}

#[test]
fn a_person_is_asked_once() {
    for (answer, folder) in [
        ("", "Mainframe"),
        ("~/My notes/all", "My notes/all"),
        ("plain", "plain"),
    ] {
        let t = onboard::empty();
        // The folder of the last case holds notes of a person and stays as it is.
        let taken = t.home.join("plain");
        put(taken.join("a.txt"), "mine");
        put(taken.join(".obsidian/app.json"), "{}");
        let before = all(&taken);
        let out = answered(&t, &[answer]);
        assert!(
            out.contains(t.home.join("Mainframe").to_str().unwrap()),
            "{out}"
        );
        assert_eq!(
            agents(&t),
            t.home.join(folder).canonicalize().unwrap(),
            "{out}"
        );
        assert!(before == all(&taken));
        answered(&t, &[]);
    }
}

#[test]
fn a_person_can_go_without_notes() {
    let t = onboard::empty();
    let out = answered(&t, &["none"]);
    assert!(notes_line(&out).starts_with("Notes: off"), "{out}");
    assert!(!t.home.join("Mainframe").exists() && !t.home.join(".slopmeister/vault").exists());
    assert!(place(&t).starts_with("the mainframe is off"));
    answered(&t, &[]);
}

/// A first sync needs the sign-in of a person, so this answer only names the way.
#[test]
fn drive_without_its_folder_changes_nothing_and_names_the_guide() {
    let t = onboard::empty();
    let out = answered(&t, &["drive"]);
    assert!(out.contains("docs/drive-access.md"), "{out}");
    assert!(!t.home.join("Mainframe").exists() && !t.home.join(".slopmeister/vault").exists());
    // It was no answer about a place, so the next run asks again.
    answered(&t, &["none"]);
}

/// The reason is shown and the person can name another folder.
#[test]
fn a_place_that_cannot_work_is_asked_again() {
    let t = onboard::empty();
    let out = answered(&t, &["~/.local/share", "~/good"]);
    assert!(out.contains("has to lie outside"), "{out}");
    assert_eq!(agents(&t), t.home.join("good").canonicalize().unwrap());
}

/// A computer in use keeps its folders, and only a person joins them.
#[test]
fn a_computer_in_use_keeps_its_folders() {
    // Agents use a linked folder, the settings name nothing.
    let t = onboard::empty();
    let synced = t.home.join("My Drive/obsidian");
    put(synced.join("note.md"), "mine");
    fs::create_dir_all(t.home.join(".slopmeister")).unwrap();
    symlink(&synced, t.home.join(".slopmeister/vault")).unwrap();
    let before = all(&synced);
    let out = t.ok(&["onboard", "--headless"]);
    assert!(out.contains("ikarus mainframe place "), "{out}");
    assert!(before == all(&synced) && agents(&t) == synced.canonicalize().unwrap());
    assert!(!t.home.join("Mainframe").exists());
    let settings = t.home.join(".config/ikarus/config.toml");
    assert!(!text(&settings).contains("cellar"));
    assert!(!t.home.join(".local/share/slop/cellar.git").exists());

    // Both folders hold notes, so nobody is asked and nothing is mixed.
    let second = t.home.join(".slop/cellar");
    put(second.join("other.md"), "mine too");
    for out in [t.ok(&["onboard", "--headless"]), answered(&t, &[])] {
        assert!(out.contains("both hold notes"), "{out}");
    }
    assert!(before == all(&synced) && agents(&t) == synced.canonicalize().unwrap());
    assert_eq!(text(second.join("other.md")), "mine too");
    fs::remove_file(second.join("other.md")).unwrap();

    // One Enter joins agents and commands in the folder that the agents use.
    answered(&t, &[""]);
    assert!(text(&settings).contains(&format!("cellar = {synced:?}")));
    assert!(before == all(&synced));
    answered(&t, &[]);

    // A variable of the person wins, and nothing is asked or written.
    let t = onboard::empty();
    let mut cmd = t.cmd(&t.slop);
    cmd.args(["onboard", "--headless"])
        .env("SLOPMEISTER_VAULT", &t.cwd);
    let out = t.run(cmd, "", "");
    assert!(notes_line(&out).contains("SLOPMEISTER_VAULT"), "{out}");
    assert!(!t.home.join("Mainframe").exists() && !t.home.join(".slopmeister/vault").exists());
}
