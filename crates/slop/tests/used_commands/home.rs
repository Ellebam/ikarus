//! Private homes for one call each, with stand-ins for every other program.

use serde_json::{Value, json};
use slop_core::api::hex::sha256;
use slop_testkit::api::{TestHome, write_program};
use std::{
    ffi::OsStr,
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::{
        fs::{DirBuilderExt, OpenOptionsExt, symlink},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const IKARUS: &str = env!("CARGO_BIN_EXE_ikarus");
pub const SLOP: &str = env!("CARGO_BIN_EXE_slop");
const APPS: &str = include_str!("../../../../host/ikarus/apps.json");
/// A command that takes longer waits for something or started a server.
const LIMIT: Duration = Duration::from_secs(60);

const PROGRAMS: &str = "git gh glab codex claude agy opencode op orca orca-ide ssh curl docker tailscale rclone \
    systemctl loginctl launchctl security node npm adb obsidian lsof ps";
/// Writes down each call and prints a prepared answer. It does nothing else.
const STAND_IN: &str = r#"#!/bin/sh
home=${0%/*}/.. name=${0##*/}
printf '%s\n' "$name $*" >>"$home/calls"
for call in "$name $1 $2 $3" "$name $1 $2" "$name $1"; do
  [ -f "$home/answers/$call" ] && exec /bin/cat "$home/answers/$call"
done
case $name in
orca*) echo '{"ok":true,"result":{}}' ;;
lsof | ps) ;;
*) exit 91 ;;
esac
"#;

const PLANET: [(&str, &str); 1] = [(
    "assets/plots/demo/plot.toml",
    "[plot]\nbase = \"freeform\"\n[target]\ntasks = \"manual\"\n",
)];
const NOTES: [(&str, &str); 4] = [
    (".slop/cellar/_system/README.md", "# Demo\n"),
    (
        ".slop/cellar/fields/_INDEX.md",
        "# Fields\n\n## Engagements\n",
    ),
    (
        ".slop/cellar/fields/demo/CONTEXT.md",
        "# Demo\n\nSee [[gone]].\n",
    ),
    (
        ".slop/cellar/To-Do/demo.md",
        "# demo\n\n## Active\n\n- [ ] Water the demo\n\n## Done\n",
    ),
];
const GIT: &str = "[user]\nname = Test\nemail = test@example.test\n[commit]\ngpgsign = false\n";
const REMOTE: &str = "https://github.com/example/demo.git";

#[derive(Clone, Copy)]
pub enum Kind {
    Empty,
    /// The current folder declares the planet `demo`.
    Planet,
    /// A launched session of `demo` with a real Git workspace.
    Session,
    /// A folder of notes before its first `mainframe init`.
    Vault,
    /// The same folder afterwards.
    Notes,
}

impl Kind {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "" => Kind::Empty,
            "planet" => Kind::Planet,
            "session" => Kind::Session,
            "vault" => Kind::Vault,
            "notes" => Kind::Notes,
            _ => return None,
        })
    }

    pub fn folder(self) -> &'static str {
        match self {
            Kind::Session => "<home>/work",
            _ => "<home>",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// A terminal that Orca opened.
    Terminal,
    Plain,
    /// A terminal that Ikarus opened. The stand-in takes the place of its command.
    Ikarus,
}

/// What a call did.
pub struct Seen {
    /// Nothing when it ran into the time limit.
    pub exit: Option<i32>,
    pub out: String,
    pub err: String,
    pub calls: Vec<String>,
}

/// What all homes of one test share.
pub struct Tools {
    dir: TestHome,
    /// The program under test.
    pub ikarus: PathBuf,
    /// The settings that a start saves in its workspace.
    lock: String,
    /// The release that the session belongs to. It hands over to the program under test.
    release: String,
}

pub struct Home<'a> {
    dir: TestHome,
    tools: &'a Tools,
}

fn without_nulls(value: Value) -> Value {
    match value {
        Value::Object(map) => map
            .into_iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (k, without_nulls(v)))
            .collect(),
        other => other,
    }
}

