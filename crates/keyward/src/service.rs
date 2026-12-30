//! The service: takes calls, asks the rules, starts plugins and writes the log.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::net::Shutdown;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::guard;
use crate::message::{Answer, Message, Reply};
use crate::plugins::Plugins;
use crate::rules::{Caller, Decision, Level, State, Use, Wish, clean};
use crate::store::{KeyPlace, Store};
use crate::system::{now, peer};
use keyward_plugin::{Description, Value, Want, receive, send};

const MAX_CALLS: usize = 64;
const MAX_ROOT_CALLS: usize = 16;
const MAX_FILES: u64 = 4096;
/// A caller has to say what it wants in this time.
const FIRST_WORD: Duration = Duration::from_secs(10);
const PATIENCE: Duration = Duration::from_secs(5 * 60);
const TICK: Duration = Duration::from_secs(1);
const TICKS_PER_NOTE: u64 = 60;
/// Different refusals in one minute that the log names one by one.
const MAX_REFUSALS: usize = 100;
const LOG_TAIL: u64 = 64 * 1024;

#[derive(Clone)]
pub struct Setup {
    /// Sockets, data and plugins lie below this folder.
    pub folder: PathBuf,
    pub key: KeyPlace,
    /// The login that may use the keeper.
    pub login: u32,
    /// The user behind `sudo`. Only tests set something else than 0.
    pub admin: u32,
}

impl Setup {
    pub fn data(&self) -> PathBuf {
        self.folder.join("data")
    }

    pub fn store(&self) -> PathBuf {
        self.data().join("store")
    }

    pub fn sockets(&self) -> PathBuf {
        self.folder.join("run")
    }

    pub fn plugins(&self) -> Plugins {
        let key = self.key.0.parent().unwrap_or(&self.key.0).to_path_buf();
        Plugins {
            folder: self.folder.join("plugins"),
            closed: vec![self.data(), self.sockets(), key],
        }
    }
}

struct Log {
    file: File,
    refused: BTreeMap<String, u64>,
}

impl Log {
    fn write(&mut self, text: &str) -> io::Result<()> {
        let time = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(io::Error::other)?;
        writeln!(
            self.file,
            "{} {}",
            time.get(..19).unwrap_or(&time),
            clean(text)
        )
    }

    /// Refusals cost nothing to cause, so equal ones become one line per minute.
    fn refuse(&mut self, text: &str) {
        let text = clean(text);
        if self.refused.len() < MAX_REFUSALS || self.refused.contains_key(&text) {
            *self.refused.entry(text).or_default() += 1;
        } else {
            *self
                .refused
                .entry("many different things".into())
                .or_default() += 1;
        }
    }

    fn write_refused(&mut self) {
        for (text, count) in std::mem::take(&mut self.refused) {
            let _ = self.write(&format!("refused {count} x {text}"));
        }
    }
}

struct Running {
    secret: String,
    plugin: String,
    /// The program that asked. Closing it ends a question that still waits.
    client: Arc<UnixStream>,
    /// Closing this way ends the plugin.
    keeper: Arc<UnixStream>,
    process: u32,
}

struct Core {
    state: State,
    store: Store,
    log: Log,
    running: HashMap<u64, Running>,
    last_running: u64,
    /// How often a plugin was added, replaced or removed.
    reloads: u64,
    sockets: BTreeMap<PathBuf, Arc<UnixListener>>,
}

struct Service {
    setup: Setup,
    plugins: Plugins,
    descriptions: Mutex<BTreeMap<String, Description>>,
    core: Mutex<Core>,
    /// Wakes everybody who waits for the operator.
    answered: Condvar,
    calls: AtomicUsize,
}

