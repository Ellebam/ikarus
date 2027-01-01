use std::path::Path;
use std::process::Command;

fn valid_commit(value: &str) -> Option<&str> {
    (7..=40)
        .contains(&value.len())
        .then_some(value)
        .filter(|s| s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false"])
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8(out.stdout).ok())?
}

/// Everything but the imported release, which is no part of this program.
const OURS: [&str; 3] = ["--", ".", ":(exclude,top)orca"];

/// The files that change the program when they change.
fn sources(root: &Path) -> Vec<String> {
    let list = git(root, &[&["ls-files", "-z"], &OURS[..]].concat()).unwrap_or_default();
    list.split_terminator('\0').map(str::to_owned).collect()
}

fn resolve_version(pkg: &str, root: &Path, env_commit: Option<&str>) -> (String, String) {
    let head = if env_commit.is_none() && root.join(".git").exists() {
        git(root, &["rev-parse", "HEAD"])
    } else {
        None
    };
    let Some(commit) = env_commit
        .or(head.as_deref())
        .and_then(|s| valid_commit(s.trim()))
    else {
        return (format!("{pkg} (unknown)"), "unreleased".into());
    };
    let dirty = env_commit.is_none()
        && git(
            root,
            &[&["status", "--porcelain", "--untracked-files=no"], &OURS[..]].concat(),
        )
        .is_none_or(|s| !s.is_empty());
    let suffix = if dirty { "-dirty" } else { "" };
    let revision = if !dirty && commit.len() == 40 {
        commit
    } else {
        "unreleased"
    };
    (format!("{pkg} ({}{suffix})", &commit[..7]), revision.into())
}