/// Debug data can make the program larger than the 128 MiB that it takes for a release, so a copy goes without it.
fn ikarus(dir: &Path) -> PathBuf {
    let built = PathBuf::from(IKARUS);
    if built.metadata().unwrap().len() <= 128 * 1024 * 1024 {
        return built;
    }
    let copy = dir.join("ikarus");
    let mut strip = Command::new("strip");
    let done = strip.args(["-S", "-o"]).arg(&copy).arg(built).status();
    assert!(done.unwrap().success());
    copy
}

impl Tools {
    pub fn new() -> Self {
        let dir = TestHome::new().unwrap();
        write_program(&dir.path().join("stand-in"), STAND_IN, 0o700);
        let ikarus = ikarus(dir.path());
        let release = format!("#!/bin/sh\nexec '{}' \"$@\"\n", ikarus.display());
        write_program(&dir.path().join("release"), &release, 0o700);
        let mut tools = Self {
            dir,
            ikarus,
            lock: String::new(),
            release: sha256(release.as_bytes()),
        };
        let home = tools.home(Kind::Planet);
        let mut resolve = home.command(&tools.ikarus, Place::Plain);
        resolve.args(["spine", "resolve", "--plot", "demo", "--json"]);
        let seen = home.run(&mut resolve, "");
        let mut answer: Value = serde_json::from_str(&seen.out)
            .unwrap_or_else(|e| panic!("spine resolve: {e} {}", seen.err));
        let lock = toml::to_string(&without_nulls(answer["result"].take())).unwrap();
        drop(home);
        tools.lock = lock;
        tools
    }

    pub fn home(&self, kind: Kind) -> Home<'_> {
        let home = Home {
            dir: TestHome::new().unwrap(),
            tools: self,
        };
        for dir in ["bin", "config", "run", "state", "tmp"] {
            home.folder(&home.path().join(dir));
        }
        for program in PROGRAMS.split_whitespace() {
            // A link would hide the name, because some callers start the file behind it.
            let file = home.path().join("bin").join(program);
            fs::hard_link(self.dir.path().join("stand-in"), file).unwrap();
        }
        if matches!(kind, Kind::Planet | Kind::Session) {
            home.put_all(&PLANET);
        }
        if matches!(kind, Kind::Session | Kind::Vault | Kind::Notes) {
            home.link(Path::new("/usr/bin/git"), "git");
            home.link(Path::new("/bin/date"), "date");
            home.put(".gitconfig", GIT);
        }
        match kind {
            Kind::Session => home.session(),
            Kind::Vault => home.put_all(&NOTES),
            Kind::Notes => {
                home.put_all(&NOTES);
                let mut init = home.command(&self.ikarus, Place::Plain);
                home.done(init.args(["mainframe", "init"]));
            }
            Kind::Empty | Kind::Planet => (),
        }
        home
    }
}