/// Run until the system stops the program.
pub fn serve(setup: Setup) -> Result<(), String> {
    let text = |e: io::Error| e.to_string();
    // A crash must not write secrets to the disk.
    rustix::process::setrlimit(
        rustix::process::Resource::Core,
        rustix::process::Rlimit {
            current: Some(0),
            maximum: Some(0),
        },
    )
    .map_err(|e| e.to_string())?;
    // macOS gives a service 256 open files, and a flood of calls can need more.
    let files = rustix::process::getrlimit(rustix::process::Resource::Nofile);
    rustix::process::setrlimit(
        rustix::process::Resource::Nofile,
        rustix::process::Rlimit {
            current: Some(files.maximum.map_or(MAX_FILES, |most| most.min(MAX_FILES))),
            maximum: files.maximum,
        },
    )
    .map_err(|e| e.to_string())?;
    let folder = setup.sockets();
    for entry in fs::read_dir(&folder).map_err(text)?.flatten() {
        fs::remove_file(entry.path()).map_err(text)?;
    }
    let admin = listen(&folder.join("admin.sock"), 0o600).map_err(text)?;
    let login = listen(&folder.join("keyward.sock"), 0o666).map_err(text)?;
    let (store, state) = match Store::open(&setup.store(), &setup.key) {
        Ok(open) => open,
        // Stay up and tell everybody what is wrong. The files stay as they are.
        Err(problem) => return explain(&setup, &problem, &[&admin, &login]),
    };
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .mode(0o600)
        .open(setup.data().join("log"))
        .map_err(text)?;
    let plugins = setup.plugins();
    let service = Arc::new(Service {
        descriptions: Mutex::new(plugins.all()),
        plugins,
        core: Mutex::new(Core {
            state,
            store,
            log: Log {
                file,
                refused: BTreeMap::new(),
            },
            running: HashMap::new(),
            last_running: 0,
            reloads: 0,
            sockets: BTreeMap::new(),
        }),
        answered: Condvar::new(),
        calls: AtomicUsize::new(0),
        setup,
    });
    let key = &service.setup.key.0;
    for warning in [guard::open_to_others(key), guard::snapshots(key)]
        .iter()
        .flatten()
    {
        service.lock().log.write(warning).map_err(text)?;
    }
    service.sockets(&mut service.lock());
    let ticking = Arc::clone(&service);
    thread::spawn(move || ticking.tick());
    let operator = Arc::clone(&service);
    thread::spawn(move || operator.accept(&admin, Caller::Root, None));
    service.accept(&login, Caller::Login, None);
    Ok(())
}

fn listen(path: &Path, mode: u32) -> io::Result<UnixListener> {
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, Permissions::from_mode(mode))?;
    Ok(listener)
}

fn explain(setup: &Setup, problem: &str, listeners: &[&UnixListener]) -> Result<(), String> {
    eprintln!("{problem}");
    thread::scope(|scope| {
        for listener in listeners {
            scope.spawn(move || {
                for mut stream in listener.incoming().flatten() {
                    let known = peer(&stream).is_ok_and(|u| u == setup.login || u == setup.admin);
                    if known {
                        let _ = stream.set_write_timeout(Some(FIRST_WORD));
                        let _ = send(&mut stream, &Answer::Err(problem.into()));
                    }
                }
            });
        }
    });
    Ok(())
}

/// Counts one call for as long as it lives.
struct Place<'a>(&'a AtomicUsize);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Service {
    fn lock(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn describe(&self) -> BTreeMap<String, Description> {
        self.descriptions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn accept(
        self: &Arc<Self>,
        listener: &UnixListener,
        caller: Caller,
        pair: Option<&(String, String)>,
    ) {
        let own = AtomicUsize::new(0);
        // The operator has places of his own, so a flood from the login cannot lock him out.
        let (calls, most) = match caller {
            Caller::Root => (&own, MAX_ROOT_CALLS),
            Caller::Login => (&self.calls, MAX_CALLS),
        };
        thread::scope(|scope| {
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    // Out of descriptors, for example. Do not spin.
                    thread::sleep(TICK);
                    continue;
                };
                if pair.is_some_and(|pair| !self.lock().state.pairs().contains(pair)) {
                    break;
                }
                let user = match caller {
                    Caller::Root => self.setup.admin,
                    Caller::Login => self.setup.login,
                };
                if !peer(&stream).is_ok_and(|u| u == user || u == self.setup.admin) {
                    self.lock().log.refuse("a call from another user");
                    continue;
                }
                if calls.fetch_add(1, Ordering::SeqCst) >= most {
                    calls.fetch_sub(1, Ordering::SeqCst);
                    self.lock().log.refuse("too many calls at once");
                    continue;
                }
                scope.spawn(move || {
                    let _place = Place(calls);
                    match pair {
                        Some((plugin, secret)) => {
                            if let Err(text) = self.connect(secret, plugin, None, stream) {
                                self.lock().log.refuse(&text);
                            }
                        }
                        None => self.call(caller, stream),
                    }
                });
            }
        });
    }

