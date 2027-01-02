//! The server of Ikarus as a service of this login on Linux.
//! The app writes and starts its own unit. This part brings the program and the memory limit, and looks whether both hold.

use crate::{install, units};
use serde_json::{Value, json};
use slop_core::{hex, process};
use std::{
    fs,
    io::{self, BufRead, Write},
    os::unix::{
        fs::{DirBuilderExt, symlink},
        net::UnixStream,
    },
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
};

const UNIT: &str = "ikarus-serve.service";
const GROUP: &str = "ikarus.slice";
const AGAIN: &str = "ikarus onboard --step service";
const NO_PACKAGE: &str = "The file is no package of the server. Nothing was changed.";
/// The smallest limit in MiB. The server and one agent took 1.22 GB together, and without swap a limit is a real end.
const FLOOR: u64 = 1536;
/// The smallest memory in MiB, so the limit leaves 1 GiB for everything else.
const NEED: u64 = FLOOR + 1024;

/// The file of the limit, as this and older versions write it.
fn limit(size: &str) -> String {
    format!(
        "# The most memory that the server of Ikarus and all its terminals take together.\n# Change the number, then run systemctl --user daemon-reload. Open terminals stay.\n[Slice]\nMemoryMax={size}\nMemorySwapMax=0\n"
    )
}

/// Every size that this file ever wrote: a quarter of the memory, and the smallest limit where a quarter is less.
fn sizes() -> [String; 2] {
    ["25%".into(), format!("{FLOOR}M")]
}

/// The memory in bytes as systemd counts it, so a container with a limit of its own has only that.
fn memory() -> io::Result<u64> {
    let info = fs::read_to_string("/proc/meminfo")?;
    let all = info
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:")?.split_whitespace().next())
        .and_then(|kib| kib.parse::<u64>().ok())
        .ok_or_else(|| fault("The system does not say how much memory it has."))?;
    let held = fs::read_to_string("/sys/fs/cgroup/memory.max").unwrap_or_default();
    Ok(held.trim().parse().unwrap_or(u64::MAX).min(all * 1024))
}

pub(crate) struct Service<'a> {
    home: &'a Path,
    root: PathBuf,
    units: PathBuf,
}

fn fault(text: impl Into<String>) -> io::Error {
    io::Error::other(text.into())
}

/// Removes a folder. Unpacking goes on for a moment after its command was killed and can write into it meanwhile.
fn clear(folder: &Path) -> io::Result<()> {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match fs::remove_dir_all(folder) {
            Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty && Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(20));
            }
            done => return done,
        }
    }
}

impl<'a> Service<'a> {
    pub(crate) fn new(home: &'a Path) -> Self {
        Self {
            home,
            root: home.join(".local/share/ikarus-server"),
            units: home.join(".config/systemd/user"),
        }
    }

    /// Whether a package was set up here, also when its service is gone.
    pub(crate) fn known(&self) -> bool {
        self.root.join("current").symlink_metadata().is_ok()
    }

    fn launcher(&self) -> PathBuf {
        self.root.join("current/bin/orca-ide")
    }

    /// Runs a program with the same few settings each time, so nothing of this terminal gets into the service.
    fn call(
        &self,
        program: &Path,
        args: &[&str],
        home: &Path,
        seconds: u64,
    ) -> io::Result<process::Output> {
        let uid = rustix::process::getuid().as_raw();
        let path = format!("{}/.local/bin:/usr/local/bin:/usr/bin:/bin", home.display());
        process::run(
            std::process::Command::new(program)
                .env_clear()
                .env("HOME", home)
                .env("PATH", path)
                .env("LANG", "C.UTF-8")
                .env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"))
                .args(args),
            Duration::from_secs(seconds),
            4 * 1024 * 1024,
        )
    }

