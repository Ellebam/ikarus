//! The notes below the open folders, as they are at this moment.
use slop_core::validate::is_slug;
use std::{
    fs,
    io::{self, Read},
    os::unix::fs::MetadataExt,
    path::Path,
};

const NOTE: u64 = 16 * 1024 * 1024;
/// Notes that no cache holds come one after another from the disk, and four at once take a sixth of the time.
const READERS: usize = 4;

pub(super) struct Note {
    pub path: String,
    pub text: String,
    /// When the file was written, in seconds.
    pub written: i64,
}

/// Every Markdown note below `dir`, without links, hidden entries and what was put away.
fn walk(root: &Path, dir: &str, all: &mut Vec<(String, fs::Metadata)>, unread: &mut usize) {
    let entries = match root.join(dir).read_dir() {
        Ok(entries) => entries,
        // Another session can move a folder after the listing.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Err(_) => return *unread += 1,
    };
    for entry in entries {
        let Ok(entry) = entry else {
            *unread += 1;
            continue;
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            *unread += 1;
            continue;
        };
        let path = format!("{dir}/{name}");
        match entry.metadata() {
            _ if name.starts_with('.') || matches!(name, "_archived" | "retros") => {}
            Ok(m) if m.is_dir() => walk(root, &path, all, unread),
            Ok(m) if m.is_file() && name.ends_with(".md") => all.push((path, m)),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => *unread += 1,
        }
    }
}

/// The notes in the order of `files`, and how many could not be read.
fn texts(root: &Path, files: &[(String, fs::Metadata)], readers: usize) -> (Vec<Note>, usize) {
    let read = |(path, m): &(String, fs::Metadata)| {
        let text = crate::drive::read(&root.join(path), NOTE).ok()?;
        Some(Note {
            path: path.clone(),
            text,
            written: m.mtime(),
        })
    };
    let part = files.len().div_ceil(readers).max(1);
    let notes: Vec<_> = std::thread::scope(|s| {
        let parts: Vec<_> = files
            .chunks(part)
            .map(|part| s.spawn(move || part.iter().filter_map(read).collect::<Vec<_>>()))
            .collect();
        let done = parts.into_iter().map(|p| p.join().expect("a reader ends"));
        done.flatten().collect()
    });
    let unread = files.len() - notes.len();
    (notes, unread)
}

/// The notes below `dirs`, and how many notes or folders could not be read.
pub(super) fn read(root: &Path, dirs: &[String]) -> (Vec<Note>, usize) {
    let (mut all, mut unread) = (Vec::new(), 0);
    for dir in dirs {
        let parts = Path::new(dir)
            .ancestors()
            .filter(|p| !p.as_os_str().is_empty());
        // A link could lead to a closed field.
        if parts
            .map(|p| root.join(p))
            .all(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir()))
        {
            walk(root, dir, &mut all, &mut unread);
        }
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    let (notes, failed) = texts(root, &all, READERS);
    (notes, unread + failed)
}

/// Removes the copy of the notes that older versions kept in `dir`, unless `dir` leads into one of `places`.
/// Only files with their names and their text go, and the folder when nothing else is in it.
pub(super) fn forget(dir: &Path, places: [&Path; 2]) -> io::Result<()> {
    match gone(remove(dir, places)) {
        Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => Ok(()),
        r => r,
    }
}

/// Another session can remove it at the same moment.
fn gone(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

/// The ways in which older versions began a file with this name. None when the name is not theirs.
fn beginnings(name: &str) -> Vec<String> {
    let shared = super::SHARED.iter().map(|d| format!("{d}/"));
    let field = name
        .strip_prefix("field-")
        .and_then(|n| n.strip_suffix(".json"));
    let part = name.strip_prefix(".tmp");
    let dirs: Vec<_> = if name == "shared.json" {
        shared.collect()
    } else if let Some(f) = field.filter(|f| is_slug(f, 64)) {
        vec![format!("fields/{f}/")]
    } else if part.is_some_and(|p| p.len() == 6 && p.bytes().all(|b| b.is_ascii_alphanumeric())) {
        shared.chain(["fields/".into()]).collect()
    } else {
        return Vec::new();
    };
    let first = dirs.iter().map(|d| format!(r#"{{"notes":{{"{d}"#));
    first.chain([r#"{"notes":{},"root":""#.into()]).collect()
}

fn remove(dir: &Path, places: [&Path; 2]) -> io::Result<()> {
    let m = match dir.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotADirectory => return Ok(()),
        m => m?,
    };
    // Older versions used no other folder than a private one of their own.
    if !m.is_dir() || m.uid() != rustix::process::getuid().as_raw() || m.mode() & 0o077 != 0 {
        return Ok(());
    }
    let real = dir.canonicalize()?;
    for place in places {
        // A place that cannot be read stays unnamed, because it can be a guess at a closed note.
        if !crate::repo::resolved(place).is_ok_and(|p| !real.starts_with(p)) {
            return Ok(());
        }
    }
    let file = |entry: fs::DirEntry| {
        let begin = beginnings(entry.file_name().to_str().unwrap_or_default());
        if begin.is_empty() || !entry.file_type()?.is_file() {
            return Ok(());
        }
        let mut text = Vec::new();
        fs::File::open(entry.path())?
            .take(128)
            .read_to_end(&mut text)?;
        if begin.iter().any(|b| text.starts_with(b.as_bytes())) {
            fs::remove_file(entry.path())?;
        }
        Ok(())
    };
    // One file that stays does not keep the others.
    let mut done = Ok(());
    for entry in dir.read_dir()? {
        done = done.and(gone(file(entry?)));
    }
    done?;
    fs::remove_dir(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_readers_answer_like_one() {
        let dir = tempfile::tempdir().unwrap();
        // Fewer notes than readers, an uneven rest and an unreadable note in the first, a middle and the last part.
        for (count, broken) in [(0, &[][..]), (1, &[]), (3, &[1]), (21, &[0, 9, 20])] {
            let root = dir.path().join(count.to_string());
            fs::create_dir_all(root.join("knowledge")).unwrap();
            for i in 0..count {
                let text = if broken.contains(&i) {
                    b"\xff".to_vec()
                } else {
                    format!("note {i}").into_bytes()
                };
                fs::write(root.join(format!("knowledge/{i:02}.md")), text).unwrap();
            }
            let (mut files, mut unread) = (Vec::new(), 0);
            walk(&root, "knowledge", &mut files, &mut unread);
            files.sort_by(|a, b| a.0.cmp(&b.0));
            let of = |readers| {
                let (notes, unread) = texts(&root, &files, readers);
                let notes = notes.into_iter().map(|n| (n.path, n.text, n.written));
                (notes.collect::<Vec<_>>(), unread)
            };
            let one = of(1);
            assert_eq!(one.1, broken.len());
            assert_eq!(one.0.len(), count - broken.len());
            assert!(one.0.is_sorted());
            assert_eq!(of(READERS), one, "{count} notes");
        }
    }
}
