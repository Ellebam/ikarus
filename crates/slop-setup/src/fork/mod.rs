//! Brings one untouched release of another project into this repository and proves that it is still the same.
pub(crate) mod check;
mod newer;

use slop_core::{Command, On, process};

const FLAGS: &[slop_core::Flag] = &[
    ("from", 1, "Repository that has the release"),
    ("root", 1, "Checkout that gets or has it"),
];

pub const COMMANDS: &[Command] = &[
    Command {
        path: &["fork", "import"],
        help: "Bring one release such as v1.2.3 in: untouched on the branch orca-releases and staged as orca/, also in the place of an older one. Runs nothing of it and pushes nothing. --from names another source.",
        on: On::Any,
        flags: FLAGS,
    },
    Command {
        path: &["fork", "verify"],
        help: "Compare orca/ and the branch orca-releases with the release as the source has it now, with rights and links. Takes no release, it reads the one in orca.lock. A moved tag is refused.",
        on: On::Any,
        flags: FLAGS,
    },
    Command {
        path: &["fork", "check"],
        help: "Look for secrets, private words, licences and the name of Orca in a folder with a release, or without one in all that this branch changes in orca/. Lets through only what fork/reviewed.toml names.",
        on: On::Any,
        flags: &[FLAGS[1]],
    },
];

use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Write},
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

const SOURCE: &str = "https://github.com/stablyai/orca";
/// The release with our changes on the default branch. Checks of our own code leave it out by this name.
const FOLDER: &str = "orca";
const LOCK: &str = "orca.lock";
/// The start of the name of the folder in which an import makes all ready.
const ASIDE: &str = ".orca-";
const PAGE: &str = "docs/orca-import.md";
/// Each commit of this branch holds exactly the files of one release.
const BRANCH: &str = "orca-releases";
const LIMIT: usize = 64 * 1024 * 1024;
const MINUTES: u64 = 15;

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Lock {
    release: String,
    /// The tag itself, which has its own ID when it carries a message or a signature.
    tag: String,
    commit: String,
    tree: String,
    date: String,
    /// Our commit on the branch of the releases.
    import: String,
}

fn bad(text: impl Into<String>) -> io::Error {
    io::Error::other(text.into())
}

/// Runs Git without hooks.
fn git(dir: &Path, args: &[&str]) -> io::Result<String> {
    git_with(dir, &[], args)
}

fn git_with(dir: &Path, place: &[(&str, &Path)], args: &[&str]) -> io::Result<String> {
    let mut cmd = slop_spine::ship::child(dir, "git").map_err(bad)?;
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args(["--literal-pathspecs", "-c", "core.hooksPath=/dev/null"])
        .args(["-c", "core.fsmonitor=false", "-c", "core.autocrlf=false"])
        .args(["-c", "core.symlinks=true", "-c", "core.quotePath=true"])
        .args(args);
    if !place.is_empty() || !dir.join(".git").exists() {
        // In the temporary repository a setting of the computer could send the fetch elsewhere.
        cmd.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
    }
    cmd.envs(place.iter().copied());
    let out = process::run(&mut cmd, Duration::from_secs(60 * MINUTES), LIMIT)?;
    if out.code != 0 {
        let text = String::from_utf8_lossy(&out.stderr);
        // Git gives its reason first and general advice behind it.
        let reason = |l: &&str| l.starts_with("fatal: ") || l.starts_with("error: ");
        let line = text.lines().find(reason).or(text.lines().last());
        let line = line.unwrap_or_default().escape_debug();
        let name = args
            .iter()
            .find(|a| !a.starts_with('-') && !a.contains('='));
        let name = name.unwrap_or(&args[0]);
        return Err(bad(format!("git {name} failed: {line}")));
    }
    let text = String::from_utf8(out.stdout).map_err(|_| bad("Git answered without UTF-8"))?;
    // The content of a file or link stays as it is.
    Ok(match args[0] {
        "cat-file" => text,
        _ => text.trim_end_matches('\n').to_owned(),
    })
}