    /// Keep one socket for every secret whose plugin wants that.
    fn sockets(self: &Arc<Self>, core: &mut Core) {
        let descriptions = self.describe();
        let wanted: BTreeMap<_, _> = core
            .state
            .pairs()
            .into_iter()
            .filter(|(plugin, _)| descriptions.get(plugin).is_some_and(|d| d.socket))
            .map(|pair| {
                (
                    self.setup
                        .sockets()
                        .join(format!("{}-{}.sock", pair.0, pair.1)),
                    pair,
                )
            })
            .collect();
        core.sockets.retain(|path, _| {
            let keep = wanted.contains_key(path);
            if !keep {
                // One last call wakes the listener, which then sees that its use case is gone.
                let _ = UnixStream::connect(path);
                let _ = fs::remove_file(path);
            }
            keep
        });
        for (path, pair) in wanted {
            if core.sockets.contains_key(&path) {
                continue;
            }
            match listen(&path, 0o666) {
                Ok(listener) => {
                    let listener = Arc::new(listener);
                    core.sockets.insert(path, Arc::clone(&listener));
                    let service = Arc::clone(self);
                    thread::spawn(move || service.accept(&listener, Caller::Login, Some(&pair)));
                }
                Err(e) => core.log.refuse(&format!("a socket for {}: {e}", pair.1)),
            }
        }
    }

    /// Change the state. It only counts when it is on the disk.
    fn change<T>(
        self: &Arc<Self>,
        core: &mut Core,
        action: impl FnOnce(&mut State) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut state = core.state.clone();
        let result = action(&mut state)?;
        core.store
            .save(&state)
            .map_err(|e| format!("Nothing was changed, because the keeper cannot store it: {e}"))?;
        core.state = state;
        Ok(result)
    }

    /// End what is over. Every call starts with this, so a late tick opens nothing.
    fn expire(self: &Arc<Self>, core: &mut Core) -> Result<(), String> {
        let now = now().map_err(|e| e.to_string())?;
        let ended = core.state.expire(&now);
        if ended.is_empty() {
            return Ok(());
        }
        for area in &ended {
            let _ = core.log.write(&format!("ended the time of area {area}"));
            Self::stop(core, |state, r| within(state, &r.secret, area));
        }
        self.sockets(core);
        self.answered.notify_all();
        core.store
            .save(&core.state)
            .map_err(|e| format!("The keeper cannot store that a time is over: {e}"))
    }

    /// End the plugins that still run and are over.
    fn stop(core: &mut Core, over: impl Fn(&State, &Running) -> bool) {
        for running in core.running.values() {
            if over(&core.state, running) {
                let _ = running.keeper.shutdown(Shutdown::Both);
                let _ = running.client.shutdown(Shutdown::Both);
                if let Some(process) = i32::try_from(running.process)
                    .ok()
                    .and_then(rustix::process::Pid::from_raw)
                {
                    let _ = rustix::process::kill_process(process, rustix::process::Signal::KILL);
                }
            }
        }
    }

    fn tick(self: &Arc<Self>) {
        let mut count = 0_u64;
        loop {
            thread::sleep(TICK);
            count += 1;
            let mut core = self.lock();
            let _ = self.expire(&mut core);
            if count.is_multiple_of(TICKS_PER_NOTE) {
                core.log.write_refused();
                if core.state.temporary() {
                    let _ = core.store.save(&core.state);
                }
            }
        }
    }

