//! The one place that knows the apps, where their programs and bots are and which app a command speaks to.
//! How a caller runs the program, with which variables and limits, stays with the caller.

use serde::Deserialize;
use serde_json::Value;
use std::{
    env,
    ffi::{OsStr, OsString},
    path::{Component, Path, PathBuf},
    process::Command,
    sync::OnceLock,
    time::Duration,
};

pub mod words;

/// The old Node collector of the Star Map reads the same file.
const TABLE: &str = include_str!("../../../../host/ikarus/apps.json");

/// One value for each system. Linux has another program called `orca`, so the names differ.
#[derive(Clone, Deserialize)]
pub struct Each {
    pub darwin: String,
    pub linux: String,
}

impl Each {
    fn here(&self) -> &str {
        if cfg!(target_os = "macos") {
            &self.darwin
        } else {
            &self.linux
        }
    }
}

#[derive(Clone, Deserialize)]
pub struct App {
    pub name: String,
    program: Each,
    command: Each,
    /// The name of its folder among the data folders of the system.
    data: String,
    /// The folder of its bots below the home folder.
    pub bots: String,
}

static APPS: OnceLock<Vec<App>> = OnceLock::new();

fn table() -> Vec<App> {
    serde_json::from_str(TABLE).expect("valid table of apps")
}

/// Orca comes first. It owns what the apps share.
pub fn all() -> &'static [App] {
    APPS.get_or_init(table)
}

/// Sets other apps before the first question, Orca first. Only code can do this, no variable and no file of the user.
pub fn know(apps: Vec<App>) {
    assert!(APPS.set(apps).is_ok(), "the apps are already in use");
}

pub fn orca() -> &'static App {
    &all()[0]
}

/// The app that a saved record names. Only Orca was there when a record had no name.
pub fn named(name: Option<&str>) -> Option<&'static App> {
    name.map_or(Some(orca()), |name| all().iter().find(|a| a.name == name))
}

impl App {
    pub fn new(name: &str, program: &str, data: &str, bots: &str) -> Self {
        let each = |text: &str| Each {
            darwin: text.into(),
            linux: text.into(),
        };
        let command = program.rsplit('/').next().unwrap_or_default();
        Self {
            name: name.into(),
            program: each(program),
            command: each(command),
            data: data.into(),
            bots: bots.into(),
        }
    }

    pub fn program(&self) -> &str {
        self.program.here()
    }

    /// Its program on each system.
    pub fn programs(&self) -> [&str; 2] {
        [&self.program.darwin, &self.program.linux]
    }

    /// The command as a person types it.
    pub fn command(&self) -> &str {
        self.command.here()
    }

    pub fn bots(&self, home: &Path) -> PathBuf {
        home.join(&self.bots)
    }

    /// Where the app keeps its data.
    pub fn data(&self, home: &Path) -> PathBuf {
        data(home).join(&self.data)
    }

    /// A call of this app. The launcher of Orca hands over to the program in `ORCA_CLI_COMMAND`, so a name of another
    /// app is taken out. Any other value stays, because the app reads it too.
    pub fn start(&self, program: impl AsRef<OsStr>) -> Command {
        let mut cmd = Command::new(program);
        let named = env::var_os("ORCA_CLI_COMMAND");
        let other = named.and_then(|p| owner(Path::new(&p).parent()?));
        if other.is_some_and(|app| !std::ptr::eq(app, self)) {
            cmd.env_remove("ORCA_CLI_COMMAND");
        }
        // The terminal of another app can name the data of that one, and then the call would reach it.
        if !std::ptr::eq(self, current()) {
            cmd.env_remove("ORCA_USER_DATA_PATH");
        }
        cmd
    }
}

/// Whether a command of the app has this name on any system.
pub fn called(name: &str) -> bool {
    all()
        .iter()
        .any(|app| [&app.command.darwin, &app.command.linux].contains(&&name.to_owned()))
}

/// The app that made this terminal or chat. Each app puts the folder of its command into `ORCA_CLI_BIN_DIR`. On a Mac
/// that is the folder of its program, on Linux one in its data folder. The value only picks an app of the table, so it
/// cannot name a program.
fn marked<'a>(apps: &'a [App], bin: &Path, data: &Path) -> Option<&'a App> {
    if bin.components().any(|part| part == Component::ParentDir) {
        return None;
    }
    apps.iter().find(|app| {
        Path::new(app.program()).parent() == Some(bin) || bin.starts_with(data.join(&app.data))
    })
}

