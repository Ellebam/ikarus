use super::*;
use std::{collections::BTreeSet, os::unix::fs::MetadataExt};

/// The folder of the jobs of a login on Linux.
pub(super) const USER: &str = ".config/systemd/user";

pub(super) struct Change {
    pub path: PathBuf,
    pub text: String,
    pub before: Option<Vec<u8>>,
}

impl Change {
    pub fn restore(&self) -> io::Result<()> {
        if let Some(before) = &self.before {
            return install::atomic(&self.path, before, Some(self.text.as_bytes()));
        }
        install::parents(self.path.parent().unwrap(), false)?;
        if read(&self.path, false)? != self.text.as_bytes() {
            return Err(io::Error::other("unit changed during activation"));
        }
        std::fs::remove_file(&self.path)
    }
}

pub(super) struct Job {
    pub label: &'static str,
    pub user: bool,
    pub target: String,
    pub changes: Vec<Change>,
    pub conflict: Option<&'static str>,
    pub continuous: bool,
    pub former: Option<Former>,
    /// A person switched it off. Its files are renewed, but it does not start.
    pub off: bool,
}

impl Job {
    /// The link through which systemd starts a job at each login.
    fn link(base: &Path, target: &str) -> PathBuf {
        let kind = if target.ends_with(".timer") {
            "timers"
        } else {
            "default"
        };
        base.join(format!("{kind}.target.wants")).join(target)
    }

    /// Makes the link of a new job before its file. So a file without a link always means that a person switched it off.
    pub fn link_first(&self, home: &Path) -> io::Result<Option<PathBuf>> {
        let base = home.join(USER);
        let (file, link) = (base.join(&self.target), Self::link(&base, &self.target));
        if present(&file) || present(&link) {
            return Ok(None);
        }
        install::parents(link.parent().unwrap(), true)?;
        std::os::unix::fs::symlink(file, &link)?;
        Ok(Some(link))
    }

    pub fn is_off(&self, home: &Path) -> bool {
        let base = home.join(USER);
        let old = self.former.iter().map(|old| &old.target);
        let names: Vec<_> = old.chain([&self.target]).collect();
        names.iter().any(|name| present(&base.join(name)))
            && !names.iter().any(|name| present(&Self::link(&base, name)))
    }
}

pub(super) fn present(path: &Path) -> bool {
    !matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

// The applet has its own Drive grant. Reject replaceable paths before trusting its helper.
fn trusted(home: &Path, relative: &str, executable: bool) -> bool {
    let file = home.join(relative);
    let mut path = home.to_owned();
    for component in Path::new(relative).components() {
        path.push(component);
        let Ok(meta) = path.symlink_metadata() else {
            return false;
        };
        if meta.uid() != rustix::process::getuid().as_raw() || meta.mode() & 0o022 != 0 {
            return false;
        }
        if path == file {
            return meta.is_file() && (!executable || meta.mode() & 0o100 != 0);
        }
        if !meta.is_dir() {
            return false;
        }
    }
    false
}

fn applet(home: &Path, errors: &mut Vec<String>) {
    const APP: &str = ".vault-git/VaultCommit.app/Contents/MacOS/applet";
    const HELPER: &str = ".vault-git/bin/vault-commit.sh";
    const EXEC: &str =
        r#"exec "$HOME/.local/share/slop/current/slop" cellar sweep --kind scheduled"#;
    if !trusted(home, APP, true) {
        errors.push(format!("{APP}: missing or unsafe applet executable"));
    }
    if !trusted(home, HELPER, false)
        || !read(&home.join(HELPER), false).is_ok_and(|data| {
            let Ok(script) = std::str::from_utf8(&data) else {
                return false;
            };
            let script = script.strip_prefix("#!/bin/bash\n").unwrap_or(script);
            script.strip_suffix('\n').unwrap_or(script) == EXEC
        })
    {
        errors.push(format!(
            "{HELPER}: missing, unsafe or drifted helper, expected {EXEC}"
        ));
    }
}

pub(super) fn files(name: &str, mac: bool) -> Vec<String> {
    if mac {
        vec![format!("{name}.plist")]
    } else {
        vec![
            format!("timers.target.wants/{name}.timer"),
            format!("default.target.wants/{name}.service"),
            format!("{name}.service"),
            format!("{name}.timer"),
        ]
    }
}

/// What is left of the unit with the old name. The check names it. A change over refuses what it would lose.
fn leftovers(old: &Former, name: &str, mac: bool, check: bool, errors: &mut Vec<String>) {
    for path in old.files(mac) {
        if let Err(e) = install::parents(path.parent().unwrap(), false) {
            errors.push(format!("{}: {e}", path.display()));
        } else if !present(&path) {
            continue;
        } else if path.parent() == Some(&old.base) && path.is_symlink() {
            errors.push(format!(
                "{}: old name of {name} and only a link, as systemctl mask leaves it. Remove the link, then run ikarus node units",
                path.display()
            ));
        } else if check {
            errors.push(format!(
                "{}: old name of {name}, run ikarus node units",
                path.display()
            ));
        } else if path.parent() == Some(&old.base)
            && let Err(e) = read(&path, false)
        {
            errors.push(format!("{}: {e}", path.display()));
        }
    }
    for kind in ["service", "timer"] {
        let own = old.base.join(format!("{}.{kind}.d", old.name));
        if !mac && present(&own) {
            errors.push(format!(
                "{}: own settings under the old name, first rename the folder to {name}.{kind}.d",
                own.display()
            ));
        }
    }
}

fn folder(home: &Path, unit: &Unit, mac: bool) -> PathBuf {
    if unit.account != Account::Agent {
        "/etc/systemd/system".into()
    } else if mac {
        home.join("Library/LaunchAgents")
    } else {
        home.join(USER)
    }
}

/// Old files of jobs that this computer does not run any more. No new job replaces them, so nothing takes them away.
pub(super) fn switched_off<'a>(
    home: &Path,
    units: impl Iterator<Item = &'a Unit>,
    mac: bool,
) -> Vec<String> {
    let mut errors = vec![];
    for unit in units {
        for file in files(&former_name(unit.name), mac) {
            let path = folder(home, unit, mac).join(file);
            if present(&path) {
                errors.push(format!(
                    "{}: old name of {}, which is switched off here, stop and remove the old job",
                    path.display(),
                    unit.name
                ));
            }
        }
    }
    errors
}

