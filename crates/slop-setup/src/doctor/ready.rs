//! Which programs of this computer are ready. The app of the fork reads the same list of questions and rules.
use serde_json::Value;
use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

const LIST: &str = include_str!("../../../../fork/own/src/shared/ikarus/programs.json");
/// Nothing listens on port 1, so a program answers from what it has saved.
const SHUT: &str = "http://127.0.0.1:1";
const PROXIES: [&str; 6] = [
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "https_proxy",
    "http_proxy",
    "all_proxy",
];

pub(super) struct Ready {
    pub id: String,
    /// missing, signed-out, expired, ready or no-answer.
    pub state: String,
    /// A sign-in is saved, and the program cannot say whether the service still takes it.
    pub unchecked: bool,
    pub late: bool,
}

impl Ready {
    pub fn row(&self) -> String {
        let unchecked = if self.unchecked { ", not checked" } else { "" };
        format!(
            "state:{}: {}{unchecked}",
            self.id,
            self.state.replace('-', " ")
        )
    }
}

fn find(home: &Path, id: &str) -> Option<PathBuf> {
    let own = home.join(".local/bin").join(id);
    super::on_path(id)
        .into_iter()
        .chain(super::on_path(&own.to_string_lossy()))
        .next()
}

struct Asker<'a> {
    file: PathBuf,
    env: &'a Value,
    end: Instant,
}

impl Asker<'_> {
    /// The exit code and all words of the answer. None when the time is over.
    fn ask(&self, args: &[&str], closed: bool) -> io::Result<Option<(i32, String)>> {
        let mut command = Command::new(&self.file);
        command.args(args);
        for (name, value) in self.env.as_object().into_iter().flatten() {
            command.env(name, value.as_str().unwrap_or_default());
        }
        if closed {
            command.envs(PROXIES.map(|name| (name, SHUT)));
            command.envs([("NO_PROXY", ""), ("no_proxy", "")]);
        }
        let left = self.end.saturating_duration_since(Instant::now());
        let out = slop_core::process::run(&mut command, left, 1024 * 1024)?;
        let text = [out.stdout, out.stderr].map(|b| String::from_utf8_lossy(&b).into_owned());
        Ok((out.code != 124).then(|| (out.code, text.join("\n").replace('\r', ""))))
    }
}

fn words(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

fn plain(text: &str) -> String {
    text.split_whitespace().collect()
}

/// A host stands alone at the start of its line.
fn hosts(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|line| {
        line.starts_with(|c: char| c.is_ascii_alphanumeric())
            && line
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.:-".contains(c))
    })
}

/// The state, and whether only the time was over.
fn state(home: &Path, program: &Value) -> io::Result<(String, bool, bool)> {
    let silent = |late| Ok(("no-answer".into(), false, late));
    let Some(file) = find(home, program["id"].as_str().unwrap_or_default()) else {
        return Ok(("missing".into(), false, false));
    };
    let doors = words(&program["doors"]);
    if doors.iter().any(|door| !super::missing(Path::new(door))) {
        return silent(false);
    }
    let seconds = program["seconds"].as_u64().unwrap_or(5);
    let asker = Asker {
        file,
        env: &program["env"],
        end: Instant::now() + Duration::from_secs(seconds),
    };
    let mut before = String::new();
    for question in program["asks"].as_array().into_iter().flatten() {
        if question["unless"].is_array() {
            let unless = words(&question["unless"]);
            let mut count = 0;
            for host in hosts(&before) {
                count += 1;
                match asker.ask(&[&unless[..], &[host]].concat(), true)? {
                    None => return silent(true),
                    Some((0, text)) if text.lines().any(|line| line.trim() == "true") => {
                        return Ok(("ready".into(), true, false));
                    }
                    Some((0, _)) => {}
                    // This host may have a sign-in that the open question would renew.
                    Some(_) => return silent(false),
                }
            }
            if count == 0 {
                return silent(false);
            }
        }
        let Some((_, text)) = asker.ask(&words(&question["args"]), question["closed"] == true)?
        else {
            return silent(true);
        };
        before = text;
        let answer = plain(&before);
        let rule = question["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|rule| answer.contains(&plain(rule["text"].as_str().unwrap_or_default())));
        if let Some(rule) = rule
            && rule["state"] != "next"
        {
            let state = rule["state"].as_str().unwrap_or("no-answer");
            return Ok((state.into(), rule["checked"] == false, false));
        }
    }
    silent(false)
}

/// Asks all programs side by side, so one that hangs holds up no other.
pub(super) fn read(home: &Path) -> Vec<Ready> {
    let list: Value = serde_json::from_str(LIST).expect("programs.json is valid");
    std::thread::scope(|scope| {
        let asked: Vec<_> = list["programs"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|program| (program, scope.spawn(move || state(home, program))))
            .collect();
        asked
            .into_iter()
            .map(|(program, answer)| {
                let (state, unchecked, late) = match answer.join() {
                    Ok(Ok(answer)) => answer,
                    _ => ("no-answer".into(), false, false),
                };
                Ready {
                    id: program["id"].as_str().unwrap_or_default().into(),
                    state,
                    unchecked,
                    late,
                }
            })
            .collect()
    })
}

#[test]
fn a_program_with_an_open_door_is_not_asked() {
    let dir = tempfile::tempdir().unwrap();
    let (door, asked) = (dir.path().join("door"), dir.path().join("asked"));
    let program = serde_json::json!({
        "id": "sh",
        "doors": ["/made/up/door", door],
        "asks": [{
            "args": ["-c", format!(": > '{}'; echo signed in", asked.display())],
            "rules": [{ "text": "signed in", "state": "ready" }]
        }]
    });
    std::fs::write(&door, "{}").unwrap();
    assert_eq!(state(dir.path(), &program).unwrap().0, "no-answer");
    assert!(!asked.exists());
    std::fs::remove_file(&door).unwrap();
    assert_eq!(state(dir.path(), &program).unwrap().0, "ready");
    assert!(asked.exists());
}

#[test]
fn glab_login_timeout() {
    let list: Value = serde_json::from_str(LIST).unwrap();
    let seconds = |id: &str| {
        let all = list["programs"].as_array().unwrap();
        all.iter().find(|p| p["id"] == id).unwrap()["seconds"].as_u64()
    };
    assert_eq!(seconds("glab"), Some(15));
    assert_eq!(seconds("gh"), Some(5));
}