/// The folder of the system in which each app has its own.
fn data(home: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"))
    }
}

/// The app that owns a folder named by this process.
fn owner(bin: &Path) -> Option<&'static App> {
    marked(all(), bin, &data(Path::new(&env::var_os("HOME")?)))
}

/// A server without a window has its command in any folder, but it names its data folder too.
fn terminal() -> Option<&'static App> {
    ["ORCA_CLI_BIN_DIR", "ORCA_USER_DATA_PATH"]
        .into_iter()
        .find_map(|name| owner(Path::new(&env::var_os(name)?)))
}

/// The app this command speaks to. A service or a plain terminal belongs to no app and speaks to Orca.
pub fn current() -> &'static App {
    terminal().unwrap_or(orca())
}

/// Where `ikarus` stands when it is asked for a command of the app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// A terminal of this app.
    Inside,
    /// No app made this terminal.
    Outside,
}

/// The app that the words behind `ikarus` lead to, which is never Orca. Nothing in a terminal of Orca or of an app that
/// the table does not know, and outside when that app is not on this computer.
pub fn behind() -> Option<(&'static App, Place)> {
    if let Some(app) = terminal() {
        return (!std::ptr::eq(app, orca())).then_some((app, Place::Inside));
    }
    let made = |(name, _): (OsString, _)| name.as_encoded_bytes().starts_with(b"ORCA_");
    if stand_in().is_some() || env::vars_os().any(made) {
        return None;
    }
    let mut others = all()[1..].iter();
    let app = others.find(|app| Path::new(app.program()).is_file())?;
    Some((app, Place::Outside))
}

/// A stand-in for the program, set by tests and by people who keep Orca elsewhere.
pub fn stand_in() -> Option<OsString> {
    env::var_os("PLOT_SESSION_ORCA").filter(|p| !p.is_empty())
}

pub fn program() -> OsString {
    program_of(current())
}

pub fn program_of(app: &App) -> OsString {
    stand_in().unwrap_or_else(|| app.program().into())
}

/// For a caller that finds Orca through the PATH. Only the terminal of another app changes that.
pub fn on_path() -> &'static str {
    match terminal() {
        Some(app) if !std::ptr::eq(app, orca()) => app.program(),
        _ => "orca",
    }
}

/// The options of the app that a message may name. Any other word can be private text of a mail.
const OPTIONS: &[&str] = &[
    "--all",
    "--agent",
    "--agent-wait",
    "--bot",
    "--body-file",
    "--command",
    "--enter",
    "--environment",
    "--external-worktree-visibility",
    "--force",
    "--from",
    "--full",
    "--id",
    "--kind",
    "--limit",
    "--name",
    "--objective",
    "--on",
    "--once",
    "--path",
    "--peek",
    "--prompt",
    "--repo",
    "--request",
    "--retry-request",
    "--run",
    "--screen",
    "--subject",
    "--terminal",
    "--timeout-ms",
    "--title",
    "--to",
    "--type",
    "--wait",
    "--worktree",
];

/// The command or option of this call that the app does not know, or nothing when it refused for another reason.
/// The words come from the call and never from the reply.
pub fn lacks(error: &Value, args: &[&str]) -> Option<String> {
    if error["code"] != "invalid_argument" {
        return None;
    }
    let text = error["message"].as_str()?;
    let words = args.iter().take(2).take_while(|a| !a.starts_with('-'));
    let command = words.copied().collect::<Vec<_>>().join(" ");
    if text.starts_with("Unknown command: ") {
        return Some(command);
    }
    let (option, _) = text
        .strip_prefix("Unknown flag ")?
        .split_once(" for command: ")?;
    let option = OPTIONS.iter().find(|o| **o == option)?;
    args.contains(option).then(|| format!("{command} {option}"))
}

const NEED: &str = "`, which Ikarus needs, so update ";

/// The sentence about a too old app if `error` is that, else `fixed`.
pub fn old_or(error: String, fixed: &str) -> String {
    if error.contains(NEED) {
        error
    } else {
        fixed.into()
    }
}

/// One sentence for an app without something that this program needs. It asks the app for its version once in each run.
pub fn too_old(lacks: &str) -> String {
    too_old_within(lacks, Duration::from_secs(5))
}

