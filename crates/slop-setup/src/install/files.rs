use super::*;
use std::os::unix::fs::PermissionsExt;
/// The line for a shared file whose part of Ikarus somebody changed.
pub(crate) const HELD: &str = "preserve changed part of Ikarus, replace it with ikarus install, in";
const TEMPORARY: &str = ".ikarus-tmp-";
pub(super) const PAYLOAD: &str = "payload";

/// Nobody writes a name with this many random letters by hand.
const RANDOM: usize = 24;

/// A temporary name carries the process that made it, so that a later run knows what a stopped one left.
pub(crate) fn temporary() -> tempfile::Builder<'static, 'static> {
    let mut builder = tempfile::Builder::new();
    builder.rand_bytes(RANDOM);
    builder
}
pub(crate) fn temporary_name() -> String {
    format!("{TEMPORARY}{}-", std::process::id())
}

/// Clears what stopped runs left in this folder. In a folder of a person it takes only what `commit` and `atomic` put there.
pub(crate) fn sweep(dir: &Path, own: bool) -> io::Result<()> {
    let gone = |result: io::Result<()>| match result {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let maker = name
            .to_str()
            .and_then(|s| s.strip_prefix(TEMPORARY)?.split_once('-'))
            .filter(|(_, rest)| {
                rest.len() == RANDOM && rest.bytes().all(|b| b.is_ascii_alphanumeric())
            })
            .and_then(|(pid, _)| rustix::process::Pid::from_raw(pid.parse().ok()?));
        let Some(maker) = maker else { continue };
        if rustix::process::test_kill_process(maker) != Err(rustix::io::Errno::SRCH) {
            continue;
        }
        // Another run can take the same leftover first.
        let (path, meta) = match entry.metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            meta => (entry.path(), meta?),
        };
        if meta.is_symlink() || meta.uid() != rustix::process::getuid().as_raw() {
            continue;
        }
        if !meta.is_dir() {
            gone(fs::remove_file(path))?;
        } else if own {
            gone(fs::remove_dir_all(path))?;
        } else {
            gone(fs::remove_file(path.join(PAYLOAD)))?;
            match fs::remove_dir(path) {
                // Anything else in there is not from Ikarus.
                Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => (),
                result => gone(result)?,
            }
        }
    }
    Ok(())
}

/// Whether a merge keeps all that was there and only adds to it.
fn keeps(before: &serde_json::Value, after: &serde_json::Value) -> bool {
    use serde_json::Value::{Array, Object};
    match (before, after) {
        (Object(before), Object(after)) => before
            .iter()
            .all(|(key, old)| after.get(key).is_some_and(|new| keeps(old, new))),
        (Array(before), Array(after)) => before.iter().all(|old| after.contains(old)),
        _ => before == after,
    }
}