/// The three numbers of a release, in an order in which ten is more than nine.
fn numbers(release: &str) -> io::Result<[u32; 3]> {
    let parts = release.trim_start_matches('v').split('.');
    let parts: Option<Vec<u32>> = parts.map(|s| s.parse().ok()).collect();
    parts
        .and_then(|parts| parts.try_into().ok())
        // One release has one name, so `1.2.3` and `v01.2.3` are none.
        .filter(|[a, b, c]: &[u32; 3]| release == format!("v{a}.{b}.{c}"))
        .ok_or_else(|| bad("give a release such as v1.2.3"))
}

/// Asks the source for the tag as it is now. Without `files` only the names of commit and tree come over.
fn fetch(source: &str, release: &str, files: bool) -> io::Result<(tempfile::TempDir, Lock)> {
    numbers(release)?;
    let private = fs::Permissions::from_mode(0o700);
    let dir = tempfile::Builder::new().permissions(private).tempdir()?;
    git(dir.path(), &["init", "-q", "--bare"])?;
    let mut args = vec!["fetch", "-q", "--depth=1", "--no-tags"];
    if !files {
        args.push("--filter=tree:0");
    }
    let name = format!("refs/tags/{release}");
    let refs = format!("{name}:{name}");
    args.extend(["--", source, &refs]);
    git(dir.path(), &args).map_err(|e| {
        // GitHub asks for a name when there is no such repository.
        if e.to_string().contains("could not read Username") {
            return bad("the source wants a login, or has no such repository");
        }
        e
    })?;
    let commit = format!("{name}^{{commit}}");
    git(dir.path(), &["rev-parse", "-q", "--verify", &commit])
        .map_err(|_| bad(format!("the tag {release} is no commit in the source")))?;
    let read = |format: &str| {
        git(
            dir.path(),
            &["log", "-1", "--no-show-signature", format, &commit],
        )
    };
    let lock = Lock {
        release: release.into(),
        tag: git(dir.path(), &["rev-parse", &name])?,
        commit: read("--format=%H")?,
        tree: read("--format=%T")?,
        date: read("--format=%cI")?,
        import: String::new(),
    };
    Ok((dir, lock))
}

struct Entry {
    mode: String,
    blob: String,
}

fn entries(dir: &Path, tree: &str) -> io::Result<BTreeMap<String, Entry>> {
    let mut found = BTreeMap::new();
    for row in git(dir, &["ls-tree", "-rz", tree])?.split_terminator('\0') {
        let (head, name) = row.split_once('\t').ok_or_else(|| bad("unreadable tree"))?;
        let mut head = head.split(' ');
        let (Some(mode), Some(_), Some(blob)) = (head.next(), head.next(), head.next()) else {
            return Err(bad("unreadable tree"));
        };
        let (mode, blob) = (mode.into(), blob.into());
        found.insert(name.to_owned(), Entry { mode, blob });
    }
    Ok(found)
}

/// Refuses names and kinds of files that could leave the folder or get lost on another computer.
fn safe(dir: &Path, files: &BTreeMap<String, Entry>) -> io::Result<()> {
    let mut seen = BTreeMap::new();
    for (name, entry) in files {
        let shown = name.escape_debug();
        if name.chars().any(char::is_control) {
            return Err(bad(format!("unsafe file name in the release: {shown}")));
        }
        let same = |part: &Path| {
            let part = part.to_string_lossy().into_owned();
            *seen.entry(part.to_lowercase()).or_insert(part.clone()) == part
        };
        if !Path::new(name).ancestors().all(same) {
            let why = "two names in the release differ only in upper and lower case";
            return Err(bad(format!("{why}: {shown}")));
        }
        match entry.mode.as_str() {
            "100644" | "100755" => {}
            "120000" => {
                let target = git(dir, &["cat-file", "blob", &entry.blob])?;
                // A way up is fine only at the start. Behind a name it could start at another link.
                let up = target.split('/').take_while(|part| *part == "..").count();
                let rest: Vec<_> = target.split('/').skip(up).collect();
                if up >= Path::new(name).components().count()
                    || rest.contains(&"..")
                    || target.starts_with('/')
                    || target.chars().any(char::is_control)
                {
                    return Err(bad(format!("link leaves the release: {shown}")));
                }
            }
            _ => {
                return Err(bad(format!(
                    "neither file nor link in the release: {shown}"
                )));
            }
        }
    }
    Ok(())
}

