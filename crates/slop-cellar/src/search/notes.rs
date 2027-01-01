//! The notes below the open folders, as they are at this moment.
use std::{fs, io, os::unix::fs::MetadataExt, path::Path};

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