pub(crate) fn parents(dir: &Path, create: bool) -> io::Result<()> {
    let mut path = PathBuf::new();
    for part in dir.components() {
        if matches!(part, std::path::Component::ParentDir) {
            return Err(io::Error::other("unsafe parent traversal"));
        }
        path.push(part);
        match path.symlink_metadata() {
            Ok(meta) if meta.is_dir() => (),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "unsafe parent directory {}",
                    path.to_string_lossy().escape_default()
                )));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if !create {
                    return Ok(());
                }
                fs::DirBuilder::new().mode(0o700).create(&path)?;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(super) fn existing(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match read(path, false) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) fn atomic(path: &Path, data: &[u8], before: Option<&[u8]>) -> io::Result<()> {
    let parent = path.parent().unwrap();
    parents(parent, true)?;
    sweep(parent, false)?;
    let mut tmp = temporary().prefix(&temporary_name()).tempfile_in(parent)?;
    tmp.write_all(data)?;
    if before.is_some()
        && [
            ".codex/hooks.json",
            ".gemini/config/hooks.json",
            ".codex/config.toml",
            ".claude/settings.json",
        ]
        .iter()
        .any(|name| path.ends_with(name))
    {
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || meta.mode() & 0o7022 != 0 {
            return Err(io::Error::other("unsafe hook file mode"));
        }
        tmp.as_file().set_permissions(meta.permissions())?;
    }
    if path.ends_with(".claude/bot-housekeeping-hook.sh")
        || path.ends_with(".claude/notes-after-compaction.sh")
    {
        tmp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    tmp.as_file().sync_all()?;
    parents(parent, false)?;
    if existing(path)?.as_deref() != before {
        return Err(io::Error::other("file changed before replacement"));
    }
    if before.is_none() {
        tmp.persist_noclobber(path)?;
    } else {
        tmp.persist(path)?;
    }
    fs::File::open(parent)?.sync_all()
}

const PRESERVE_UNSAFE: &str = "preserve file with unsafe mode, first run chmod go-w on";

fn unsafe_mode(relative: &Path) -> io::Error {
    io::Error::other(format!(
        "unsafe install file mode, first run chmod go-w on {}",
        relative.to_string_lossy().escape_default()
    ))
}

impl Install {
    pub(super) fn plan_link(&mut self, name: &str, explicit: bool) -> io::Result<bool> {
        const PYTHON_OP: &str = "c247277129f9e2883946603728b1f3e40bd42ad505c7bce66432567b69659e26";
        let root = Paths::new(&self.home)?.data();
        if crate::update::release(&root, "current")?.is_none() {
            if explicit {
                return Err(io::Error::other(format!(
                    "install a release of Ikarus before linking {name}"
                )));
            }
            return Ok(false);
        }
        if name == IKARUS && !crate::update::answers(&root, "current", "ikarus")? {
            self.plan_unlink(&root)?;
            return Ok(true);
        }
        let path = self.home.join(name);
        let before = Snapshot::inspect(&path)?;
        // A shell wrapper would rediscover itself on PATH. The Rust alias skips its own inode.
        let target = PathBuf::from("../share/slop/current/slop");
        let adopt = match &before.value {
            Entry::Missing => false,
            Entry::File(hash, mode)
                if name == OP
                    && mode & 0o7022 == 0
                    && slop_core::api::hex::encode(hash) == PYTHON_OP =>
            {
                true
            }
            Entry::Link(link) if Self::is_ours(link, &root) => {
                return Ok(true);
            }
            _ => {
                self.report("preserve foreign", &path);
                return Ok(true);
            }
        };
        self.report(if adopt { "review replacement" } else { "link" }, &path);
        self.actions.push(Change {
            path,
            before,
            after: Entry::Link(target),
            bytes: vec![],
            adopt,
        });
        Ok(true)
    }

    fn is_ours(link: &Path, root: &Path) -> bool {
        link == Path::new("../share/slop/current/slop") || link == root.join("current/slop")
    }

    /// The name that hooks may call once this installation is done. A foreign or missing program cannot answer a guard.
    pub(super) fn hook_name(&mut self) -> io::Result<&'static str> {
        let path = self.home.join(IKARUS);
        let root = Paths::new(&self.home)?.data();
        let planned = self.actions.iter().find(|change| change.path == path);
        let entry = match planned {
            Some(change) => change.after.clone(),
            None => Snapshot::inspect(&path)?.value,
        };
        Ok(match entry {
            Entry::Link(link) if Self::is_ours(&link, &root) => {
                if crate::update::answers(&root, "current", "ikarus")? {
                    "ikarus"
                } else {
                    "slop"
                }
            }
            Entry::Missing => "slop",
            _ => {
                self.changes.push(
                    "hooks keep ~/.local/bin/slop, because ~/.local/bin/ikarus is another program"
                        .into(),
                );
                "slop"
            }
        })
    }

    /// The rules of a release from before the second name know only `slop`, so that name must not start such a release.
    fn plan_unlink(&mut self, root: &Path) -> io::Result<()> {
        let path = self.home.join(IKARUS);
        let before = Snapshot::inspect(&path)?;
        if matches!(&before.value, Entry::Link(link) if Self::is_ours(link, root)) {
            self.report("unlink", &path);
            self.actions.push(Change {
                path,
                before,
                after: Entry::Missing,
                bytes: vec![],
                adopt: false,
            });
        }
        Ok(())
    }

    /// Without a person's word, the part of Ikarus in a shared file changes only while the file is as Ikarus left it.
    pub(super) fn holds(
        &mut self,
        path: &Path,
        before: &Snapshot,
        bytes: &[u8],
    ) -> io::Result<bool> {
        if !self.keeps || self.state.owns(path, before) {
            return Ok(false);
        }
        let Some(old) = existing(path)? else {
            return Ok(false);
        };
        let toml = path.extension().is_some_and(|ext| ext == "toml");
        let json = |data: &[u8]| -> io::Result<serde_json::Value> {
            serde_json::from_slice(data).map_err(io::Error::other)
        };
        let value = |data: &[u8]| {
            if toml {
                let text = std::str::from_utf8(data).map_err(io::Error::other)?;
                let table: toml::Table = toml::from_str(text).map_err(io::Error::other)?;
                serde_json::to_value(table).map_err(io::Error::other)
            } else {
                json(data)
            }
        };
        if old.is_empty() {
            return Ok(false);
        }
        let (mut old, mut new) = (value(&old)?, value(bytes)?);
        // A new name of the program is no change by a person.
        hooks::rename(&mut old, self.hooks);
        let known = self.state.files.contains_key(path);
        let taken = if toml {
            let trust = |settings: &mut serde_json::Value| {
                let hooks = settings.get_mut("hooks").and_then(|v| v.as_object_mut());
                hooks.and_then(|v| v.remove("state")).unwrap_or_default()
            };
            let (old, new) = (trust(&mut old), trust(&mut new));
            // A new hook needs new trust. Trust that is gone for the same hook was taken away by a person.
            let mut same = true;
            let hooks = |c: &&Change| c.path.ends_with(".codex/hooks.json");
            if let Some(change) = self.actions.iter().find(hooks) {
                let mut saved = json(&existing(&change.path)?.unwrap_or(b"{}".into()))?;
                hooks::rename(&mut saved, self.hooks);
                same = saved == json(&change.bytes)?;
            }
            same && new
                .as_object()
                .is_some_and(|new| new.keys().any(|key| old[key]["trusted_hash"].is_null()))
        } else {
            !keeps(&new, &old)
        };
        if !(known && taken) && keeps(&old, &new) {
            return Ok(false);
        }
        self.report(HELD, path);
        Ok(true)
    }

    pub(super) fn plan_file(
        &mut self,
        path: PathBuf,
        before: Snapshot,
        mut bytes: Vec<u8>,
        reset: bool,
    ) -> io::Result<()> {
        let relative = path.strip_prefix(&self.home).map_err(io::Error::other)?;
        let tool = settings::tool(relative);
        let soul = path.ends_with("SOUL.md");
        let bot = relative.starts_with(&app::orca().bots);
        let mut mode = if path.extension().is_some_and(|ext| ext == "sh") {
            0o700
        } else {
            0o600
        };
        let mut adopt = false;
        if matches!(before.value, Entry::Link(_)) {
            return Err(io::Error::other("unsafe install link"));
        }
        let manifest = path.ends_with("bot.json");
        let detail = self.detail.is_some() && (manifest || path.ends_with("settings.json"));
        let old = if tool || detail {
            existing(&path)?
        } else {
            None
        };
        if detail {
            // Never describe bytes other than the ones bound to the review digest.
            match (&before.value, &old) {
                (Entry::Missing, None) => (),
                (Entry::File(hash, _), Some(data)) if *hash == Sha256::digest(data).as_slice() => {}
                _ => return Err(io::Error::other("target changed during preview")),
            }
        }
        if tool {
            bytes = settings::merge(&self.home, relative, &bytes, old.as_deref(), self.hooks)?;
        }
        let hash = Sha256::digest(&bytes).to_vec();
        if let Entry::File(current, old_mode) = &before.value {
            if *current == hash {
                return Ok(());
            }
            let starter = soul && bots::is_starter(&path, &read(&path, false)?)?;
            let edited = !self.state.owns(&path, &before) && !starter;
            if edited && (tool || bot) && !reset && old_mode & 0o7022 != 0 {
                self.report(PRESERVE_UNSAFE, &path);
                return Ok(());
            }
            if old_mode & 0o7002 != 0
                || old_mode & 0o020 != 0 && path.extension().is_none_or(|ext| ext != "md")
            {
                return Err(unsafe_mode(relative));
            }
            if path.ends_with(".codex/hooks.json")
                || path.ends_with(".gemini/config/hooks.json")
                || path.ends_with(".codex/config.toml")
                || path.ends_with(".claude/settings.json")
            {
                mode = *old_mode;
            }
            if edited {
                let approved = if soul {
                    !self.preview
                        && (reset || self.ask_souls)
                        && crate::onboard::ask(&format!(
                            "Back up and replace your edited {}? Type yes to replace it.",
                            path.display().to_string().escape_default()
                        ))? == "yes"
                } else {
                    reset
                };
                if !approved {
                    if !(tool || bot) || reset || self.ask_souls {
                        self.report("preserve edited file, confirm selected reset for", &path);
                        return Ok(());
                    }
                    adopt = true;
                }
            }
        }
        let verb = if adopt {
            if tool {
                "review merge"
            } else {
                "review replacement"
            }
        } else if tool && before.value != Entry::Missing {
            "merge"
        } else {
            "install"
        };
        self.report(verb, &path);
        if detail && let Some(count) = &mut self.detail {
            diff::summary(
                manifest,
                // Local edits can put arbitrary data in a digest field.
                self.state.owns(&path, &before),
                old.as_deref().unwrap_or(b"{}"),
                &bytes,
                &mut self.changes,
                count,
            );
        }
        self.actions.push(Change {
            path,
            before,
            after: Entry::File(hash, mode),
            bytes,
            adopt,
        });
        Ok(())
    }

    pub(super) fn finish(&mut self, names: &[&Path], approval: Approval<'_>) -> io::Result<()> {
        let review = self.actions.iter().any(|change| change.adopt);
        let reviewed = matches!(approval, Approval::Reviewed(_));
        if review || reviewed {
            // A plain install can replace starter Markdown under umask 0002.
            // Never authorize those group-writable files with a review code.
            if (reviewed || self.preview)
                && let Some(change) = self.actions.iter().find(
                    |change| matches!(change.before.value, Entry::File(_, mode) if mode & 0o022 != 0),
                )
            {
                let relative = change.path.strip_prefix(&self.home).map_err(io::Error::other)?;
                if reviewed {
                    return Err(unsafe_mode(relative));
                }
                self.changes.push(format!(
                    "{}, run install first then repeat install --diff",
                    unsafe_mode(relative)
                ));
                return Ok(());
            }
            let selection = names.iter().collect::<std::collections::BTreeSet<_>>();
            let digest =
                slop_core::api::hex::sha256(serde_json::to_vec(&(selection, &self.actions))?);
            match approval {
                Approval::Reviewed(code) if !review || code != digest => {
                    if let Some(reason) = self
                        .changes
                        .iter()
                        .find(|line| line.starts_with(PRESERVE_UNSAFE))
                    {
                        return Err(io::Error::other(format!("{reason}, repeat install --diff")));
                    }
                    return Err(io::Error::other("review changed, repeat install --diff"));
                }
                Approval::Reviewed(_) => {
                    for message in &mut self.changes {
                        if message.starts_with("review ") {
                            *message = message.replacen("review ", "apply ", 1);
                        }
                    }
                }
                _ if self.preview => self.changes.push(format!(
                    "To apply reviewed changes use --adopt {digest} with the same selection"
                )),
                _ => self
                    .changes
                    .push("preserved edited files, review with install --diff".into()),
            }
        }
        if self.preview {
            return Ok(());
        }
        for change in &self.actions {
            if Snapshot::inspect(&change.path)? != change.before {
                return Err(io::Error::other("target changed after review"));
            }
        }
        for change in std::mem::take(&mut self.actions) {
            if !change.adopt || reviewed {
                self.commit(change, None)?;
            }
        }
        Ok(())
    }
}