/// Brings the files of the release into our repository, without its tag and its history.
fn carry(root: &Path, from: &Path, lock: &Lock) -> io::Result<()> {
    // A commit without parents brings the files alone. The release itself would leave its tag, and
    // its cut history would make this repository a shallow one.
    let carrier = "refs/heads/carrier";
    let name = format!("user.name={FOLDER}");
    let text = format!("Orca {}", lock.release);
    let commit = [
        "-c",
        &name,
        "-c",
        "user.email=import@example.invalid",
        "commit-tree",
        "-m",
    ];
    let id = git(from, &[&commit[..], &[&text, &lock.tree]].concat())?;
    git(from, &["update-ref", carrier, &id])?;
    let path = from.to_str().ok_or_else(|| bad("invalid path"))?;
    let strict = ["-c", "fetch.fsckObjects=true", "fetch", "-q", "--no-tags"];
    git(
        root,
        &[&strict[..], &["--no-write-fetch-head", "--", path, carrier]].concat(),
    )?;
    Ok(())
}

fn import(root: &Path, source: &str, release: &str) -> io::Result<String> {
    for entry in root.read_dir()? {
        let name = entry?.file_name();
        if name.as_bytes().starts_with(ASIDE.as_bytes()) {
            return Err(bad(format!(
                "another import works here, or a stopped one left {}. {PAGE} says how to go back",
                name.display()
            )));
        }
    }
    let old = match root.join(LOCK).symlink_metadata() {
        Ok(_) => Some(load(root)?),
        Err(_) => None,
    };
    if let Some(old) = &old {
        let (new, was) = (numbers(release)?, numbers(&old.release)?);
        if new < was {
            return Err(bad(format!("{release} is older than {}", old.release)));
        }
        if new == was {
            let (_, new) = fetch(source, release, false)?;
            if (&old.tag, &old.commit) != (&new.tag, &new.commit) {
                return Err(bad(moved(old, &new)));
            }
            return Err(bad(format!("{FOLDER}/ holds {} already", old.release)));
        }
    }
    let open = git(root, &["status", "--porcelain", "-z", "--no-renames"])?;
    // Git also names a file whose line ends differ from a rule of the release. `compare` reads that folder itself.
    let inside = |row: &str| old.is_some() && row[3..].starts_with(&format!("{FOLDER}/"));
    if !open.split_terminator('\0').all(inside) {
        return Err(bad("commit or remove your changes first"));
    }
    if let Some(old) = &old {
        return newer::import(root, source, release, old);
    }
    let branch = format!("refs/heads/{BRANCH}");
    if root.join(FOLDER).symlink_metadata().is_ok() || git(root, &["rev-parse", &branch]).is_ok() {
        return Err(bad(format!(
            "{FOLDER}/ or the branch {BRANCH} exists without {LOCK}. When another worktree or branch brought a release in, take that branch in first. After a stopped import, {PAGE} says how to go back"
        )));
    }
    let (dir, mut lock) = fetch(source, release, true)?;
    let files = entries(dir.path(), &lock.tree)?;
    safe(dir.path(), &files)?;
    carry(root, dir.path(), &lock)?;
    let text = format!("Orca {release}");
    lock.import = git(root, &["commit-tree", "-m", &text, &lock.tree])?;
    advance(root, &branch, &lock.import, "")?;
    if let Err(e) = place(root, dir.path(), &lock) {
        // Only the index can hold something now. Another Git can keep it locked.
        let index = ["rm", "-rqf", "--sparse", "--cached", "--ignore-unmatch"];
        let _ = git(root, &[&index[..], &["--", FOLDER, LOCK]].concat());
        git(root, &["update-ref", "-d", &branch, &lock.import])?;
        if !git(root, &["ls-files", "--", FOLDER, LOCK])?.is_empty() {
            return Err(bad(format!(
                "{e}\nthe index still names files of the release, run `git rm -rf --sparse --cached {FOLDER} {LOCK}`"
            )));
        }
        return Err(e);
    }
    Ok(format!(
        "{release} is on the branch {BRANCH} and staged as {FOLDER}/, {} files\ncommit {}\ntree {}\nNothing is pushed. Commit, then run `ikarus fork verify`, with the same --from if you gave one.",
        files.len(),
        lock.commit,
        lock.tree
    ))
}