impl Home<'_> {
    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    fn folder(&self, path: &Path) {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true).mode(0o700).create(path).unwrap();
    }

    fn link(&self, target: &Path, name: &str) {
        let link = self.path().join("bin").join(name);
        // The real program takes the place of its stand-in.
        if link.exists() {
            fs::remove_file(&link).unwrap();
        }
        symlink(target, link).unwrap();
    }

    pub fn put(&self, path: &str, text: &str) {
        let path = self.path().join(path);
        self.folder(path.parent().unwrap());
        let mut file = OpenOptions::new();
        file.write(true).create(true).truncate(true).mode(0o600);
        let mut file = file.open(path).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    fn put_all(&self, files: &[(&str, &str)]) {
        for (path, text) in files {
            self.put(path, text);
        }
    }

    /// A call that sees only this home. No path of the real Orca is left in it.
    pub fn command(&self, program: impl AsRef<OsStr>, place: Place) -> Command {
        let home = self.path();
        let stand_in = home.join("bin/orca-ide");
        let mut command = Command::new(program);
        command
            .current_dir(home)
            .env_clear()
            .env("HOME", home)
            .env("PATH", home.join("bin"))
            .env("TMPDIR", home.join("tmp"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_RUNTIME_DIR", home.join("run"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env("PLOT_SESSION_ORCA", &stand_in);
        if place != Place::Plain {
            let app = if place == Place::Ikarus {
                "Ikarus"
            } else {
                "Orca"
            };
            command
                .env("ORCA_CLI_BIN_DIR", folder(app))
                .env("ORCA_CLI_COMMAND", &stand_in)
                .env("ORCA_TERMINAL_HANDLE", "term_x");
        }
        command
    }

    pub fn run(&self, command: &mut Command, input: &str) -> Seen {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap_or_else(|e| panic!("{command:?}: {e}"));
        let mut stdin = child.stdin.take().unwrap();
        let (mut stdout, mut stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        std::thread::scope(|scope| {
            scope.spawn(move || {
                // A refused command may close its input early.
                let _ = stdin.write_all(input.as_bytes());
            });
            let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
            let out = scope.spawn(move || {
                let mut bytes = vec![];
                stdout.read_to_end(&mut bytes).map(|_| bytes).unwrap()
            });
            let err = scope.spawn(move || {
                let mut bytes = vec![];
                stderr.read_to_end(&mut bytes).map(|_| bytes).unwrap()
            });
            let start = Instant::now();
            let exit = loop {
                if let Some(status) = child.try_wait().unwrap() {
                    break status.code();
                }
                if start.elapsed() > LIMIT {
                    // The whole group ends, or a server could keep the output open.
                    let group = format!("-{}", child.id());
                    let kill = Command::new("/bin/kill")
                        .args(["-KILL", "--", &group])
                        .status();
                    assert!(kill.unwrap().success());
                    child.wait().unwrap();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(5));
            };
            let calls = fs::read_to_string(self.path().join("calls")).unwrap_or_default();
            Seen {
                exit,
                out: text(out.join().unwrap()),
                err: text(err.join().unwrap()),
                calls: calls.lines().map(str::to_owned).collect(),
            }
        })
    }

    /// Runs a step that prepares the home.
    fn done(&self, command: &mut Command) {
        let seen = self.run(command, "");
        assert_eq!(seen.exit, Some(0), "{command:?} {}", seen.err);
    }

    fn git(&self, args: &[&str]) {
        let mut git = self.command("/usr/bin/git", Place::Plain);
        self.done(git.current_dir(self.path().join("work")).args(args));
    }

    fn session(&self) {
        let Tools {
            dir, lock, release, ..
        } = self.tools;
        let program = format!(".local/share/slop/releases/{release}/slop");
        let program = self.path().join(program);
        self.folder(program.parent().unwrap());
        // The check of the release refuses a link.
        fs::hard_link(dir.path().join("release"), program).unwrap();

        self.put("work/notes.txt", "first\n");
        self.git(&["init", "-q", "-b", "demo-x"]);
        self.git(&["remote", "add", "origin", REMOTE]);
        self.git(&["add", "notes.txt"]);
        self.git(&["commit", "-qm", "First"]);
        let state = "work/.git/slopmeister-config";
        self.put(&format!("{state}/exclude"), "");
        let exclude = self.path().join(state).join("exclude");
        self.git(&["config", "core.excludesFile", exclude.to_str().unwrap()]);
        self.put(&format!("{state}/spine.lock.toml"), lock);
        let record = json!({
            "version": 3, "plot": "demo", "task": "demo-x", "run": "run_x", "tool": "codex",
            "worktree": self.path().join("work"), "directory": false, "environment": "local",
            "commit": "deny", "shipping": "deny", "grants": [], "service_actions": [],
            "release": release, "baseline": "0".repeat(40), "files": {},
            "roots": [".agents", ".claude", ".codex", ".mcp.json", "AGENTS.md", "AGENTS.override.md",
                "CLAUDE.local.md", "CLAUDE.md"],
            "ship_target": {"branch": "demo-x", "push": null, "remote": REMOTE},
            "exclude_sha256": sha256(b""), "spine_digest": sha256(lock.as_bytes()),
        });
        self.put(&format!("{state}/state.json"), &record.to_string());
    }
}

/// The folder that an app puts into `ORCA_CLI_BIN_DIR`, which tells its terminals apart. Nothing starts from there.
fn folder(name: &str) -> PathBuf {
    let apps: Value = serde_json::from_str(APPS).unwrap();
    let apps = apps.as_array().unwrap();
    let app = apps.iter().find(|app| app["name"] == name).unwrap();
    let system = if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };
    let program = Path::new(app["program"][system].as_str().unwrap());
    program.parent().unwrap().into()
}
