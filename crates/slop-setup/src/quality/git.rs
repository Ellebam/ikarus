use super::{BUNDLE, LIMIT, MANIFEST, SOURCE, Scan, bundle, scan, scan_file};
use rustix::{
    event::{PollFd, PollFlags},
    process::{Pid, Signal, kill_process_group},
};
use slop_core::{api::validate::is_git_sha, process, state};
use std::{
    collections::HashSet,
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

// Read the requested checkout even when the caller exports Git identity or repository settings.
fn child(tool: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(tool);
    for (key, _) in std::env::vars_os() {
        if key.as_encoded_bytes().starts_with(b"GIT_") {
            cmd.env_remove(key);
        }
    }
    cmd
}

fn command(root: &Path) -> Command {
    let mut cmd = child("git");
    cmd.current_dir(root);
    cmd.args([
        "--no-replace-objects",
        "--literal-pathspecs",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
    ]);
    cmd
}

fn failed(name: &str) -> io::Error {
    io::Error::other(format!(
        "git {name} failed, check --root and fetch complete history"
    ))
}

const WAIT: Duration = Duration::from_secs(30);

fn git(root: &Path, args: &[&str]) -> io::Result<Vec<u8>> {
    let out = process::run(command(root).args(args), WAIT, LIMIT)?;
    if out.code != 0 {
        return Err(failed(args[0]));
    }
    Ok(out.stdout)
}

/// An answer of Git that ends with an error when nothing comes for this time.
struct Answer(ChildStdout, Duration);

impl Read for Answer {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let (mut fds, start) = ([PollFd::new(&self.0, PollFlags::IN)], Instant::now());
        // The wait can end early with nothing to read, and a read would then wait without an end.
        while fds[0].revents().is_empty() {
            if !process::poll_fds(&mut fds, start, self.1)? {
                return Err(failed("cat-file"));
            }
        }
        self.0.read(buf)
    }
}

/// One Git that hands out file after file. A start for each file takes minutes for a large commit.
struct Blobs {
    child: Child,
    ask: ChildStdin,
    answer: BufReader<Answer>,
}

impl Blobs {
    fn new(root: &Path) -> io::Result<Self> {
        let mut child = command(root)
            .args(["cat-file", "--batch"])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let ask = child.stdin.take().expect("piped stdin");
        let answer = BufReader::new(Answer(child.stdout.take().expect("piped stdout"), WAIT));
        Ok(Self { child, ask, answer })
    }

    fn read(&mut self, id: &str) -> io::Result<Vec<u8>> {
        let bad = || failed("cat-file");
        writeln!(self.ask, "{id}").map_err(|_| bad())?;
        let mut head = String::new();
        self.answer.read_line(&mut head)?;
        let size = head
            .strip_prefix(id)
            .and_then(|s| s.strip_prefix(" blob "))
            .and_then(|s| s.trim_end().parse::<usize>().ok())
            .ok_or_else(bad)?;
        if size > LIMIT {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        // Git ends each file with one line end of its own.
        let mut data = vec![0; size + 1];
        self.answer.read_exact(&mut data).map_err(|_| bad())?;
        if data.pop() != Some(b'\n') {
            return Err(bad());
        }
        Ok(data)
    }
}

impl Drop for Blobs {
    fn drop(&mut self) {
        // Git can have a helper that gets a missing file from the server.
        let _ = kill_process_group(Pid::from_child(&self.child), Signal::KILL);
        let _ = self.child.wait();
    }
}

#[derive(serde::Deserialize)]
struct Launcher {
    roots: Vec<PathBuf>,
    allocation: Option<PathBuf>,
    files: std::collections::BTreeMap<String, serde::de::IgnoredAny>,
}

fn launcher(root: &Path) -> io::Result<Option<Launcher>> {
    let dir = text(root, &["rev-parse", "--absolute-git-dir"])?;
    let path = Path::new(dir.trim_end_matches('\n')).join("slopmeister-config/state.json");
    if !path.try_exists()? {
        return Ok(None);
    }
    let bad = || {
        io::Error::other(
            "unverified launcher copies, run ikarus workspace check --verify-only on --root",
        )
    };
    let out = process::run(
        child(std::env::current_exe()?)
            .args(["--json", "workspace", "check", "--verify-only"])
            .arg(root),
        Duration::from_secs(30),
        LIMIT,
    )?;
    let receipt: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| bad())?;
    if out.code != 0
        || receipt["v"] != 1
        || receipt["ok"] != true
        || receipt["result"]["verified"] != true
        || receipt["result"]["worktree"] != serde_json::json!(root)
    {
        return Err(bad());
    }
    let mut session: Launcher = state::load(&path).map_err(|_| bad())?;
    session
        .roots
        .retain(|p| Some(p) != session.allocation.as_ref());
    Ok(Some(session))
}