/// Moves the branch of the releases to `new`, but only from `old`.
fn advance(root: &Path, branch: &str, new: &str, old: &str) -> io::Result<()> {
    let Err(e) = git(root, &["update-ref", branch, new, old]) else {
        return Ok(());
    };
    let now = git(root, &["rev-parse", "-q", "--verify", branch]).unwrap_or_default();
    Err(match now == old {
        true => e,
        false => bad(format!(
            "the branch {BRANCH} moved during the import, try again"
        )),
    })
}

/// The place of a part of Git, which is somewhere else in a worktree.
fn ours(root: &Path, name: &str) -> io::Result<PathBuf> {
    let args = ["rev-parse", "--path-format=absolute", "--git-path", name];
    git(root, &args).map(PathBuf::from)
}

/// Writes the files of the release below `dir` and names them in `index`.
fn write(root: &Path, from: &Path, lock: &Lock, index: &Path, dir: &Path) -> io::Result<()> {
    // A rule of the release could change a file or start a filter of this computer. So the temporary
    // repository writes the files, where our rule stands above all others and no filter is set up.
    fs::create_dir_all(from.join("info"))?;
    let rule = "* -text -eol -crlf -ident -filter -working-tree-encoding\n";
    fs::write(from.join("info/attributes"), rule)?;
    let objects = ours(root, "objects")?;
    let place = [
        ("GIT_DIR", from),
        ("GIT_WORK_TREE", dir),
        ("GIT_INDEX_FILE", index),
        ("GIT_OBJECT_DIRECTORY", &objects),
    ];
    let prefix = format!("--prefix={FOLDER}/");
    git_with(root, &place, &["read-tree", &prefix, "-u", &lock.tree])?;
    Ok(())
}

/// Stages the release and puts it on the disk. After an error nothing of it is on the disk, and nothing that
/// somebody else put there in the meantime is gone.
fn place(root: &Path, from: &Path, lock: &Lock) -> io::Result<()> {
    let text = toml::to_string(lock).map_err(|e| bad(e.to_string()))?;
    let path = root.join(LOCK);
    fs::File::create_new(&path)?.write_all(text.as_bytes())?;
    let staged = || {
        git(root, &["add", "-f", "--", LOCK])?;
        // The files come into a folder of our own, which then moves to its place in one step.
        let dir = tempfile::Builder::new().prefix(ASIDE).tempdir_in(root)?;
        write(root, from, lock, &ours(root, "index")?, dir.path())?;
        // This never replaces a folder that holds something.
        fs::rename(dir.path().join(FOLDER), root.join(FOLDER)).map_err(|e| {
            if root.join(FOLDER).symlink_metadata().is_ok() {
                bad(format!("{FOLDER}/ came up during the import"))
            } else {
                e
            }
        })
    };
    staged().inspect_err(|_| {
        let _ = fs::remove_file(&path);
    })
}

fn load(root: &Path) -> io::Result<Lock> {
    if !git(root, &["status", "--porcelain", "--", LOCK])?.is_empty() {
        return Err(bad(format!(
            "{LOCK} has changes without a commit. After a stopped import, {PAGE} says how to go back"
        )));
    }
    let text = git(root, &["cat-file", "blob", &format!("HEAD:{LOCK}")]).map_err(|_| {
        bad(format!(
            "no {LOCK} in the last commit, import a release first"
        ))
    })?;
    toml::from_str(&text).map_err(|e| bad(format!("{LOCK}: {}", e.message())))
}

fn moved(old: &Lock, new: &Lock) -> String {
    format!(
        "the tag {} moved, or somebody changed {LOCK}\n{LOCK} names tag {} with commit {}\nthe source names tag {} with commit {}",
        old.release, old.tag, old.commit, new.tag, new.commit
    )
}

/// The files that the launcher leaves out of a workspace, because it delivers its own.
fn delivered(name: &str) -> bool {
    name.split('/')
        .any(|part| matches!(part, ".agents" | ".claude" | ".codex" | ".mcp.json"))
}