    fn call(self: &Arc<Self>, caller: Caller, mut stream: UnixStream) {
        let _ = stream.set_read_timeout(Some(FIRST_WORD));
        let _ = stream.set_write_timeout(Some(FIRST_WORD));
        let Ok(message) = receive::<Message>(&mut stream) else {
            self.lock().log.refuse("a call that nobody understands");
            return;
        };
        if let Message::Open {
            name,
            plugin,
            token,
        } = message
        {
            // The caller hears a refusal here. After an OK the connection belongs to the plugin.
            // A plugin with a socket of its own does not look at the token.
            let other = self.describe().get(&plugin).is_none_or(|d| d.socket);
            let answer = if other {
                Err("This plugin does not work with open.".into())
            } else {
                let mut core = self.lock();
                self.expire(&mut core)
                    .and_then(|()| core.state.uses(&name, &plugin))
                    .map(|_| Reply::default())
            };
            let ready = send(&mut stream, &answer).is_ok() && answer.is_ok();
            let _ = stream.set_read_timeout(None);
            let _ = stream.set_write_timeout(None);
            let result = if ready {
                self.connect(&name, &plugin, Some(token), stream)
            } else {
                answer.map(drop)
            };
            if let Err(text) = result {
                self.lock().log.refuse(&text);
            }
            return;
        }
        let answer = self.answer(caller, message, &stream);
        if let Err(text) = &answer {
            self.lock().log.refuse(text);
        }
        let _ = send(&mut stream, &answer);
    }

    fn answer(self: &Arc<Self>, caller: Caller, message: Message, stream: &UnixStream) -> Answer {
        use Message as M;
        let for_operator = !matches!(
            message,
            M::Add { .. }
                | M::Allow { .. }
                | M::Ask { .. }
                | M::End { .. }
                | M::Status
                | M::Review { .. }
                | M::Log
                | M::Programs
                | M::Version
                | M::Run { .. }
        );
        if for_operator && caller != Caller::Root {
            return Err("Only the operator can do this, with sudo.".into());
        }
        let mut core = self.lock();
        self.expire(&mut core)?;
        let now = now().map_err(|e| e.to_string())?;
        let who = if caller == Caller::Root {
            "sudo"
        } else {
            "login"
        };
        let mut lines = Vec::new();
        let done = match message {
            M::Status => {
                lines = core.state.status(&now);
                return Ok(Reply {
                    lines,
                    ..Reply::default()
                });
            }
            M::Log => {
                core.log.write_refused();
                lines = tail(&mut core.log.file).map_err(|e| e.to_string())?;
                return Ok(Reply {
                    lines,
                    ..Reply::default()
                });
            }
            M::Version => {
                lines.push(env!("CARGO_PKG_VERSION").into());
                return Ok(Reply {
                    lines,
                    ..Reply::default()
                });
            }
            M::Reload { name } => {
                drop(core);
                let found = self.plugins.all();
                lines.extend(found.keys().cloned());
                *self
                    .descriptions
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = found;
                // Only now, so that whatever started with an old description ends too.
                let mut core = self.lock();
                core.reloads += 1;
                Self::stop(&mut core, |_, r| r.plugin == name);
                self.sockets(&mut core);
                return Ok(Reply {
                    lines,
                    ..Reply::default()
                });
            }
            M::Programs => {
                let programs = self
                    .describe()
                    .into_values()
                    .flat_map(|d| d.programs)
                    .collect();
                return Ok(Reply {
                    programs,
                    ..Reply::default()
                });
            }
            M::Review { area } => {
                let plugins = self
                    .describe()
                    .into_iter()
                    .flat_map(|(plugin, d)| {
                        d.programs.into_keys().map(move |p| (p, plugin.clone()))
                    })
                    .collect();
                lines = core.state.review(&area, &plugins)?;
                return Ok(Reply {
                    lines,
                    ..Reply::default()
                });
            }
            M::Run {
                names,
                program,
                subcommand,
            } => {
                drop(core);
                return self.run(&names, &program, subcommand.as_deref(), stream);
            }
            M::Allow {
                name,
                plugin,
                change,
                settings,
            } => {
                let secret = core.state.may_allow(caller, &name, &plugin)?;
                drop(core);
                let settings = self.plugins.check(&plugin, settings, secret.clone())?;
                let used = Use {
                    plugin,
                    settings,
                    change,
                };
                core = self.lock();
                self.expire(&mut core)?;
                if core.state.value(&name)?.bytes() != secret.bytes() {
                    return Err("The value changed during the check. Try again.".into());
                }
                self.change(&mut core, |s| s.allow(caller, &name, used))?;
                format!("allowed a use case for {name}")
            }
            M::Add { name, area, value } => {
                self.change(&mut core, |s| s.add(caller, &name, area.as_deref(), value))?;
                format!("stored a value for {name}")
            }
            M::Remove { name } => {
                self.change(&mut core, |s| s.remove(&name))?;
                Self::stop(&mut core, |_, r| r.secret == name);
                format!("removed {name}")
            }
            M::Restore { name } => {
                self.change(&mut core, |s| s.restore(&name))?;
                format!("went back to the previous value of {name}")
            }
            M::HandOut { name } => {
                self.change(&mut core, |s| s.hand_out(&name))?;
                format!("allowed to hand out the value of {name}")
            }
            M::Deny { name } => {
                self.change(&mut core, |s| s.deny(&name))?;
                Self::stop(&mut core, |_, r| r.secret == name);
                format!("removed all use cases of {name}")
            }
            M::Level { area, level } => {
                self.change(&mut core, |s| s.set_level(&area, level))?;
                if core.state.level(&area) == Level::Ask {
                    Self::stop(&mut core, |state, r| within(state, &r.secret, &area));
                }
                format!("set {area} to {}", level.name())
            }
            M::Grant {
                areas,
                level,
                seconds,
            } => {
                self.change(&mut core, |s| s.grant(&areas, level, seconds, &now))?;
                format!(
                    "gave {} for {} during {seconds} s",
                    level.name(),
                    areas.join(",")
                )
            }
            M::Learn { area, seconds } => {
                self.change(&mut core, |s| s.learn(&area, seconds, &now))?;
                format!("learning in {area} during {seconds} s")
            }
            M::Keep { name } => {
                self.change(&mut core, |s| s.keep(&name))?;
                format!("kept the use cases of {name}")
            }
            M::Answer { number, yes } => {
                lines = self.change(&mut core, |s| s.answer(number, yes, &now))?;
                format!(
                    "answered question {number} with {}",
                    if yes { "yes" } else { "no" }
                )
            }
            M::Ask {
                areas,
                level,
                seconds,
                reason,
            } => {
                let wish = Wish::Access {
                    areas,
                    level,
                    seconds,
                    reason,
                };
                let number = self.change(&mut core, |s| s.ask(wish))?;
                lines = vec![format!(
                    "The operator can answer with: sudo keyward yes {number}"
                )];
                format!("asked question {number}")
            }
            M::End { area } => {
                self.change(&mut core, |s| s.end(&area))?;
                Self::stop(&mut core, |state, r| within(state, &r.secret, &area));
                format!("ended the time of area {area}")
            }
            M::Open { .. } => return Err("This call has its own way.".into()),
        };
        self.sockets(&mut core);
        self.answered.notify_all();
        core.log
            .write(&format!("{who} {done}"))
            .map_err(|e| format!("It is done, but the log cannot be written: {e}"))?;
        lines.push(format!("OK, {done}."));
        Ok(Reply {
            lines,
            ..Reply::default()
        })
    }

