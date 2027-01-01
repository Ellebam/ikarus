use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, ExitCode, Output},
};
use tempfile::{TempDir, tempdir};

mod bots;
mod closed;
mod notes;

const INDEX: &str = "# Fields

## Engagements

| Field | ID | Start here |
|---|----|---|
| The Pond | pond | [[fields/pond/CONTEXT\\|CONTEXT.md]] |

## Own projects and the operator's own work

| Field | ID | Start here |
|---|----|---|
| Garden | garden | CONTEXT.md |
| Kitchen | kitchen | CONTEXT.md |
| Both | both | CONTEXT.md |
| Path | ../pond | CONTEXT.md |

## Archived

| Field | ID | Archived |
|---|----|---|
| Both | both | 2025-01-01 |
";

// Run the real command handler with a private environment even under parallel cargo test.
#[test]
fn command() {
    let Some(raw) = std::env::var_os("SEARCH_TEST_ARGS") else {
        return;
    };
    let args: Vec<String> = serde_json::from_str(raw.to_str().unwrap()).unwrap();
    let args = args.into_iter().map(Into::into).collect::<Vec<_>>();
    let code = slop_cellar::api::run(&args).unwrap();
    let codes = [0, 1, 2];
    let code = codes.into_iter().find(|c| ExitCode::from(*c) == code);
    fs::write(
        std::env::var_os("SEARCH_TEST_CODE").unwrap(),
        code.unwrap().to_string(),
    )
    .unwrap();
}

struct Home {
    dir: TempDir,
    path: PathBuf,
}

/// What one question printed, with the exit code.
struct Answer {
    code: u8,
    out: String,
    err: String,
}

impl Answer {
    fn all(&self) -> String {
        format!("{}{}", self.out, self.err)
    }
    /// The path of each note in the order of the answer.
    fn notes(&self) -> Vec<&str> {
        self.out
            .lines()
            .filter_map(|l| Some(l.split_once(".md:")?.0))
            .collect()
    }
}

impl Home {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap();
        // The folder for temporary files can lie inside a real workspace, which would be the planet then.
        fs::create_dir(path.join(".git")).unwrap();
        let home = Self { dir, path };
        home.note("fields/_INDEX.md", INDEX);
        home
    }
    fn root(&self) -> PathBuf {
        self.path.join(".slop/cellar")
    }
    fn state(&self) -> PathBuf {
        self.path.join(".local/state/slop/search")
    }
    fn note(&self, name: &str, text: &str) {
        let file = self.root().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    fn config(&self, text: &str) {
        let dir = self.path.join(".config/ikarus");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.toml"), text).unwrap();
        fs::set_permissions(dir.join("config.toml"), fs::Permissions::from_mode(0o600)).unwrap();
    }
    /// A workspace without a repository, as the launcher leaves it.
    fn workspace(&self, plot: &str) -> PathBuf {
        let ws = self.path.join("work").join(plot);
        self.record(&ws, &ws.join(".slopmeister-config"), plot);
        ws
    }
    fn record(&self, ws: &Path, config: &Path, plot: &str) {
        fs::create_dir_all(ws).unwrap();
        fs::create_dir_all(config).unwrap();
        fs::set_permissions(config, fs::Permissions::from_mode(0o700)).unwrap();
        let state = serde_json::json!({"version":3,"worktree":ws,"plot":plot});
        let file = config.join("state.json");
        fs::write(&file, state.to_string()).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o600)).unwrap();
    }
    fn call(&self, cwd: &Path, args: &[&str]) -> Command {
        let mut c = Command::new(std::env::current_exe().unwrap());
        c.args(["--exact", "command", "--nocapture"])
            .current_dir(cwd)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.path)
            .env("SEARCH_TEST_CODE", self.dir.path().join("code"))
            .env(
                "SEARCH_TEST_ARGS",
                serde_json::to_string(&[&["mainframe", "search"][..], args].concat()).unwrap(),
            );
        c
    }
    fn answer(&self, out: Output) -> Answer {
        assert!(out.status.success(), "{out:?}");
        let text = |bytes| String::from_utf8(bytes).unwrap();
        // The frame of the test runner around the answer.
        let out_text = text(out.stdout);
        let (_, rest) = out_text.split_once("running 1 test\n").unwrap();
        let rest = rest.strip_prefix("test command ... ").unwrap_or(rest);
        let end = rest.rfind("test command ... ok").or(rest.rfind("ok\n\n"));
        Answer {
            code: fs::read_to_string(self.dir.path().join("code"))
                .unwrap()
                .parse()
                .unwrap(),
            out: rest[..end.unwrap()].to_owned(),
            err: text(out.stderr),
        }
    }
    fn ask(&self, cwd: &Path, args: &[&str]) -> Answer {
        self.answer(self.call(cwd, args).output().unwrap())
    }
}