/// Compares the files on the disk with the index byte by byte. Git itself would let a changed line end pass.
fn disk(root: &Path, wrong: &mut Vec<String>) -> io::Result<[usize; 4]> {
    let [mut files, mut programs, mut links, mut hidden] = [0; 4];
    let mut folders = BTreeMap::new();
    let mut plain = vec![];
    for row in git(root, &["ls-files", "-vsz", "--", FOLDER])?.split_terminator('\0') {
        let (head, name) = row
            .split_once('\t')
            .ok_or_else(|| bad("unreadable index"))?;
        let head: Vec<_> = head.split(' ').collect();
        let [flag, mode, blob, "0"] = head[..] else {
            return Err(bad("unreadable index"));
        };
        files += 1;
        programs += usize::from(mode == "100755");
        links += usize::from(mode == "120000");
        let path = root.join(name);
        let parent = path.parent().unwrap_or(root).to_owned();
        let real = |dir: &PathBuf| dir.canonicalize().is_ok_and(|real| real == *dir);
        let real = *folders.entry(parent).or_insert_with_key(real);
        let meta = path.symlink_metadata().ok().filter(|_| real);
        let Some(meta) = meta else {
            if flag.eq_ignore_ascii_case("s") && delivered(name) {
                hidden += 1;
            } else {
                wrong.push(format!("missing on the disk: {}", name.escape_debug()));
            }
            continue;
        };
        let kind = if meta.is_symlink() {
            "120000"
        } else if !meta.is_file() {
            ""
        } else if meta.permissions().mode() & 0o100 != 0 {
            "100755"
        } else {
            "100644"
        };
        if kind != mode {
            wrong.push(format!("other kind or right: {}", name.escape_debug()));
        } else if mode == "120000" {
            let kept = git(root, &["cat-file", "blob", blob])?;
            if fs::read_link(&path)?.as_os_str().as_bytes() != kept.as_bytes() {
                wrong.push(format!("other target of the link: {}", name.escape_debug()));
            }
        } else {
            plain.push((name.to_owned(), blob.to_owned()));
        }
    }
    for part in plain.chunks(500) {
        let mut args = vec!["hash-object", "--no-filters", "--"];
        args.extend(part.iter().map(|(name, _)| name.as_str()));
        let found = git(root, &args)?;
        if found.lines().count() != part.len() {
            return Err(bad("unreadable answer of git hash-object"));
        }
        for ((name, blob), found) in part.iter().zip(found.lines()) {
            if blob != found {
                wrong.push(format!(
                    "other content on the disk: {}",
                    name.escape_debug()
                ));
            }
        }
    }
    Ok([files, programs, links, hidden])
}

fn no_branch() -> io::Error {
    let name = format!("refs/heads/{BRANCH}");
    bad(format!(
        "no branch {BRANCH}, run `git fetch origin {name}:{name}`"
    ))
}

/// The branch of the releases here and as the server had it last, as far as they exist.
fn tips(root: &Path) -> Vec<String> {
    let names = ["heads", "remotes/origin"].map(|place| format!("refs/{place}/{BRANCH}"));
    let tip = |name: &String| git(root, &["rev-parse", "-q", "--verify", name]).ok();
    names.iter().filter_map(tip).collect()
}

/// Names what differs from the release in the branch, the commit, the index and on the disk, and counts the files.
fn compare(
    root: &Path,
    lock: &Lock,
    release: &str,
    tips: &[String],
    wrong: &mut Vec<String>,
) -> io::Result<[usize; 4]> {
    if tips.is_empty() {
        return Err(no_branch());
    }
    if tips.iter().any(|tip| *tip != lock.import) {
        wrong.push(format!(
            "the branch {BRANCH} ends with another commit than {LOCK} names"
        ));
    }
    let mut places = vec![];
    for tip in tips {
        let tree = git(root, &["rev-parse", &format!("{tip}^{{tree}}")])?;
        places.push((BRANCH, tree));
    }
    let index = git(root, &["write-tree", &format!("--prefix={FOLDER}/")])
        .map_err(|_| bad(format!("no whole folder {FOLDER}/ in the index")))?;
    let commit = git(root, &["rev-parse", &format!("HEAD:{FOLDER}")])?;
    places.extend([("the commit", commit), ("the index", index)]);
    for (place, tree) in places {
        if tree == release {
            continue;
        }
        // The branch can be the wrong side, so the release is read by its own name.
        if git(root, &["cat-file", "-e", release]).is_err() {
            wrong.push(format!(
                "{place} differs, and the files of the release are not here"
            ));
            continue;
        }
        let (release, ours) = (entries(root, release)?, entries(root, &tree)?);
        wrong.push(format!("another tree in {place}: {tree}"));
        for name in release.keys().chain(ours.keys()).collect::<BTreeSet<_>>() {
            let what = match (release.get(name), ours.get(name)) {
                (Some(a), Some(b)) if a.blob != b.blob => "other content",
                (Some(a), Some(b)) if a.mode != b.mode => "other kind or right",
                (Some(_), None) => "missing",
                (None, Some(_)) => "not in the release",
                _ => continue,
            };
            // The branch holds the release alone, the others hold it as a folder.
            let folder = if place == BRANCH {
                String::new()
            } else {
                format!("{FOLDER}/")
            };
            wrong.push(format!(
                "{what} in {place}: {folder}{}",
                name.escape_debug()
            ));
        }
    }
    disk(root, wrong)
}