fn conflicts(base: &Path, name: &str, mac: bool, errors: &mut Vec<String>) {
    for file in files(name, mac) {
        let path = base.join(&file);
        if install::parents(path.parent().unwrap(), false).is_err() || present(&path) {
            errors.push(format!("{file}: duplicate or conflicting schedule"));
        }
    }
}

pub(super) fn plan(
    home: &Path,
    units: &[&Unit],
    mac: bool,
    check: bool,
    secondary: bool,
) -> io::Result<Vec<Job>> {
    let user_dir = home.join(if mac { "Library/LaunchAgents" } else { USER });
    let mut errors = Vec::new();
    let mut jobs = Vec::new();
    let mut names = BTreeSet::new();
    if secondary {
        for name in [
            "ikarus-weekly",
            "ikarus-starlog",
            "slop-weekly",
            "slop-glean",
        ] {
            conflicts(&user_dir, name, mac, &mut errors);
        }
    }
    for unit in units {
        validate(unit)?;
        if !names.insert(unit.name) {
            errors.push(format!("{}: duplicate unit declaration", unit.name));
            continue;
        }
        let conflict = match (mac, unit.name) {
            (true, "ikarus-meter") => Some("local.host-meter"),
            (true, "ikarus-mainframe") => Some("slop-cellar"),
            (true, "ikarus-weekly") => Some("local.weekly"),
            (true, "ikarus-starlog") => Some("local.glean"),
            (false, "ikarus-meter") => Some("slopmeister-host-meter"),
            (false, "ikarus-mainframe") => Some("vault-commit"),
            (false, "ikarus-drive-mainframe") => Some("drive-sync-vault"),
            _ => None,
        };
        if let Some(name) = conflict {
            conflicts(&user_dir, name, mac, &mut errors);
        }
        if unit.schedule == Schedule::Weekly
            && let Err(e) = schedule::prepare(home, unit.args[2])
        {
            errors.push(format!("{}: {e}", unit.name));
        }
        let user = unit.account == Account::Agent;
        let base = &folder(home, unit, mac);
        let verify_only = mac && unit.name == "ikarus-mainframe";
        let label = if verify_only {
            applet(home, &mut errors);
            "local.vault-commit"
        } else {
            unit.name
        };
        let files = if mac {
            if !user {
                errors.push(format!("{label}: server units require Linux"));
                continue;
            }
            vec![(
                format!("{label}.plist"),
                plist(
                    unit,
                    home.to_str()
                        .ok_or_else(|| io::Error::other("invalid home"))?,
                ),
            )]
        } else {
            systemd(unit)
        };
        let target = files.last().unwrap().0.clone();
        // The macOS vault job keeps its own name, so its conflict above covers the old one.
        let former = (!verify_only).then(|| {
            let name = former_name(unit.name);
            Former {
                target: target.replacen(unit.name, &name, 1),
                name,
                base: base.to_owned(),
            }
        });
        if let Some(old) = &former {
            leftovers(old, unit.name, mac, check, &mut errors);
        }
        let mut changes = vec![];
        for (name, text) in files {
            let path = base.join(&name);
            let before = match install::parents(base, false).and_then(|()| read(&path, false)) {
                Ok(data) if data == text.as_bytes() => continue,
                Ok(data) => Some(data),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => {
                    errors.push(format!("{name}: {e}"));
                    continue;
                }
            };
            if check || verify_only {
                let problem = if before.is_none() {
                    "missing unit"
                } else {
                    "unit drift"
                };
                errors.push(format!("{}: {problem}", path.display()));
            } else {
                changes.push(Change { path, text, before });
            }
        }
        jobs.push(Job {
            label,
            user,
            target,
            changes,
            conflict,
            continuous: unit.schedule == Schedule::Continuous,
            former,
            off: false,
        });
    }
    if errors.is_empty() {
        Ok(jobs)
    } else {
        Err(io::Error::other(errors.join("\n")))
    }
}
