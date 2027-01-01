//! A copy of the searched notes in the state folder, one file for the shared notes and one for each field. It only
//! saves time: each question compares it with the folder, and it can be deleted at any moment.
use rustix::fs::Mode;
use serde_json::{Value, json};
use slop_core::paths;
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const VERSION: u64 = 1;
const NOTE: u64 = 16 * 1024 * 1024;
const LIMIT: u64 = 256 * 1024 * 1024;
/// A file system can give two writes in a row the same time.
const SETTLED: i64 = 2;

pub(super) struct Note {
    pub path: String,
    pub text: String,
    /// When the file was written, in seconds.
    pub written: i64,
    stamp: String,
}

pub(super) struct Found {
    pub notes: Vec<Note>,
    pub unread: usize,
    pub unsaved: Option<String>,
}

/// The folder of the index, or why it cannot be used.
pub(super) struct Store(Result<PathBuf, String>);

impl Store {
    pub(super) fn open(dir: &Path, root: &Path) -> Self {
        let ready = || -> io::Result<()> {
            if crate::repo::resolved(dir)?.starts_with(root) {
                return Err(io::Error::other("its folder lies among the notes"));
            }
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
            let m = dir.symlink_metadata()?;
            let own = m.uid() == rustix::process::getuid().as_raw();
            if !m.is_dir() || !own || m.mode() & 0o077 != 0 {
                return Err(io::Error::other("its folder is not private"));
            }
            Ok(())
        };
        Self(ready().map(|()| dir.to_owned()).map_err(|e| e.to_string()))
    }
    fn load(&self, name: &str, root: &Path) -> BTreeMap<String, Note> {
        let read = || {
            let bytes = paths::read_mode(&self.0.as_ref().ok()?.join(name), LIMIT, 0o077).ok()?;
            let data: Value = serde_json::from_slice(&bytes).ok()?;
            if data["v"] != VERSION || data["root"] != json!(root) {
                return None;
            }
            let Value::Object(notes) = data.get("notes")?.clone() else {
                return None;
            };
            notes
                .into_iter()
                .map(|(path, v)| {
                    let note = Note {
                        path: path.clone(),
                        stamp: v[0].as_str()?.into(),
                        written: v[1].as_i64()?,
                        text: v[2].as_str()?.into(),
                    };
                    Some((path, note))
                })
                .collect()
        };
        read().unwrap_or_default()
    }
    fn save(&self, name: &str, root: &Path, notes: &[Note]) -> Result<(), String> {
        let dir = self.0.as_ref().map_err(String::clone)?;
        let rows: serde_json::Map<_, _> = notes
            .iter()
            .map(|n| (n.path.clone(), json!([n.stamp, n.written, n.text])))
            .collect();
        let data = json!({"v":VERSION,"root":root,"notes":rows}).to_string();
        let write = || -> io::Result<()> {
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            rustix::fs::fchmod(file.as_file(), Mode::from_raw_mode(0o600))?;
            file.write_all(data.as_bytes())?;
            file.persist(dir.join(name))?;
            Ok(())
        };
        write().map_err(|e| e.to_string())
    }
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

/// The notes below `dirs` as they are now. Only what differs from the index is read.
pub(super) fn refresh(store: &Store, name: &str, root: &Path, dirs: &[String]) -> Found {
    let mut old = store.load(name, root);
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
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let before = old.len();
    let mut changed = false;
    let mut notes = Vec::with_capacity(all.len());
    for (path, m) in all {
        let stamp = format!(
            "{}-{}.{}-{}.{}-{}",
            m.size(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
            m.ino()
        );
        if let Some(note) = old.remove(&path)
            && note.stamp == stamp
        {
            notes.push(note);
            continue;
        }
        changed = true;
        match crate::drive::read(&root.join(&path), NOTE) {
            Ok(text) => {
                // An empty stamp matches nothing, so the next question reads the note again.
                let stamp = if now - m.ctime() < SETTLED {
                    String::new()
                } else {
                    stamp
                };
                notes.push(Note {
                    path,
                    text,
                    written: m.mtime(),
                    stamp,
                });
            }
            Err(_) => unread += 1,
        }
    }
    changed |= notes.len() != before;
    let unsaved = changed
        .then(|| store.save(name, root, &notes).err())
        .flatten();
    Found {
        notes,
        unread,
        unsaved,
    }
}
