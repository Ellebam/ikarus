//! The way from a unit with a name from before Ikarus to the unit with the new name.

use super::*;

type Call<'a> = &'a mut dyn FnMut(&str, &[&str]) -> io::Result<i32>;

/// The service manager of this computer that owns a unit.
#[derive(Clone, Copy)]
pub(super) struct Manager {
    pub mac: bool,
    pub user: bool,
}

impl Manager {
    pub fn ctl(self, args: &[&str], call: Call) -> io::Result<i32> {
        let mut flags = if self.user { vec!["--user"] } else { vec![] };
        flags.extend_from_slice(args);
        call("/usr/bin/systemctl", &flags)
    }

    pub fn loaded(self, label: &str, target: &str, call: Call) -> io::Result<bool> {
        let code = if self.mac {
            call("/bin/launchctl", &["print", &job(label)])?
        } else {
            self.ctl(&["is-active", target], call)?
        };
        match (self.mac, code) {
            (_, 0) => Ok(true),
            (true, 113) | (false, 3 | 4) => Ok(false),
            _ => success(code).map(|()| false),
        }
    }

    fn stop(self, label: &str, target: &str, call: Call) -> io::Result<()> {
        if !self.mac {
            return success(self.ctl(&["stop", target], call)?);
        }
        let call = |args: &[&str]| call("/bin/launchctl", args);
        if unload_mac(&job(label), call, std::thread::sleep)? {
            return Ok(());
        }
        Err(io::Error::other(format!(
            "launchd did not stop {label} in time, run ikarus node units again"
        )))
    }
}

fn job(label: &str) -> String {
    format!("gui/{}/{label}", rustix::process::getuid().as_raw())
}

pub(super) struct Former {
    pub name: String,
    pub target: String,
    pub base: PathBuf,
}

impl Former {
    pub fn files(&self, mac: bool) -> Vec<PathBuf> {
        let files = inspect::files(&self.name, mac);
        files.iter().map(|file| self.base.join(file)).collect()
    }

    fn running(&self, manager: Manager, call: Call) -> io::Result<bool> {
        manager.loaded(&self.name, &self.target, call)
    }

    fn stop(&self, manager: Manager, call: Call) -> io::Result<()> {
        // launchctl refuses to stop a job that is not loaded. A failed systemd service can still wait for its restart.
        if self.running(manager, call)?
            || !manager.mac && inspect::present(&self.base.join(&self.target))
        {
            manager.stop(&self.name, &self.target, call)?;
        }
        Ok(())
    }

    fn start(&self, manager: Manager, call: Call) -> io::Result<()> {
        if !manager.mac {
            return success(manager.ctl(&["start", &self.target], call)?);
        }
        let domain = format!("gui/{}", rustix::process::getuid().as_raw());
        let path = self.base.join(&self.target);
        let args = ["bootstrap", &domain, &path.to_string_lossy()];
        success(call("/bin/launchctl", &args)?)
    }

    /// Takes the old job away. A stop half way leaves files that the next run and the check see.
    pub fn retire(&self, manager: Manager, call: Call) -> io::Result<()> {
        self.stop(manager, call)?;
        if !manager.mac && inspect::present(&self.base.join(&self.target)) {
            success(manager.ctl(&["disable", &self.target], call)?)?;
        }
        self.remove(self.files(manager.mac), manager, call)
    }

    fn remove(&self, files: Vec<PathBuf>, manager: Manager, call: Call) -> io::Result<()> {
        let mut removed = false;
        for path in files {
            install::parents(path.parent().unwrap(), false)?;
            match std::fs::remove_file(path) {
                Ok(()) => removed = true,
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
        if removed && !manager.mac {
            success(manager.ctl(&["daemon-reload"], call)?)?;
            // systemd lists a service that failed before until this. It refuses when it knows none.
            manager.ctl(&["reset-failed", &format!("{}.service", self.name)], call)?;
        }
        Ok(())
    }
}

/// Jobs of the notes that are still there although their switch is off.
#[derive(Default)]
pub(super) struct Idle {
    pub jobs: Vec<Former>,
    /// Files that a person changed. They stay, and the command that they start does nothing.
    pub edited: Vec<String>,
}

impl Idle {
    pub fn find(home: &Path, units: &[&Unit]) -> io::Result<Self> {
        let base = home.join(inspect::USER);
        let mut idle = Self::default();
        for unit in units {
            let edited = edited(home, unit)?;
            if !edited.is_empty() {
                idle.edited.extend(edited);
                continue;
            }
            for name in [unit.name.to_owned(), former_name(unit.name)] {
                let target = format!("{name}.timer");
                let link = base.join("timers.target.wants").join(&target);
                let job = Former {
                    name,
                    base: base.clone(),
                    target,
                };
                // A file without its link means that a person switched it off.
                if inspect::present(&link)
                    || !inspect::present(&base.join(&job.target))
                        && job.files(false).iter().any(|f| inspect::present(f))
                {
                    idle.jobs.push(job);
                }
            }
        }
        Ok(idle)
    }

    /// The link goes last, so a run that stops leaves nothing that looks like the choice of a person.
    pub fn withdraw(
        &self,
        mut call: impl FnMut(&str, &[&str]) -> io::Result<i32>,
    ) -> io::Result<()> {
        let manager = Manager {
            mac: false,
            user: true,
        };
        for job in &self.jobs {
            job.stop(manager, &mut call)?;
            let mut files = job.files(false);
            files.reverse();
            job.remove(files, manager, &mut call)?;
        }
        Ok(())
    }
}

/// Loads a unit. While the old one is there, the new one must prove that it is loaded.
pub(super) fn start(
    home: &Path,
    job: &inspect::Job,
    manager: Manager,
    call: &mut impl FnMut(&str, &[&str]) -> io::Result<i32>,
) -> io::Result<()> {
    let Some(old) = &job.former else {
        return activate(home, job, manager, call);
    };
    let running = old.running(manager, call)?;
    if !running && !old.files(manager.mac).iter().any(|f| inspect::present(f)) {
        return activate(home, job, manager, call);
    }
    let result = (|| {
        // Two services cannot share one port. Two timers can overlap for a moment.
        if job.continuous {
            old.stop(manager, call)?;
        }
        activate(home, job, manager, call)?;
        if manager.loaded(job.label, &job.target, call)? {
            return Ok(());
        }
        Err(io::Error::other(format!("{} did not start", job.label)))
    })();
    if let Err(error) = &result {
        // The new job may run although its start reported an error. Its files go next, so nothing would name it.
        let _ = manager.stop(job.label, &job.target, call);
        if !manager.mac {
            let _ = manager.ctl(&["disable", &job.target], call);
        }
        if job.continuous && running {
            old.start(manager, call).map_err(|e| {
                io::Error::other(format!("{error}, could not start {} again: {e}", old.name))
            })?;
        }
    }
    result
}