#[test]
fn finds_note_line_and_date() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note(
        "fields/garden/watering.md",
        "---\ncreated: '2026-01-02'\nupdated: '2026-11-05'\n---\n# Watering\n\nThe hose hangs at the shed.\n",
    );
    h.note(
        "knowledge/bill.md",
        "---\ncreated: 2026-03-04\n---\n# Rechnung und Gebühren\n\nDie Steuerrechnung für das Gewächshaus kommt im Mai.\n",
    );
    let a = h.ask(&ws, &["hose"]);
    assert_eq!(a.code, 0, "{}", a.all());
    assert_eq!(
        a.out,
        "fields/garden/watering.md:7  2026-11-05  The hose hangs at the shed.\n"
    );
    // Part of a word, another spelling, decomposed letters and old habits of a search line.
    for words in [
        &["rechnung", "mai"][..],
        &["GEWAECHSHAUS"],
        &["Gewa\u{308}chshaus"],
        &["nothing|gewächshaus"],
        &["--", "Gewächshaus"],
    ] {
        let a = h.ask(&ws, words);
        assert_eq!(a.notes(), ["knowledge/bill"], "{words:?}");
        assert!(a.out.contains(".md:6  2026-03-04  Die Steuer"), "{}", a.out);
    }
    // The mark of a decomposed letter at the end of a word belongs to it.
    h.note("knowledge/card.md", "Das Menü.");
    h.note("knowledge/music.md", "Menuhin.");
    let a = h.ask(&ws, &["Menu\u{308}"]);
    assert_eq!(a.notes(), ["knowledge/card"]);
    let none = h.ask(&ws, &["zeppelin"]);
    assert_eq!((none.code, none.out.lines().count()), (0, 1));
    assert!(none.out.contains("no note found"));
    for bad in [&[][..], &["|"], &["--plot", "pond", "hose"], &["-x"]] {
        let a = h.ask(&ws, bad);
        assert_eq!((a.code, a.out.as_str()), (2, ""), "{bad:?}");
    }
}

#[test]
fn best_and_newest_come_first() {
    let h = Home::new();
    let ws = h.workspace("garden");
    let note = |name: &str, date: &str, text: &str| {
        let text = format!("---\nupdated: '{date}'\n---\n{text}\n");
        h.note(&format!("fields/garden/{name}.md"), &text);
    };
    note("old", "2024-01-01", "The compost heap needs air.");
    note("new", "2026-12-01", "The compost heap needs air.");
    note(
        "aside",
        "2026-12-20",
        "Later we look at compost again. One more line about nothing at all here.",
    );
    note(
        "compost",
        "2024-01-01",
        "# Compost heap\n\nThe compost heap is turned in spring.",
    );
    for i in 0..20 {
        note(&format!("other{i}"), "2026-12-30", "A heap of leaves.");
    }
    let a = h.ask(&ws, &["compost", "heap"]);
    // The title wins over a newer date, and the date decides between equal notes.
    assert_eq!(
        a.notes()[..3],
        [
            "fields/garden/compost",
            "fields/garden/new",
            "fields/garden/old"
        ],
        "{}",
        a.out
    );
    assert!(a.notes().len() <= 8);
}

#[test]
fn a_whole_word_beats_the_start_and_the_start_beats_a_part() {
    let h = Home::new();
    let ws = h.workspace("garden");
    let day = "---\nupdated: 2026-01-01\n---\n";
    for (name, text) in [
        ("1", "Unstraßenlampe"),
        ("2", "STRASSENLAMPEN."),
        ("3", "Die Straße."),
    ] {
        h.note(&format!("knowledge/{name}.md"), &format!("{day}{text}\n"));
    }
    let a = h.ask(&ws, &["strasse"]);
    assert_eq!(a.notes(), ["knowledge/3", "knowledge/2", "knowledge/1"]);
    h.note("knowledge/4.md", "Das Öl.");
    assert_eq!(h.ask(&ws, &["oel"]).notes(), ["knowledge/4"]);
}