    /// Hand out values, while learning or when the operator marked them for it.
    fn run(
        self: &Arc<Self>,
        names: &[String],
        program: &str,
        subcommand: Option<&str>,
        stream: &UnixStream,
    ) -> Answer {
        let good = |c: char| c.is_ascii_alphanumeric() || "._+-".contains(c);
        if program.is_empty() || program.len() > 40 || !program.chars().all(good) {
            return Err("The program has an unusual name.".into());
        }
        // Only a known word goes into the record. Everything else could be a secret.
        let known = self.describe().into_values().any(|d| {
            let words = d.programs.get(program);
            words.is_some_and(|w| w.iter().any(|w| Some(w.as_str()) == subcommand))
        });
        let program = match subcommand {
            Some(word) if known => format!("{program} {word}"),
            _ => program.to_string(),
        };
        let mut values = BTreeMap::new();
        for name in names {
            let text = format!("hand out the value of {name} to {program}");
            let value = self.permit(name, None, false, &text, stream)?;
            let mut core = self.lock();
            self.change(&mut core, |s| s.record(name, &program))?;
            values.insert(name.clone(), value);
        }
        Ok(Reply {
            values,
            ..Reply::default()
        })
    }

    /// The one place that lets a secret out: rule, question to the operator, log, value.
    fn permit(
        self: &Arc<Self>,
        secret: &str,
        used: Option<&Use>,
        change: bool,
        text: &str,
        caller: &UnixStream,
    ) -> Result<Value, String> {
        let decide = |core: &Core| match used {
            Some(used) => core.state.decide(secret, used, change),
            None => core.state.decide_value(secret),
        };
        let mut core = self.lock();
        self.expire(&mut core)?;
        if decide(&core)? == Decision::Ask {
            let wish = Wish::Use {
                secret: secret.into(),
                used: used.cloned(),
                change,
                text: text.into(),
            };
            let number = self.change(&mut core, |s| s.ask(wish))?;
            let start = Instant::now();
            let answer = loop {
                if let Some(answer) = core.state.answered(number) {
                    break answer;
                }
                if start.elapsed() > PATIENCE || gone(caller) || decide(&core).is_err() {
                    break false;
                }
                core = self
                    .answered
                    .wait_timeout(core, TICK)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            };
            core.state.forget(number);
            self.expire(&mut core)?;
            // The rule can have changed during the wait. The yes counts for this one use only.
            decide(&core)?;
            if !answer {
                return Err(format!("The operator did not allow question {number}."));
            }
        }
        let value = core.state.value(secret)?;
        let may = if change { "change" } else { "read" };
        let plugin = used.map_or("value", |u| u.plugin.as_str());
        core.log
            .write(&format!("used {secret} {plugin} {may} {text}"))
            .map_err(|e| format!("The log cannot be written, so nothing leaves the keeper: {e}"))?;
        Ok(value)
    }

