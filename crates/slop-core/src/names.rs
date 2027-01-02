//! The program answers to two names. Whatever knows a command by the name of the program asks here, so that a rule for
//! one name holds for the other.

use crate::paths;
use std::path::Path;

pub const NAMES: [&str; 2] = ["slop", "ikarus"];

/// Either name, also behind a folder.
pub fn is(program: &str) -> bool {
    NAMES.contains(&program.rsplit('/').next().unwrap_or_default())
}

/// The same command under each name. A command of another program stays alone.
pub fn both(command: &str) -> Vec<String> {
    let (program, rest) = command.split_at(command.find(' ').unwrap_or(command.len()));
    if !is(program) {
        return vec![command.to_owned()];
    }
    let folder = &program[..program.rfind('/').map_or(0, |i| i + 1)];
    NAMES
        .iter()
        .map(|name| format!("{folder}{name}{rest}"))
        .collect()
}

/// The name that started this process. A file of a release or a test has other names and counts as the first one.
pub fn called() -> &'static str {
    let program = std::env::args_os().next().unwrap_or_default();
    let file = std::path::Path::new(&program).file_name();
    NAMES
        .into_iter()
        .find(|name| file.is_some_and(|f| f == *name))
        .unwrap_or(NAMES[0])
}

/// Whether the second name took part in this start. The caller chooses the first argument freely, so the started file
/// counts too.
pub fn second() -> bool {
    #[cfg(target_os = "linux")]
    let file = {
        use std::os::unix::ffi::OsStrExt;
        let name = rustix::param::linux_execfn().to_bytes();
        Some(std::path::PathBuf::from(std::ffi::OsStr::from_bytes(name)))
    };
    #[cfg(not(target_os = "linux"))]
    let file = std::env::current_exe().ok();
    called() == NAMES[1] || file.is_some_and(|f| f.file_name().is_some_and(|f| f == NAMES[1]))
}

/// Whether the saved rules of a session know the second name. A session from before it can hold back or allow `slop`
/// alone. A ban for OpenCode or agy stands in no file, so this asks whether the rules know the name at all.
fn ruled(dir: &Path) -> bool {
    holds(dir, &format!("\"Bash({} ", NAMES[1]))
}

/// Whether the rules of the calling session know the commands of the app behind `ikarus`. Without a session there are
/// no rules of ours. A session that began in Orca has none for these names, so a refused command would pass.
pub fn app_known() -> bool {
    let caller = std::env::var_os("SLOPMEISTER_SESSION_WORKSPACE").filter(|dir| !dir.is_empty());
    let rule = format!("\"Bash({} {} ", NAMES[1], crate::app::words::APP);
    caller.is_none_or(|dir| holds(Path::new(&dir), &rule))
}

fn holds(dir: &Path, rule: &str) -> bool {
    paths::read_mode(
        &dir.join(".claude/access-settings.json"),
        1024 * 1024,
        0o022,
    )
    .ok()
    .and_then(|bytes| String::from_utf8(bytes).ok())
    .is_some_and(|text| text.contains(rule))
}

/// Whether the calling session and the session of this workspace both know the second name. They can be two sessions.
pub fn known(workspace: Option<&Path>) -> bool {
    let caller = std::env::var_os("SLOPMEISTER_SESSION_WORKSPACE").filter(|dir| !dir.is_empty());
    let dirs = [workspace, caller.as_deref().map(Path::new)];
    dirs.iter().any(Option::is_some) && dirs.into_iter().flatten().all(ruled)
}

/// Whether the second name leads the caller to this program. It can be missing or belong to another one.
pub fn found() -> bool {
    let own = std::env::current_exe().and_then(|file| file.canonicalize());
    let first = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(NAMES[1]))
            .find(|file| {
                use std::os::unix::fs::PermissionsExt;
                file.metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
    });
    first
        .and_then(|file| file.canonicalize().ok())
        .is_some_and(|file| own.is_ok_and(|own| own == file))
}

#[test]
fn a_command_of_this_program_has_both_names() {
    for (command, expected) in [
        ("slop", vec!["slop", "ikarus"]),
        ("slop deliver", vec!["slop deliver", "ikarus deliver"]),
        ("ikarus deliver", vec!["slop deliver", "ikarus deliver"]),
        (
            "*/slop --json deliver *",
            vec!["*/slop --json deliver *", "*/ikarus --json deliver *"],
        ),
        (
            "~/.local/bin/slop deliver",
            vec!["~/.local/bin/slop deliver", "~/.local/bin/ikarus deliver"],
        ),
        ("slopmeister check", vec!["slopmeister check"]),
        ("git slop", vec!["git slop"]),
        ("/slop/git push", vec!["/slop/git push"]),
        ("", vec![""]),
    ] {
        assert_eq!(both(command), expected, "{command}");
    }
}