    fn systemctl(&self, args: &[&str]) -> io::Result<String> {
        let mut all = vec!["--user"];
        all.extend(args);
        let out = self.call(Path::new("/usr/bin/systemctl"), &all, self.home, 120)?;
        if out.code != 0 {
            return Err(fault(format!(
                "systemctl {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().into())
    }

    fn property(&self, unit: &str, name: &str) -> io::Result<String> {
        self.systemctl(&["show", "--value", &format!("--property={name}"), unit])
    }

    /// Unpacks a package beside the others and gives it its place in one step, so a stop in between leaves nothing half done.
    fn unpack(&self, package: &Path, checksum: &str) -> io::Result<PathBuf> {
        let data = fs::read(package).map_err(|e| fault(format!("{}: {e}", package.display())))?;
        let found = hex::sha256(&data);
        if found != checksum.to_ascii_lowercase() {
            return Err(fault(format!(
                "The package has the checksum {found} and not the one you named. Nothing was changed."
            )));
        }
        let versions = self.root.join("versions");
        install::parents(&versions, true)?;
        let place = versions.join(&found);
        for entry in fs::read_dir(&versions)? {
            let path = entry?.path();
            if path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(".new-"))
            {
                clear(&path)?;
            }
        }
        if place.join("bin/orca-ide").is_file() {
            return place.canonicalize();
        }
        let staged = tempfile::Builder::new()
            .prefix(".new-")
            .tempdir_in(&versions)?;
        // The checked bytes get a copy of their own, because another program can swap the named file.
        let (file, folder) = (staged.path().join("package"), staged.path().join("program"));
        fs::write(&file, &data)?;
        fs::DirBuilder::new().mode(0o700).create(&folder)?;
        let (file, text) = (file.to_string_lossy(), folder.to_string_lossy());
        let tar = Path::new("/usr/bin/tar");
        let list = self.call(tar, &["-tzf", &file], self.home, 120)?;
        let names = String::from_utf8_lossy(&list.stdout).into_owned();
        let safe = |name: &str| {
            Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        };
        if list.code != 0 || names.is_empty() || !names.lines().all(safe) {
            return Err(fault(NO_PACKAGE));
        }
        let out = self.call(
            tar,
            &[
                "-C",
                &text,
                "--strip-components=1",
                "--no-same-owner",
                "-xzf",
                &file,
            ],
            self.home,
            300,
        )?;
        if out.code != 0 {
            return Err(fault(format!(
                "The package could not be unpacked: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        // A package of Orca would write into the folders of Orca, so it says its name first, in an empty home.
        let empty = tempfile::tempdir()?;
        let program = folder.join("bin/orca-ide");
        if !program.is_file() {
            return Err(fault(NO_PACKAGE));
        }
        let unit = self.wanted(&program, &program, empty.path())?;
        if unit.name != UNIT {
            return Err(fault(format!(
                "The package sets up {} and not {UNIT}. Nothing was changed.",
                unit.name
            )));
        }
        if place.is_dir() {
            fs::remove_dir_all(&place)?;
        }
        fs::rename(folder, &place)?;
        place.canonicalize()
    }

    /// What the app would write as its service. It changes nothing.
    fn wanted(&self, program: &Path, command: &Path, home: &Path) -> io::Result<Unit> {
        let command = command.to_string_lossy();
        let args = [
            "serve",
            "service",
            "install",
            "--dry-run",
            "--json",
            "--command",
            &command,
        ];
        let out = self.call(program, &args, home, 60)?;
        let answer: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        let field = |name: &str| answer["result"][name].as_str().map(str::to_owned);
        match (field("name"), field("content")) {
            (Some(name), Some(content)) => Ok(Unit { name, content }),
            _ => Err(fault(
                "The package does not say how it starts as a service.",
            )),
        }
    }

    fn version(&self) -> Option<PathBuf> {
        self.root.join("current").canonicalize().ok()
    }

    /// The folder of the version whose server runs now.
    fn running(&self) -> io::Result<Option<PathBuf>> {
        if self.property(UNIT, "ActiveState")? != "active" {
            return Ok(None);
        }
        let pid = self.property(UNIT, "MainPID")?;
        let exe = fs::read_link(format!("/proc/{pid}/exe")).ok();
        let versions = self.root.join("versions").canonicalize()?;
        Ok(exe.and_then(|exe| {
            let name = exe.strip_prefix(&versions).ok()?.components().next()?;
            Some(versions.join(name))
        }))
    }

    fn answers(&self) -> bool {
        let out = self.call(&self.launcher(), &["status", "--json"], self.home, 20);
        out.ok()
            .and_then(|out| serde_json::from_slice::<Value>(&out.stdout).ok())
            .is_some_and(|v| v["result"]["runtime"]["reachable"] == true)
    }

    fn switch(&self, place: &Path) -> io::Result<()> {
        let next = self.root.join(".current-new");
        if next.symlink_metadata().is_ok() {
            fs::remove_file(&next)?;
        }
        symlink(
            Path::new("versions").join(place.file_name().unwrap_or_default()),
            &next,
        )?;
        fs::rename(next, self.root.join("current"))
    }

    /// A limit that is only written down holds nothing, so it is read from the system.
    fn limit(&self) -> io::Result<String> {
        let group = self.property(GROUP, "ControlGroup")?;
        let held =
            fs::read_to_string(format!("/sys/fs/cgroup{group}/memory.max")).unwrap_or_default();
        match held.trim().parse::<u64>() {
            Ok(bytes) => Ok(format!("{:.1} GB", bytes as f64 / 1e9)),
            Err(_) => Err(fault(format!(
                "The server runs, but no memory limit holds it. Look at MemoryMax in {}, then run {AGAIN}.",
                self.units.join(GROUP).display()
            ))),
        }
    }

    /// Versions that nothing runs from any more. Terminals from before an update still use theirs.
    fn tidy(&self) -> io::Result<()> {
        let versions = self.root.join("versions").canonicalize()?;
        let mut used: Vec<PathBuf> = self.version().into_iter().collect();
        for entry in fs::read_dir("/proc")? {
            let dir = entry?.path();
            used.extend(fs::read_link(dir.join("exe")).ok());
            let line = fs::read(dir.join("cmdline")).unwrap_or_default();
            used.extend(
                line.split(|b| *b == 0)
                    .map(|w| PathBuf::from(String::from_utf8_lossy(w).into_owned())),
            );
        }
        for entry in fs::read_dir(&versions)? {
            let path = entry?.path();
            if !used.iter().any(|one| one.starts_with(&path)) {
                fs::remove_dir_all(path)?;
            }
        }
        Ok(())
    }

    /// The app writes the checksum of its text into the first line of its unit, so the file itself says whether a person changed it.
    fn untouched(&self) -> io::Result<()> {
        let unit = self.units.join(UNIT);
        let stock = match unit.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => true,
            Ok(file) if file.is_file() => {
                stock(&fs::read(&unit).map_err(|e| fault(format!("{}: {e}", unit.display())))?)
            }
            _ => false,
        };
        if stock {
            return Ok(());
        }
        Err(fault(format!(
            "You changed {0}. Move your lines into {0}.d/override.conf, each below the heading of its part such as [Service], delete the changed file and run the command again. Nothing was changed.",
            unit.display()
        )))
    }

    /// Nothing here starts for a login that systemd does not serve, for another home or from inside a worker.
    fn ready(&self) -> io::Result<()> {
        if !cfg!(target_os = "linux") {
            return Err(fault("The service needs Linux with systemd."));
        }
        if worker() {
            return Err(fault(
                "This does not work in a terminal of Orca or Ikarus. Run it outside of them, for example in a login over SSH.",
            ));
        }
        match units::session(self.home)? {
            units::Session::Ready => (),
            units::Session::Foreign => {
                return Err(fault(format!(
                    "{} is not the home folder of this login.",
                    self.home.display()
                )));
            }
            units::Session::Missing => {
                return Err(fault(
                    "systemd does not answer for this login. Run sudo loginctl enable-linger \"$USER\" and sign in again.",
                ));
            }
        }
        if let Some(unit) = self.masked()? {
            return Err(fault(format!(
                "You masked {unit}. Run systemctl --user unmask {unit} first."
            )));
        }
        Ok(())
    }

    fn masked(&self) -> io::Result<Option<&'static str>> {
        for unit in [UNIT, GROUP] {
            if self.property(unit, "LoadState")? == "masked" {
                return Ok(Some(unit));
            }
        }
        Ok(None)
    }

    /// Without this the service ends with the last sign-out. Only a person with more rights can change it.
    fn lingers(&self) -> bool {
        let uid = rustix::process::getuid().as_raw().to_string();
        let out = self.call(
            Path::new("/usr/bin/loginctl"),
            &["show-user", &uid, "--property=Linger", "--value"],
            self.home,
            10,
        );
        out.is_ok_and(|out| out.stdout.starts_with(b"yes"))
    }

    /// The sentence of the app when it does not listen for other computers, from this start only.
    fn silent(&self) -> io::Result<Option<String>> {
        let start = self.property(UNIT, "InvocationID")?;
        let wanted = format!("_SYSTEMD_INVOCATION_ID={start}");
        let out = self.call(
            Path::new("/usr/bin/journalctl"),
            &["--user", "--no-pager", "-o", "cat", &wanted],
            self.home,
            30,
        )?;
        // The app writes the time in front of each line.
        let text = String::from_utf8_lossy(&out.stdout);
        let mut said = text
            .lines()
            .filter_map(|line| line.find("Ikarus ").map(|at| &line[at..]));
        let silent = |line: &&str| line.starts_with("Ikarus does not listen ");
        let last = said.rfind(|line| silent(line) || line.starts_with("Ikarus listens on "));
        Ok(last.filter(silent).map(str::to_owned))
    }

    /// Terminals or agents in chats of every version, also of a helper whose server is gone.
    fn scopes(&self, names: &str) -> io::Result<usize> {
        let list = self.systemctl(&[
            "list-units",
            "--plain",
            "--no-legend",
            "--state=active",
            "--type=scope",
            names,
        ])?;
        let mut count = 0;
        for unit in list
            .lines()
            .filter_map(|line| line.split_whitespace().next())
        {
            count += usize::from(self.property(unit, "Slice")?.starts_with("ikarus-ptys_"));
        }
        Ok(count)
    }

    /// Asks the server over its own socket, because its program on the disk can be gone.
    fn answer(&self, method: &str, params: Value) -> io::Result<Value> {
        let end = Instant::now() + Duration::from_secs(10);
        let known = fs::read(self.home.join(".config/ikarus-desktop/orca-runtime.json"))?;
        let known: Value = serde_json::from_slice(&known)?;
        let place = known["transports"].as_array().into_iter().flatten();
        let place = place
            .filter(|one| one["kind"] == "unix")
            .find_map(|one| one["endpoint"].as_str())
            .ok_or_else(|| fault("no socket"))?;
        let mut socket = UnixStream::connect(place)?;
        socket.set_read_timeout(Some(Duration::from_secs(10)))?;
        socket.set_write_timeout(Some(Duration::from_secs(10)))?;
        let mut question =
            json!({"id": "ikarus", "authToken": known["authToken"], "method": method});
        if !params.is_null() {
            question["params"] = params;
        }
        socket.write_all(format!("{question}\n").as_bytes())?;
        for line in io::BufReader::new(socket).lines() {
            let mut line: Value = serde_json::from_str(&line?)?;
            if line["id"] == "ikarus" && line["ok"] == true {
                return Ok(line["result"].take());
            }
            if line["id"] == "ikarus" || Instant::now() > end {
                break;
            }
        }
        Err(fault("no answer"))
    }

    /// The chats whose agents have open work, or only those that a new start of the server would end. `None` without a server.
    /// A server that just starts gets some time, and so does a chat that just starts, because a new start keeps it a moment later.
    fn chats(&self, restart: bool) -> io::Result<Option<String>> {
        let end = Instant::now() + Duration::from_secs(15);
        loop {
            if self.property(UNIT, "MainPID")? == "0" {
                return Ok(None);
            }
            let found = self.open(restart).ok();
            if found
                .as_ref()
                .is_some_and(|names| names.is_empty() || !restart)
                || (found.is_some() && Instant::now() > end)
            {
                return Ok(found.map(|names| names.join(", ")));
            }
            if Instant::now() > end {
                let stop = if restart { UNIT } else { GROUP };
                return Err(fault(format!(
                    "The server does not say whether an agent works in a chat. Try again in a minute. To go on without an answer, run systemctl --user stop {stop} and then this command again. What an agent does at that moment can get lost. Nothing was changed."
                )));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    fn open(&self, restart: bool) -> io::Result<Vec<String>> {
        let list = |answer: Value, name: &str| match answer[name].as_array() {
            Some(rows) if answer["truncated"] != true => Ok(rows.clone()),
            _ => Err(fault("no whole list")),
        };
        // For a moment after its start the server lists the agents that went on beside it not at all or as done.
        // The list is true when the server holds as many chats as agents run and connects to no other.
        let whole = restart || {
            let run = self.scopes("orca_provider_*")? as u64;
            let question = json!({"activatedAt": 0, "assessChatRestart": true});
            let known = self.answer("orcad.terminalCensus", question)?;
            known["updateBlockingChats"] == 0 && known["chatSessions"].as_u64() >= Some(run)
        };
        let mut chats = list(self.answer("agent.list", json!({}))?, "agents")?;
        chats.retain(|one| one["kind"] == "chat");
        let (done, mut open): (Vec<_>, Vec<_>) =
            chats.into_iter().partition(|one| one["state"] == "done");
        if restart {
            let done =
                |id: &Value| id.is_string() && done.iter().any(|d| d["orcaSessionId"] == *id);
            open = list(self.answer("updater.restartImpact", Value::Null)?, "chats")?;
            open.retain(|one| !done(&one["sessionId"]));
        }
        if open.is_empty() && !whole {
            return Err(fault("the server does not know all agents yet"));
        }
        Ok(open.iter().map(name).collect())
    }

    /// A service that fails at each start is not active, and systemd still tries again.
    fn runs(&self) -> io::Result<bool> {
        let state = self.property(UNIT, "ActiveState")?;
        Ok(!matches!(state.as_str(), "inactive" | "failed"))
    }

    /// Takes the service and its program away. The data of the app and what a person wrote stay.
    pub(crate) fn take_away(&self) -> io::Result<String> {
        self.ready()?;
        let unit = self.units.join(UNIT).symlink_metadata().is_ok();
        if !self.known() && !unit && !self.runs()? {
            return Ok("no service is set up, nothing changed".into());
        }
        self.untouched()?;
        if unit && !self.launcher().is_file() {
            return Err(fault(format!(
                "The program in {} is gone or not whole, and only it can take its service away. Set it up again with {AGAIN} --from FILE --checksum SHA256, then run this again. Nothing was changed.",
                self.root.display()
            )));
        }
        let open = self.scopes("orca_pty_*")?;
        if open > 0 {
            return Err(fault(format!(
                "Terminals of Ikarus that still run: {open}. Close them first. Nothing was changed."
            )));
        }
        let who = match self.chats(false)? {
            Some(names) if names.is_empty() => String::new(),
            Some(names) => format!("Agents of Ikarus at work: {names}. Wait until they are done."),
            None => match self.scopes("orca_provider_*")? {
                0 => String::new(),
                left => format!("Agents of Ikarus that still run without the server: {left}."),
            },
        };
        if !who.is_empty() {
            return Err(fault(format!(
                "{who} To go on without them, run systemctl --user stop {GROUP} and then this command again. That ends them and every terminal of Ikarus, and what they do at that moment is lost. Nothing was changed."
            )));
        }
        if unit {
            let out = self.call(
                &self.launcher(),
                &["serve", "service", "uninstall", "--json"],
                self.home,
                180,
            )?;
            if out.code != 0 {
                return Err(fault(format!(
                    "The app did not take its service away: {}",
                    reason(&out.stdout)
                )));
            }
        }
        // Without its file, or with settings that systemd may not read, the service can still run. A stop of its group does not reach it then, and the link that starts it at sign-in stays.
        if self.runs()? {
            self.systemctl(&["stop", UNIT])?;
        }
        let link = self.units.join("default.target.wants").join(UNIT);
        if link.symlink_metadata().is_ok() {
            fs::remove_file(link)?;
        }
        // The helpers live beside the service and have no terminal any more.
        self.systemctl(&["stop", GROUP])?;
        let file = self.units.join(GROUP);
        let mut text = String::from("service and program taken away, your data stays");
        match fs::read(&file) {
            Ok(bytes) if sizes().iter().any(|one| bytes == limit(one).as_bytes()) => {
                fs::remove_file(&file)?;
            }
            Ok(_) => text.push_str(&format!(
                "\n  {} stays, because you changed it",
                file.display()
            )),
            Err(_) => (),
        }
        self.systemctl(&["daemon-reload"])?;
        // The link goes last, so a stop in between is finished by the next run.
        let versions = self.root.join("versions");
        if versions.is_dir() {
            clear(&versions)?;
        }
        if self.root.is_dir() {
            clear(&self.root)?;
        }
        Ok(text)
    }

    /// The part of a plain run. It starts nothing that a person did not set up or switched off.
    pub(crate) fn keep(&self) -> io::Result<String> {
        if !self.known() {
            return Ok("Ikarus has no app of its own yet, it works in Orca".into());
        }
        if worker() {
            return Ok(
                "left alone in a terminal of Orca or Ikarus, a run outside of them looks after it"
                    .into(),
            );
        }
        if !matches!(units::session(self.home)?, units::Session::Ready) {
            return Ok("left alone, systemd does not serve this home".into());
        }
        let file = self.units.join(UNIT).symlink_metadata().is_ok();
        if self.masked()?.is_some() || (file && self.property(UNIT, "UnitFileState")? != "enabled")
        {
            return Ok(format!(
                "the service is switched off and stays so, {AGAIN} switches it on"
            ));
        }
        self.set_up(None)
    }

    /// Whether the server runs from this version, with the file that this version writes.
    fn holds(&self, place: &Path) -> io::Result<bool> {
        let wanted = self.wanted(&self.launcher(), &self.launcher(), self.home)?;
        let written = fs::read_to_string(self.units.join(UNIT)).unwrap_or_default();
        let enabled = self.property(UNIT, "UnitFileState")? == "enabled";
        Ok(written == wanted.content && enabled && self.running()?.as_deref() == Some(place))
    }

    /// Whether the server goes on without a new start, when this package or none is set up.
    fn stays(&self, sum: Option<&str>) -> bool {
        self.version().is_some_and(|now| {
            sum.is_none_or(|sum| now.ends_with(sum)) && self.holds(&now).unwrap_or(false)
        })
    }

    pub(crate) fn set_up(&self, package: Option<(&Path, &str)>) -> io::Result<String> {
        self.ready()?;
        self.untouched()?;
        let file = self.units.join(GROUP);
        let old = file.symlink_metadata().is_ok();
        let old = old.then(|| fs::read(&file).unwrap_or_default());
        let stock = |old: &Vec<u8>| sizes().iter().any(|one| *old == limit(one).as_bytes());
        // A limit that a person changed stays, also on a small computer.
        let size = if old.as_ref().is_none_or(stock) {
            let (all, mib) = (memory()?, 1024 * 1024);
            if all < NEED * mib {
                return Err(fault(format!(
                    "This computer has {:.1} GB of memory and the server with one agent needs at least {:.1} GB. Nothing was changed.",
                    all as f64 / 1e9,
                    (NEED * mib) as f64 / 1e9
                )));
            }
            let [quarter, floor] = sizes().map(|one| limit(&one));
            Some(if all / 4 < FLOOR * mib {
                floor
            } else {
                quarter
            })
        } else {
            None
        };
        let sum = package.map(|(_, sum)| sum.to_ascii_lowercase());
        if !self.stays(sum.as_deref()) {
            let chats = self.chats(true)?.unwrap_or_default();
            if !chats.is_empty() {
                return Err(fault(format!(
                    "The server has to start again, and that ends agents in chats: {chats}. Wait until they are done. To go on without them, run systemctl --user stop {UNIT} and then this command again. What they do at that moment is lost. Nothing was changed."
                )));
            }
        }
        let fresh = package
            .map(|(file, sum)| self.unpack(file, sum))
            .transpose();
        if fresh.is_err() {
            // Only folders that are empty go, so a refused package leaves nothing behind.
            let _ = fs::remove_dir(self.root.join("versions"))
                .and_then(|()| fs::remove_dir(&self.root));
        }
        let fresh = fresh?;
        let before = self.version();
        let Some(place) = fresh.or_else(|| before.clone()) else {
            return Err(fault(format!(
                "No package was set up yet. Name one with {AGAIN} --from FILE --checksum SHA256."
            )));
        };
        let mut changed = vec![];
        if let Some(size) = size.filter(|size| old.as_deref() != Some(size.as_bytes())) {
            install::atomic(&file, size.as_bytes(), old.as_deref())?;
            changed.push("memory limit written");
        }
        self.systemctl(&["daemon-reload"])?;
        // The server that runs hides such a fault until its next start.
        if self.property(UNIT, "LoadState")? == "bad-setting" {
            return Err(fault(format!(
                "systemd refuses your lines in {}.d, so the service cannot start again. Run systemctl --user status {UNIT} to see why, correct them and run this again.",
                self.units.join(UNIT).display()
            )));
        }
        if before.as_ref() != Some(&place) {
            self.switch(&place)?;
            changed.push(if before.is_some() {
                "program updated"
            } else {
                "program set up"
            });
        }
        if !self.holds(&place)? {
            // After several faults systemd refuses each start until this. It fails for a service that systemd does not hold, which has no faults.
            let _ = self.systemctl(&["reset-failed", UNIT]);
            let command = self.launcher();
            let out = self.call(
                &command,
                &[
                    "serve",
                    "service",
                    "install",
                    "--json",
                    "--command",
                    &command.to_string_lossy(),
                ],
                self.home,
                180,
            )?;
            if out.code != 0 {
                return Err(fault(format!(
                    "The app did not set up its service: {}",
                    reason(&out.stdout)
                )));
            }
            changed.push("service started");
        }
        if !(0..60).any(|_| {
            self.answers() || {
                std::thread::sleep(Duration::from_secs(1));
                false
            }
        }) {
            return Err(fault(format!(
                "The service does not answer. Read journalctl --user -u {UNIT}. The version before is still in {}.",
                self.root.join("versions").display()
            )));
        }
        self.tidy()?;
        let state = if changed.is_empty() {
            "ok, nothing changed".into()
        } else {
            changed.join(", ")
        };
        let mut text = format!("{state}, limit {}", self.limit()?);
        if let Some(why) = self.silent()? {
            text.push_str(&format!("\n  {why}"));
        }
        if !self.lingers() {
            text.push_str("\n  It ends when you sign out. To keep it, run sudo loginctl enable-linger \"$USER\"");
        }
        Ok(text)
    }
}

/// A chat as its person knows it. The name is a text of anyone, so signs that steer a terminal are written out.
fn name(chat: &Value) -> String {
    let title = chat["title"].as_str().or(chat["agent"].as_str());
    let folder = chat["worktreeId"].as_str().unwrap_or_default();
    let folder = folder.rsplit('/').next().unwrap_or_default();
    format!(
        "{:?} in {}",
        title.unwrap_or("without a name"),
        folder.escape_debug()
    )
}

/// The sentence in an answer of the app, or the whole answer when it has none.
fn reason(answer: &[u8]) -> String {
    serde_json::from_slice::<Value>(answer)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| String::from_utf8_lossy(answer).trim().into())
}

/// Whether a unit still is what the app wrote, also an older version of the app.
fn stock(unit: &[u8]) -> bool {
    let Some(end) = unit.iter().position(|byte| *byte == b'\n') else {
        return false;
    };
    let wanted = format!(" sha256={}", hex::sha256(&unit[end + 1..]));
    unit.starts_with(b"# Managed by ") && unit[..end].ends_with(wanted.as_bytes())
}

fn worker() -> bool {
    ["SLOPMEISTER_SESSION_WORKSPACE", "ORCA_TERMINAL_HANDLE"]
        .iter()
        .any(|key| std::env::var_os(key).is_some())
}

struct Unit {
    name: String,
    content: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_goes_although_a_killed_command_still_unpacks_into_it() {
        for _ in 0..20 {
            let home = tempfile::tempdir().unwrap();
            let folder = home.path().join(".new-left");
            fs::create_dir(&folder).unwrap();
            let inside = folder.clone();
            let unpacking = std::thread::spawn(move || {
                let end = Instant::now() + Duration::from_millis(60);
                (0..)
                    .take_while(|n| {
                        Instant::now() < end && fs::write(inside.join(n.to_string()), "x").is_ok()
                    })
                    .count()
            });
            let patience = Instant::now() + Duration::from_secs(10);
            while fs::read_dir(&folder).unwrap().next().is_none() {
                assert!(Instant::now() < patience, "nothing was unpacked");
                std::thread::sleep(Duration::from_millis(1));
            }
            clear(&folder).unwrap();
            assert!(!folder.exists());
            assert!(unpacking.join().unwrap() > 0);
        }
    }
}