pub(super) fn files(root: &Path, pattern: &Scan) -> io::Result<Vec<PathBuf>> {
    let names = text(root, &["ls-files", "-tco", "--exclude-standard", "-z"])?;
    let session = if names.split_terminator('\0').any(|s| s.starts_with("S ")) {
        launcher(root)?
    } else {
        None
    };
    let mut files = vec![];
    for entry in names.split_terminator('\0') {
        let (tag, name) = entry
            .split_once(' ')
            .ok_or_else(|| io::Error::other("invalid Git inventory"))?;
        scan(pattern, name.as_bytes(), "file name")?;
        let file = root.join(name);
        let meta = fs::symlink_metadata(&file);
        if tag == "S"
            && let Some(session) = &session
            && session.roots.iter().any(|r| Path::new(name).starts_with(r))
        {
            git(
                root,
                &["diff-index", "--cached", "--quiet", "HEAD", "--", name],
            )
            .map_err(|_| {
                io::Error::other("launcher index differs from HEAD, inspect git diff --cached")
            })?;
            scan_file(pattern, name, &staged(root, name)?, "launcher index")?;
            // Mutable local settings omitted from the verified file list still need a disk scan.
            if session.files.contains_key(name)
                || meta
                    .as_ref()
                    .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
            {
                continue;
            }
        }
        let meta = meta?;
        if meta.is_symlink() {
            if name == BUNDLE {
                return Err(io::Error::other(
                    "unreviewed bundle link, restore host/dil/bloom.js.gz",
                ));
            }
            let target = fs::read_link(&file)?;
            let target = target.as_os_str().as_encoded_bytes();
            scan_file(pattern, name, target, "tracked link")?;
        } else if meta.is_dir() {
            // Only a submodule, the code of another repository, may be a folder here.
            let index = text(root, &["ls-files", "--stage", "-z", "--", name])?;
            if !index.starts_with("160000 ") || !index.ends_with(&format!(" 0\t{name}\0")) {
                return Err(io::Error::other("tracked file replaced by a directory"));
            }
        } else {
            files.push(file);
        }
    }
    Ok(files)
}

fn text(root: &Path, args: &[&str]) -> io::Result<String> {
    String::from_utf8(git(root, args)?).map_err(|_| io::Error::other("invalid Git output"))
}

fn base(root: &Path) -> io::Result<String> {
    let missing = || {
        io::Error::other(
            "cannot verify origin/HEAD, fetch origin and run git remote set-head origin --auto",
        )
    };
    let reference =
        text(root, &["symbolic-ref", "refs/remotes/origin/HEAD"]).map_err(|_| missing())?;
    let reference = reference.trim_end();
    if !reference.starts_with("refs/remotes/origin/") {
        return Err(missing());
    }
    let tip = text(root, &["show-ref", "--verify", "--hash", reference]).map_err(|_| missing())?;
    let incomplete = || {
        io::Error::other(
            "need one merge base and complete history, fetch the default branch and unshallow the checkout if needed",
        )
    };
    if !is_git_sha(tip.trim())
        || text(root, &["rev-parse", "--is-shallow-repository"])?.trim() != "false"
    {
        return Err(incomplete());
    }
    let base =
        text(root, &["merge-base", "--all", tip.trim(), "HEAD"]).map_err(|_| incomplete())?;
    if !is_git_sha(base.trim()) {
        return Err(incomplete());
    }
    Ok(base.trim().into())
}