#[test]
fn a_note_without_a_date_has_the_day_of_its_file_and_none_lies_ahead() {
    let h = Home::new();
    let ws = h.workspace("garden");
    let day = |name: &str, text: &str| {
        h.note(&format!("knowledge/{name}.md"), text);
        let file = h.root().join(format!("knowledge/{name}.md"));
        let written = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let file = fs::File::options().write(true).open(file).unwrap();
        file.set_modified(written).unwrap();
    };
    day("bare", "spade");
    day(
        "damaged",
        "---\nupdated: soon\ncreated: 2024-02-30\n---\nspade",
    );
    day("ahead", "---\nupdated: 2999-01-01\n---\nspade");
    let a = h.ask(&ws, &["spade"]);
    let of = |name: &str| {
        let line = a.out.lines().find(|l| l.contains(name)).unwrap();
        line.split("  ").nth(1).unwrap().to_owned()
    };
    assert_eq!(
        (of("bare"), of("damaged")),
        ("2023-11-14".into(), "2023-11-14".into())
    );
    let ahead = of("ahead");
    assert!(
        ahead.as_str() > "2026" && ahead.as_str() < "2999",
        "{ahead}"
    );
}

#[test]
fn an_answer_stays_short_and_shows_no_control_characters() {
    let h = Home::new();
    let ws = h.workspace("garden");
    let long = format!(
        "{} needle\u{1b}[31m \u{202e}\u{2066}\u{200b}\u{2028}{}",
        "ä".repeat(3000),
        "b ".repeat(3000)
    );
    h.note("fields/garden/long.md", &long);
    let a = h.ask(&ws, &["needle"]);
    assert_eq!(a.notes(), ["fields/garden/long"]);
    assert!(a.out.contains("needle") && !a.out.contains('\u{1b}'));
    assert!(
        !a.out
            .contains(['\u{202e}', '\u{2066}', '\u{200b}', '\u{2028}'])
    );
    assert!(a.out.chars().count() < 260, "{}", a.out);
}

#[test]
fn off_is_one_line_and_another_place_has_its_own_notes() {
    let h = Home::new();
    let ws = h.workspace("garden");
    h.note("knowledge/a.md", "first place");
    assert_eq!(h.ask(&ws, &["place"]).notes(), ["knowledge/a"]);
    // Off needs no other setting to be right.
    h.config("[features]\nmainframe = false\n[cellar]\nsync = 'wrong'\n");
    let off = h.ask(&ws, &["place"]);
    assert_eq!((off.code, off.all().lines().count()), (0, 1));
    assert!(off.out.starts_with("the mainframe is off"), "{}", off.out);

    let other = h.path.join("elsewhere");
    fs::create_dir_all(other.join("knowledge")).unwrap();
    fs::write(other.join("knowledge/b.md"), "second place").unwrap();
    // A folder of the same name beside it does not make it a part of other notes.
    fs::create_dir(h.path.join("knowledge")).unwrap();
    h.config(&format!("[paths]\ncellar = '{}'\n", other.display()));
    assert_eq!(h.ask(&ws, &["place"]).notes(), ["knowledge/b"]);
    h.config("");
    assert_eq!(h.ask(&ws, &["place"]).notes(), ["knowledge/a"]);

    // A place that somebody chose and that is gone is a fault. Without any notes there is nothing to search.
    let missing = h.path.join("gone");
    h.config(&format!("[paths]\ncellar = '{}'\n", missing.display()));
    let gone = h.ask(&ws, &["place"]);
    assert_eq!(gone.code, 1);
    let fault = format!("no vault at {}", missing.display());
    assert!(gone.err.contains(&fault), "{}", gone.err);
    h.config("");
    fs::rename(h.root(), h.path.join("moved")).unwrap();
    let none = h.ask(&ws, &["place"]);
    assert_eq!((none.code, none.out), (0, off.out));
}