/// `too_old` for a caller with little time left. Without an answer in time the sentence names no version.
pub fn too_old_within(lacks: &str, limit: Duration) -> String {
    static VERSION: OnceLock<Option<String>> = OnceLock::new();
    let version = VERSION.get_or_init(|| {
        let mut cmd = current().start(program());
        cmd.env_remove("ORCA_ENVIRONMENT")
            .env_remove("ORCA_PAIRING_CODE")
            .arg("--version");
        let out = crate::process::run(&mut cmd, limit, 4096).ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        let text = text.trim();
        let valid = (1..=32).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b));
        (out.code == 0 && valid).then(|| text.to_owned())
    });
    let name = &current().name;
    let version = version
        .as_ref()
        .map(|v| format!(" {v}"))
        .unwrap_or_default();
    format!("{name}{version} does not know `{lacks}{NEED}{name} and repeat the command")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn apps() -> Vec<App> {
        let mut apps = table();
        apps.push(App::new(
            "Second",
            "/opt/second/bin/second",
            "second",
            ".second/bots",
        ));
        apps
    }

    #[test]
    fn a_terminal_names_its_app_and_a_neighbour_folder_names_none() {
        let apps = apps();
        let orca = Path::new(apps[0].program()).parent().unwrap();
        let ikarus = cfg!(target_os = "linux").then_some("Ikarus");
        for (bin, name) in [
            (orca, Some("Orca")),
            (Path::new("/data/orca/cli/bin"), Some("Orca")),
            (Path::new("/opt/second/bin"), Some("Second")),
            (Path::new("/data/second/cli/bin"), Some("Second")),
            (Path::new("/data/second-copy/cli/bin"), None),
            (Path::new("/opt/second"), None),
            (Path::new("/opt/second/bin/more"), None),
            (Path::new("second/bin"), None),
            (Path::new("/data/second/../orca/cli/bin"), None),
            (Path::new("/data/second"), Some("Second")),
            (Path::new("/opt/Ikarus/resources/bin"), ikarus),
            (Path::new(""), None),
        ] {
            let found = marked(&apps, bin, Path::new("/data")).map(|a| a.name.as_str());
            assert_eq!(found, name, "{}", bin.display());
        }
    }

    #[test]
    fn each_app_keeps_its_data_in_its_own_folder() {
        let found = apps()
            .iter()
            .map(|app| app.data(Path::new("/home/sample")))
            .collect::<Vec<_>>();
        let base = data(Path::new("/home/sample"));
        let expected = ["orca", "ikarus-desktop", "second"].map(|dir| base.join(dir));
        assert_eq!(found, expected);
    }

    #[test]
    fn the_table_names_the_places_that_the_app_is_built_with() {
        let brand: Value =
            serde_json::from_str(include_str!("../../../../fork/brand.json")).unwrap();
        let [darwin, linux] = all()[1].programs();
        assert_eq!(brand["command"], json!({"darwin":darwin, "linux":linux}));
        assert_eq!(brand["name"], all()[1].name);
        assert_eq!(
            brand["folders"]["user"],
            format!("~/{}", all()[1].bots.trim_end_matches("/bots"))
        );
        for folder in brand["folders"]["data"].as_object().unwrap().values() {
            assert!(
                folder
                    .as_str()
                    .unwrap()
                    .ends_with(&format!("/{}", all()[1].data))
            );
        }
    }

    #[test]
    fn only_own_words_are_named_as_missing() {
        let send = [
            "orchestration",
            "send",
            "--subject",
            "--private",
            "--body-file",
            "-",
            "--full",
        ];
        let refused = |message: &str| json!({"code":"invalid_argument","message":message});
        let flag = |flag: &str| {
            refused(&format!(
                "Unknown flag {flag} for command: orchestration send"
            ))
        };
        for (error, missing) in [
            (flag("--full"), Some("orchestration send --full")),
            (
                refused("Unknown command: orchestration send"),
                Some("orchestration send"),
            ),
            (flag("--private"), None),
            (flag("--all"), None),
            (refused("Invalid value for --full"), None),
            (
                json!({"code":"runtime_error","message":"Unknown command: orchestration send"}),
                None,
            ),
            (Value::Null, None),
        ] {
            assert_eq!(lacks(&error, &send).as_deref(), missing, "{error}");
        }
        let error = refused("Unknown command: status");
        assert_eq!(
            lacks(&error, &["status", "--environment", "x"]).as_deref(),
            Some("status")
        );
    }
}