pub(super) fn history(root: &Path, pattern: &Scan) -> io::Result<()> {
    let base = base(root)?;
    let mut done = Done::new();
    changes(root, pattern, None, "index", &mut done)?;
    scan(
        pattern,
        &git(root, &["branch", "--show-current"])?,
        "branch",
    )?;
    let log = text(
        root,
        &[
            "log",
            "--no-show-signature",
            "--no-patch",
            "-z",
            "--format=%H %h%n%an %ae%n%cn %ce",
            &format!("{base}..HEAD"),
            "--",
        ],
    )?;
    for entry in log.split_terminator('\0') {
        let (line, authors) = entry
            .split_once('\n')
            .ok_or_else(|| io::Error::other("missing Git identity"))?;
        let (id, short) = line
            .split_once(' ')
            .filter(|(id, short)| is_git_sha(id) && id.starts_with(short))
            .ok_or_else(|| io::Error::other("invalid Git commit ID"))?;
        let label = format!("commit:{short}");
        // Keep per-line identity rules and scan the raw message even after invalid bytes.
        scan(pattern, authors.as_bytes(), &label)?;
        scan(pattern, &git(root, &["cat-file", "commit", id])?, &label)?;
        changes(root, pattern, Some(id), &label, &mut done)?;
    }
    Ok(())
}

/// The path and the blob of each file that this run has read in full, and never one that failed.
/// The path belongs to it, because an entry of a person counts for one path alone.
type Done = HashSet<(String, String)>;

struct Change {
    path: String,
    blob: String,
    /// The ID of a submodule is a commit of another repository, not a blob of this one.
    module: bool,
    gone: bool,
}

/// What a commit changes against every parent, or the index against `against`.
fn records(
    root: &Path,
    commit: Option<&str>,
    against: &str,
    folder: &[&str],
) -> io::Result<Vec<Change>> {
    // Compare every parent and read raw blobs. Patches can hide binary and merge changes.
    let mut args = match commit {
        Some(_) => vec!["diff-tree", "-m", "--root", "--no-commit-id"],
        None => vec!["diff-index", "--cached"],
    };
    args.extend([
        "-r",
        "-z",
        "--no-renames",
        // Repository settings must not hide the path of a submodule.
        "--ignore-submodules=none",
        "--no-abbrev",
        commit.unwrap_or(against),
        "--",
    ]);
    args.extend(folder);
    let raw = text(root, &args)?;
    let mut entries = raw.split_terminator('\0');
    let mut changes = vec![];
    while let Some(header) = entries.next() {
        let path = entries.next().ok_or_else(incomplete)?;
        let fields: Vec<_> = header.split(' ').collect();
        let blob = fields.get(3).filter(|v| is_git_sha(v));
        changes.push(Change {
            path: path.into(),
            blob: blob.ok_or_else(incomplete)?.to_string(),
            module: fields[1] == "160000",
            gone: header.ends_with(" D"),
        });
    }
    Ok(changes)
}

fn incomplete() -> io::Error {
    io::Error::other("incomplete Git change record")
}

fn changes(
    root: &Path,
    pattern: &Scan,
    commit: Option<&str>,
    label: &str,
    done: &mut Done,
) -> io::Result<()> {
    let mut check_bundle = false;
    let mut blobs = None;
    for change in records(root, commit, "HEAD", &[])? {
        let path = change.path.as_str();
        scan(pattern, path.as_bytes(), label)?;
        if matches!(path, BUNDLE | MANIFEST | SOURCE) {
            check_bundle = true;
        }
        if change.gone || change.module || path == BUNDLE {
            continue;
        }
        let file = (change.path, change.blob);
        if !done.contains(&file) {
            let blobs = match &mut blobs {
                Some(blobs) => blobs,
                None => blobs.insert(Blobs::new(root)?),
            };
            scan_file(pattern, &file.0, &blobs.read(&file.1)?, label)?;
            done.insert(file);
        }
    }
    if check_bundle {
        let mut args = match commit {
            Some(id) => vec!["ls-tree", id],
            None => vec!["ls-files", "--stage"],
        };
        args.extend(["--", BUNDLE, MANIFEST, SOURCE]);
        let tree = text(root, &args)?;
        if tree.lines().any(|entry| entry.ends_with(BUNDLE)) {
            bundle(pattern, |path| {
                if !tree
                    .lines()
                    .any(|entry| entry.starts_with("100") && entry.ends_with(path))
                {
                    return Err(incomplete());
                }
                let spec = format!("{}:{path}", commit.unwrap_or(""));
                git(root, &["cat-file", "blob", &spec])
            })
            .map_err(|e| io::Error::other(format!("{label}: {e}")))?;
        }
    }
    Ok(())
}