/// Makes one error of all differences.
fn changed(lock: &Lock, mut wrong: Vec<String>) -> io::Result<()> {
    if wrong.is_empty() {
        return Ok(());
    }
    let more = match wrong.len() {
        0..=20 => String::new(),
        n => format!("\nand {} more", n - 20),
    };
    wrong.truncate(20);
    Err(bad(format!(
        "{} is changed\n{}{more}",
        lock.release,
        wrong.join("\n")
    )))
}

fn verify(root: &Path, source: &str) -> io::Result<String> {
    let lock = load(root)?;
    let (_, now) = fetch(source, &lock.release, false)?;
    if (&lock.tag, &lock.commit) != (&now.tag, &now.commit) {
        return Err(bad(moved(&lock, &now)));
    }
    let mut wrong = vec![];
    if (&lock.tree, &lock.date) != (&now.tree, &now.date) {
        wrong.push(format!(
            "{LOCK} names another tree or date than the release"
        ));
    }
    let tips = tips(root);
    let tip = tips.first();
    let tip = tip.ok_or_else(no_branch)?;
    let tip = std::slice::from_ref(tip);
    let [files, programs, links, hidden] = compare(root, &lock, &now.tree, tip, &mut wrong)?;
    changed(&lock, wrong)?;
    let ignored = git(
        root,
        &["ls-files", "-ciz", "--exclude-standard", "--", FOLDER],
    )?;
    Ok(format!(
        "{FOLDER}/ and {BRANCH} are {}, {files} files, {programs} of them programs, {links} links, {} that Git would ignore, {hidden} left out by the launcher",
        lock.release,
        ignored.split_terminator('\0').count()
    ))
}

pub(crate) fn run(matches: &clap::ArgMatches, command: &str) -> io::Result<String> {
    let one = |name: &str| {
        matches
            .get_many::<String>(name)
            .and_then(|mut v| v.next_back())
    };
    let top = ["rev-parse", "--show-toplevel"];
    let root = match one("root") {
        None => PathBuf::from(git(Path::new("."), &top)?),
        Some(root) => {
            let root = PathBuf::from(root).canonicalize()?;
            if git(&root, &top)? != root.to_string_lossy() {
                return Err(bad("--root is not the top of a repository"));
            }
            root
        }
    };
    let words: Vec<_> = matches
        .get_many::<std::ffi::OsString>("operands")
        .into_iter()
        .flatten()
        .filter_map(|s| s.to_str())
        .collect();
    if command == "check" {
        return match words[..] {
            [] => check::run(&root, None),
            [tree] => check::run(&root, Some(Path::new(tree))),
            _ => Err(bad("use `ikarus fork check [folder]`")),
        };
    }
    // A relative folder would otherwise be searched from the temporary repository.
    let source = match one("from").map(String::as_str).unwrap_or(SOURCE) {
        // Git would repeat a login in its errors.
        text if text.starts_with("https://") && !text.contains(['@', '?', '#']) => text.to_owned(),
        text => fs::canonicalize(text)
            .ok()
            .filter(|path| path.is_dir())
            .ok_or_else(|| {
                bad("--from is neither a folder on this computer nor an https address without a login")
            })?
            .to_string_lossy()
            .into_owned(),
    };
    match words[..] {
        [release] if command == "import" => import(&root, &source, release),
        [] if command == "verify" => verify(&root, &source),
        _ if command == "verify" => Err(bad(format!(
            "`ikarus fork verify` takes no release, it reads the one in {LOCK}"
        ))),
        _ => Err(bad("use `ikarus fork import <release>`")),
    }
}