    /// Give a connection to a plugin and answer it until one side is done.
    fn connect(
        self: &Arc<Self>,
        secret: &str,
        plugin: &str,
        token: Option<String>,
        client: UnixStream,
    ) -> Result<(), String> {
        let (uses, reloads) = {
            let mut core = self.lock();
            self.expire(&mut core)?;
            (core.state.uses(secret, plugin)?, core.reloads)
        };
        let failed = |e: io::Error| e.to_string();
        let network = self.describe().get(plugin).is_some_and(|d| d.network);
        let watched = Arc::new(client.try_clone().map_err(failed)?);
        let (mut child, keeper) = self
            .plugins
            .connect(plugin, network, &uses, token, client)?;
        let keeper = Arc::new(keeper);
        let number = {
            let mut core = self.lock();
            // It can have started just before `Reload` and would come into the list just after it.
            if core.reloads != reloads {
                drop(core);
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "The plugins changed while {plugin} started. Try again."
                ));
            }
            core.last_running += 1;
            let number = core.last_running;
            let running = Running {
                secret: secret.into(),
                plugin: plugin.into(),
                client: Arc::clone(&watched),
                keeper: Arc::clone(&keeper),
                process: child.id(),
            };
            core.running.insert(number, running);
            number
        };
        while let Ok(want) = receive::<Want>(&mut &*keeper) {
            let answer = match want.number.map(|number| uses.get(number)) {
                Some(Some(used)) => {
                    self.permit(secret, Some(used), want.change, &want.text, &watched)
                }
                Some(None) => Err("The plugin named a use case that does not exist.".into()),
                None => Err(want.text),
            };
            if let Err(text) = &answer {
                self.lock()
                    .log
                    .refuse(&format!("{plugin} for {secret}: {text}"));
            }
            if send(&mut &*keeper, &answer).is_err() {
                break;
            }
        }
        // Forget the process before its number is free for another one.
        self.lock().running.remove(&number);
        let _ = child.kill();
        let _ = child.wait();
        Ok(())
    }
}

/// True for a secret of this area and for one that is gone.
fn within(state: &State, secret: &str, area: &str) -> bool {
    state.area_of(secret).is_none_or(|home| home == area)
}

/// True when the other side closed the connection or will say no more. It takes nothing out of it.
fn gone(stream: &UnixStream) -> bool {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    // macOS tells of a closed connection only when somebody asks for input too.
    let mut waiting = [PollFd::new(stream, PollFlags::IN)];
    poll(&mut waiting, Some(&Timespec::default())).is_ok_and(|n| n > 0)
        && waiting[0]
            .revents()
            .intersects(PollFlags::HUP | PollFlags::ERR)
}

fn tail(file: &mut File) -> io::Result<Vec<String>> {
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(LOG_TAIL)))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let skip = usize::from(length > LOG_TAIL);
    Ok(text.lines().skip(skip).map(Into::into).collect())
}