/// A file as the index holds it. The launcher leaves some files out of a workspace.
pub(crate) fn staged(root: &Path, path: &str) -> io::Result<Vec<u8>> {
    git(root, &["cat-file", "blob", &format!(":{path}")])
}

pub(crate) fn tracked(root: &Path, folder: &str) -> io::Result<Vec<String>> {
    let names = text(root, &["ls-files", "-z", "--", folder])?;
    Ok(names.split_terminator('\0').map(str::to_owned).collect())
}

/// Whether this branch, its index or the disk holds another version of a file than the base.
pub(crate) fn differs(root: &Path, path: &str) -> io::Result<bool> {
    let base = base(root)?;
    let args = ["diff-index", "--name-only", &base, "--", path];
    Ok(!text(root, &args)?.is_empty())
}

/// One version of a file with its path, its blob and its bytes, which are missing when it is too large.
/// The name of a commit stands before all that is not in the index any more.
pub(crate) type Version<'a> = (Option<&'a str>, &'a str, &'a str, Option<&'a [u8]>);

/// Hands out every version of a file in this folder that the branch brings, first the index and then each commit.
/// A version that it could read comes once. One that is too large comes again with each commit that brings it.
/// Returns the paths whose files on the disk differ from the index.
pub(crate) fn outgoing(
    root: &Path,
    folder: &str,
    each: &mut dyn FnMut(Version) -> io::Result<()>,
) -> io::Result<Vec<String>> {
    let base = base(root)?;
    let range = format!("{base}..HEAD");
    let commits = text(root, &["rev-list", &range, "--"])?;
    let (mut blobs, mut done) = (Blobs::new(root)?, Done::new());
    for commit in std::iter::once(None).chain(commits.lines().map(Some)) {
        for change in records(root, commit, &base, &[folder])? {
            if change.gone {
                continue;
            }
            if change.module {
                let what = "a part of another repository stands in the folder";
                return Err(io::Error::other(format!("{what} {folder}/")));
            }
            let file = (change.path, change.blob);
            if done.contains(&file) {
                continue;
            }
            let data = match blobs.read(&file.1) {
                Ok(data) => Some(data),
                Err(e) if e.kind() == io::ErrorKind::FileTooLarge => {
                    // The bytes of this file are still on their way.
                    blobs = Blobs::new(root)?;
                    None
                }
                Err(e) => return Err(e),
            };
            let short = commit.map(|id| &id[..10]);
            each((short, &file.0, &file.1, data.as_deref()))?;
            if data.is_some() {
                done.insert(file);
            }
        }
    }
    let mut names = text(root, &["diff-files", "--name-only", "-z", "--", folder])?;
    let new = ["ls-files", "-o", "--exclude-standard", "-z", "--", folder];
    names += &text(root, &new)?;
    Ok(names.split_terminator('\0').map(str::to_owned).collect())
}

#[test]
fn a_silent_git_ends_with_an_error() {
    let mut child = Command::new("sleep")
        .arg("3")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let wait = Duration::from_millis(50);
    let answer = Answer(child.stdout.take().unwrap(), wait).read(&mut [0]);
    let time = start.elapsed();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(answer.is_err(), "{answer:?}");
    assert!(time >= wait && time < Duration::from_secs(2), "{time:?}");
}
