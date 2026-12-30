//! The command. It holds nothing and only talks to the service.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, IsTerminal, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{self, ExitCode};
use std::{env, thread};

use clap::builder::PossibleValuesParser;
use clap::{Arg, ArgAction, ArgMatches, Command, value_parser};
use zeroize::{Zeroize, Zeroizing};

use crate::guard;
use crate::install;
use crate::message::{Answer, Message, Reply};
use crate::rules::Level;
use crate::service::{Setup, serve};
use crate::setup;
use crate::store::{KeyPlace, Store};
use keyward_plugin::{Settings, Value, receive, send};

pub const FOLDER: &str = "/Library/Keyward";
pub const KEY: &str = "/System/Volumes/Preboot/Keyward/key";
const MAX_INPUT: u64 = 64 * 1024;

type Result<T = ()> = std::result::Result<T, String>;

fn cli() -> Command {
    let name = || Arg::new("name").required(true).help("The password");
    let area = || Arg::new("area").required(true);
    let areas = || {
        Arg::new("areas")
            .required(true)
            .value_delimiter(',')
            .help("One area, several with commas, or all")
    };
    let level = |levels: &'static [&'static str]| {
        Arg::new("level")
            .required(true)
            .value_parser(PossibleValuesParser::new(levels))
    };
    let time = || {
        Arg::new("time")
            .required(true)
            .value_parser(seconds)
            .help("Such as 30m or 2h, for learning also 7d")
    };
    let number = || {
        Arg::new("number")
            .required(true)
            .value_parser(value_parser!(u64))
    };
    let env = |help: &'static str| {
        Arg::new("env")
            .long("env")
            .value_name("VARIABLE=TEXT")
            .value_parser(pair)
            .action(ArgAction::Append)
            .required(true)
            .help(help)
    };
    let program = || {
        Arg::new("program")
            .last(true)
            .required(true)
            .num_args(1..)
            .value_parser(value_parser!(OsString))
    };
    let path = |name: &'static str, default: &'static str| {
        Arg::new(name)
            .long(name)
            .hide(true)
            .default_value(default)
            .value_parser(value_parser!(PathBuf))
    };
    let file = |name: &'static str| Arg::new(name).value_parser(value_parser!(PathBuf));
    let user = |name: &'static str| Arg::new(name).long(name).value_parser(value_parser!(u32));
    let command = |name: &'static str, about: &'static str| Command::new(name).about(about);
    Command::new("keyward")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Uses passwords for programs without showing them")
        .subcommand_required(true)
        .arg(path("folder", FOLDER).global(true))
        .arg(path("key", KEY).global(true))
        .arg(
            Arg::new("login")
                .long("login")
                .hide(true)
                .global(true)
                .action(ArgAction::SetTrue)
                .help("Speak as the normal login, also when this user could be the operator"),
        )
        .subcommands([
            command(
                "add",
                "Store a password or replace its value (sudo, or Admin for the area)",
            )
            .arg(name())
            .arg(
                Arg::new("area")
                    .long("area")
                    .help("The area of a new password, else main"),
            ),
            command("remove", "Delete a password (sudo)").arg(name()),
            command("restore", "Go back to the value before the last add (sudo)").arg(name()),
            command(
                "allow",
                "Say what a password is for (sudo, or Admin for the area)",
            )
            .arg(name())
            .arg(Arg::new("plugin").required(true).help(
                "A plugin such as ssh or web, or \"value\" to hand out the value itself (sudo)",
            ))
            .arg(
                Arg::new("change")
                    .long("change")
                    .action(ArgAction::SetTrue)
                    .help("Allow changes too, not only reading"),
            )
            .arg(
                Arg::new("settings")
                    .value_name("NAME=VALUE")
                    .num_args(0..)
                    .value_parser(pair)
                    .help("Where to, for example host=git.example.org"),
            ),
            command("deny", "Remove all use cases of a password (sudo)").arg(name()),
            command("level", "Set how often the operator is asked (sudo)")
                .arg(area())
                .arg(level(&["ask", "free"])),
            command("grant", "Give more access for a while, at most 24h (sudo)")
                .arg(areas())
                .arg(level(&["free", "admin"]))
                .arg(time()),
            command(
                "learn",
                "Hand out values for a while and note who uses them, at most 14d (sudo)",
            )
            .arg(area())
            .arg(time()),
            command(
                "keep",
                "Keep the use cases that a password got during Admin (sudo)",
            )
            .arg(name()),
            command("yes", "Allow what a question asks for (sudo)").arg(number()),
            command("no", "Refuse what a question asks for (sudo)").arg(number()),
            command("ask", "Ask the operator for more access")
                .arg(areas())
                .arg(level(&["free", "admin"]))
                .arg(time())
                .arg(Arg::new("reason").required(true)),
            command("end", "End more access or learning early").arg(area()),
            command(
                "status",
                "Show areas, passwords without values, use cases and open questions",
            ),
            command(
                "review",
                "Show which programs used which password while learning",
            )
            .arg(area()),
            command("log", "Show the last lines of the log"),
            command(
                "run",
                "Start a program with values, while learning or for a password marked for it",
            )
            .arg(env("The variable and the name of the password"))
            .arg(program()),
            command(
                "open",
                "Start a program that reaches a web service through the keeper",
            )
            .arg(name())
            .arg(Arg::new("plugin").long("plugin").default_value("web"))
            .arg(env(
                "{url} is the local address, {token} a password for it that only this start knows",
            ))
            .arg(program()),
            command("install", "Put the keeper on this Mac (sudo)").arg(
                Arg::new("release-key")
                    .long("release-key")
                    .help("The public key for updates. Without it the keeper accepts none"),
            ),
            command(
                "uninstall",
                "Delete the keeper and all its passwords (sudo)",
            ),
            command("update", "Install a newer signed version (sudo)")
                .arg(file("file").required_unless_present("back"))
                .arg(
                    Arg::new("back")
                        .long("back")
                        .action(ArgAction::SetTrue)
                        .conflicts_with("file")
                        .help("Return to the version before the last update"),
                ),
            command("plugin", "Add or remove a plugin (sudo)")
                .subcommand_required(true)
                .subcommands([
                    command("add", "Add a plugin or replace it")
                        .arg(file("file").required(true))
                        .arg(Arg::new("sha256").long("sha256").help(
                            "The checksum it must have. Without it the command shows it and asks",
                        )),
                    command("remove", "Remove a plugin").arg(name()),
                ]),
            Command::new("prepare").hide(true),
            Command::new("serve")
                .hide(true)
                .arg(user("user").required(true))
                .arg(user("admin").default_value("0")),
        ])
}

fn pair(text: &str) -> Result<(String, String)> {
    let (name, value) = text.split_once('=').ok_or("write it as name=value")?;
    if name.is_empty() {
        return Err("the name in front of = is missing".into());
    }
    Ok((name.into(), value.into()))
}

fn seconds(text: &str) -> Result<u64> {
    let unit = match text.chars().last() {
        Some('s') => 1,
        Some('m') => 60,
        Some('h') => 60 * 60,
        Some('d') => 24 * 60 * 60,
        _ => return Err("write a time such as 30m, 2h or 7d".into()),
    };
    text[..text.len() - 1]
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(unit))
        .filter(|n| *n > 0)
        .ok_or_else(|| "write a time such as 30m, 2h or 7d".into())
}

pub fn main() -> ExitCode {
    // First of all, so that a typing mistake also ends the memory of sudo.
    let start = forget_sudo();
    let result = match cli().try_get_matches() {
        Ok(matches) => start.and_then(|()| act(&matches)),
        Err(e) => {
            let _ = e.print();
            Ok(ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(2)))
        }
    };
    let result = result.and_then(|code| forget_sudo().map(|()| code));
    result.unwrap_or_else(|text| {
        eprintln!("keyward: {text}");
        ExitCode::FAILURE
    })
}

fn sudo_number(name: &str) -> Option<u32> {
    env::var(name).ok()?.parse().ok()
}

/// sudo accepts further commands without a password for some minutes. End that for the user who called.
fn forget_sudo() -> Result {
    let (true, Some(user), Some(group)) = (
        rustix::process::geteuid().is_root(),
        sudo_number("SUDO_UID").filter(|user| *user != 0),
        sudo_number("SUDO_GID"),
    ) else {
        return Ok(());
    };
    let status = process::Command::new("/usr/bin/sudo")
        .arg("-K")
        .env_clear()
        .current_dir("/")
        .uid(user)
        .gid(group)
        .status();
    if status.is_ok_and(|s| s.success()) {
        return Ok(());
    }
    Err("sudo still remembers the password, because sudo -K failed. Run it yourself.".into())
}

/// The arguments of one command. clap has checked that the required ones are there.
struct Given<'a>(&'a ArgMatches);

impl Given<'_> {
    fn text(&self, name: &str) -> String {
        self.0.get_one::<String>(name).cloned().unwrap_or_default()
    }

    fn all<T: Clone + Send + Sync + 'static>(&self, name: &str) -> Vec<T> {
        self.0
            .get_many(name)
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.get_one(name).cloned().unwrap_or_default()
    }

    fn number(&self, name: &str) -> u64 {
        self.0.get_one(name).copied().unwrap_or_default()
    }

    fn level(&self) -> Level {
        match self.text("level").as_str() {
            "free" => Level::Free,
            "admin" => Level::Admin,
            _ => Level::Ask,
        }
    }
}

fn act(matches: &ArgMatches) -> Result<ExitCode> {
    let (action, given) = matches.subcommand().ok_or("a command is missing")?;
    let folder = Given(matches).path("folder");
    let key = Given(matches).path("key");
    let service = Address {
        folder: folder.join("run"),
        login: matches.get_flag("login"),
    };
    let flag = |name| given.get_flag(name);
    let user = |name| {
        given
            .get_one::<u32>(name)
            .copied()
            .ok_or("a user is missing")
    };
    let given = Given(given);
    let name = || given.text("name");
    let area = || given.text("area");
    let message = match action {
        "prepare" => {
            let setup = Setup {
                folder,
                key: KeyPlace(key),
                login: 0,
                admin: 0,
            };
            let failed = |e: io::Error| e.to_string();
            setup.key.create().map_err(failed)?;
            Store::create(&setup.store(), &setup.key).map_err(failed)?;
            return Ok(ExitCode::SUCCESS);
        }
        "serve" => {
            let key = KeyPlace(key);
            let setup = Setup {
                folder,
                key,
                login: user("user")?,
                admin: user("admin")?,
            };
            return serve(setup).map(|()| ExitCode::SUCCESS);
        }
        "install" => {
            let key = given.0.get_one::<String>("release-key").map(String::as_str);
            return install::install(&service, key).map(|()| ExitCode::SUCCESS);
        }
        "uninstall" => return install::uninstall(&service).map(|()| ExitCode::SUCCESS),
        "update" => {
            let done = if flag("back") {
                setup::back(&folder, &service)?
            } else {
                setup::update(&folder, &service, &given.path("file"))?
            };
            println!("OK, version {done} runs.");
            return Ok(ExitCode::SUCCESS);
        }
        "plugin" => {
            let (action, given) = given.0.subcommand().ok_or("a command is missing")?;
            let given = Given(given);
            if action == "remove" {
                setup::remove_plugin(&folder, &service, &given.text("name"))?;
            } else {
                let sum = given.0.get_one::<String>("sha256").map(String::as_str);
                setup::add_plugin(&folder, &service, &given.path("file"), sum)?;
            }
            return Ok(ExitCode::SUCCESS);
        }
        "run" => return run(&service, &given.all("env"), &given.all("program")),
        "open" => {
            let (env, program) = (given.all("env"), given.all("program"));
            return open(&service, &name(), &given.text("plugin"), &env, &program);
        }
        "add" => Message::Add {
            name: name(),
            area: given.0.get_one::<String>("area").cloned(),
            value: read_value()?,
        },
        "remove" => Message::Remove { name: name() },
        "restore" => Message::Restore { name: name() },
        "allow" => {
            let (plugin, change) = (given.text("plugin"), flag("change"));
            let pairs: Vec<(String, String)> = given.all("settings");
            let count = pairs.len();
            let settings: Settings = pairs.into_iter().collect();
            if settings.len() != count {
                return Err("One of the settings is there twice.".into());
            }
            if plugin != "value" {
                Message::Allow {
                    name: name(),
                    plugin,
                    change,
                    settings,
                }
            } else if change || count > 0 {
                return Err("Handing out a value has no further settings.".into());
            } else {
                Message::HandOut { name: name() }
            }
        }
        "deny" => Message::Deny { name: name() },
        "level" => Message::Level {
            area: area(),
            level: given.level(),
        },
        "grant" => Message::Grant {
            areas: given.all("areas"),
            level: given.level(),
            seconds: given.number("time"),
        },
        "learn" => Message::Learn {
            area: area(),
            seconds: given.number("time"),
        },
        "keep" => Message::Keep { name: name() },
        "yes" | "no" => Message::Answer {
            number: given.number("number"),
            yes: action == "yes",
        },
        "ask" => Message::Ask {
            areas: given.all("areas"),
            level: given.level(),
            seconds: given.number("time"),
            reason: given.text("reason"),
        },
        "end" => Message::End { area: area() },
        "status" => {
            // Root can read everything, so it looks through the eyes of the login that called sudo.
            let user = sudo_number("SUDO_UID").filter(|_| rustix::process::geteuid().is_root());
            let found = [guard::readable(&key, user), guard::snapshots(&key)];
            found.iter().flatten().for_each(|line| println!("{line}"));
            Message::Status
        }
        "review" => Message::Review { area: area() },
        "log" => Message::Log,
        _ => return Err("There is no such command.".into()),
    };
    let mut output = io::stdout().lock();
    for line in service.call(&message)?.lines {
        writeln!(output, "{line}").map_err(|e| e.to_string())?;
    }
    Ok(ExitCode::SUCCESS)
}

#[derive(Clone)]
pub struct Address {
    folder: PathBuf,
    login: bool,
}

impl Address {
    /// The operator's socket opens only for root. Everybody else gets the normal one.
    fn connect(&self) -> Result<UnixStream> {
        if !self.login
            && let Ok(stream) = UnixStream::connect(self.folder.join("admin.sock"))
        {
            return Ok(stream);
        }
        UnixStream::connect(self.folder.join("keyward.sock"))
            .map_err(|e| format!("The keeper does not answer ({e}). Is it installed?"))
    }

    pub fn call(&self, message: &Message) -> Result<Reply> {
        let mut stream = self.connect()?;
        // A refused caller gets its answer before the service read everything.
        let sent = send(&mut stream, message);
        receive::<Answer>(&mut stream).map_err(|e| {
            let e = sent.err().unwrap_or(e);
            format!("The keeper closed the connection ({e}). It may not know this user, or too many calls are open.")
        })?
    }
}

/// Read a value from a file, a pipe or the keyboard. Typing stays invisible.
fn read_value() -> Result<Value> {
    use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};
    let failed = |e: io::Error| format!("The value cannot be read: {e}");
    let mut input = io::stdin().lock();
    let mut bytes = Zeroizing::new(Vec::with_capacity(
        usize::try_from(MAX_INPUT).unwrap_or(0) + 1,
    ));
    if input.is_terminal() {
        let before = tcgetattr(&input).map_err(|e| failed(e.into()))?;
        let mut silent = before.clone();
        silent.local_modes.remove(LocalModes::ECHO);
        eprint!("Value (you will not see it): ");
        tcsetattr(&input, OptionalActions::Flush, &silent).map_err(|e| failed(e.into()))?;
        let mut byte = [0];
        let result = loop {
            match input.read(&mut byte) {
                Ok(1) if byte[0] != b'\n' && (bytes.len() as u64) < MAX_INPUT => {
                    bytes.push(byte[0])
                }
                Ok(_) => break Ok(()),
                Err(e) => break Err(e),
            }
        };
        byte.zeroize();
        tcsetattr(&input, OptionalActions::Flush, &before).map_err(|e| failed(e.into()))?;
        eprintln!();
        result.map_err(failed)?;
    } else {
        input
            .take(MAX_INPUT + 1)
            .read_to_end(&mut bytes)
            .map_err(failed)?;
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
        }
    }
    Ok(Value::new(std::mem::take(&mut *bytes)))
}

fn run(service: &Address, env: &[(String, String)], program: &[OsString]) -> Result<ExitCode> {
    let name = Path::new(&program[0])
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Compare here, so that no other argument leaves this process.
    let programs = service.call(&Message::Programs)?.programs;
    let subcommand = programs
        .get(&name)
        .and_then(|words| {
            program[1..]
                .iter()
                .find_map(|arg| words.iter().find(|w| arg == w.as_str()))
        })
        .cloned();
    let names = env.iter().map(|(_, secret)| secret.clone()).collect();
    let values = service
        .call(&Message::Run {
            names,
            program: name,
            subcommand,
        })?
        .values;
    let mut command = process::Command::new(&program[0]);
    command.args(&program[1..]);
    for (variable, secret) in env {
        let value = values
            .get(secret)
            .ok_or("The keeper did not send all values.")?;
        let text = std::str::from_utf8(value.bytes())
            .ok()
            .filter(|text| !text.contains('\0'))
            .ok_or("The value is no text, so it cannot be a variable.")?;
        command.env(variable, text);
    }
    Err(format!("The program does not start: {}", command.exec()))
}

/// Listen on a local port for one program. The service itself never listens there, because a port
/// does not say who calls. The one-time password does, and only the started program gets it.
fn open(
    service: &Address,
    name: &str,
    plugin: &str,
    env: &[(String, String)],
    program: &[OsString],
) -> Result<ExitCode> {
    let failed = |e: io::Error| e.to_string();
    let mut random = [0_u8; 24];
    aws_lc_rs::rand::fill(&mut random).map_err(|_| "no random numbers")?;
    let token: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    // Hear a refusal now and not only at the first request.
    enter(service, name, plugin, &token)?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(failed)?;
    let url = format!("http://{}", listener.local_addr().map_err(failed)?);
    let env: BTreeMap<_, _> = env
        .iter()
        .map(|(name, text)| (name, text.replace("{url}", &url).replace("{token}", &token)))
        .collect();
    let mut child = process::Command::new(&program[0])
        .args(&program[1..])
        .envs(env)
        .spawn()
        .map_err(|e| format!("The program does not start: {e}"))?;
    let (service, name, plugin) = (service.clone(), name.to_string(), plugin.to_string());
    thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let (service, name, plugin, token) =
                (service.clone(), name.clone(), plugin.clone(), token.clone());
            thread::spawn(move || match enter(&service, &name, &plugin, &token) {
                Ok(keeper) => join(client, keeper),
                Err(text) => eprintln!("keyward: {text}"),
            });
        }
    });
    let status = child.wait().map_err(failed)?;
    let code = status
        .code()
        .or(status.signal().map(|s| 128 + s))
        .unwrap_or(1);
    Ok(ExitCode::from(u8::try_from(code).unwrap_or(1)))
}

fn enter(service: &Address, name: &str, plugin: &str, token: &str) -> Result<UnixStream> {
    let mut stream = service.connect()?;
    let message = Message::Open {
        name: name.into(),
        plugin: plugin.into(),
        token: token.into(),
    };
    send(&mut stream, &message).map_err(|e| e.to_string())?;
    receive::<Answer>(&mut stream).map_err(|_| "The keeper closed the connection.")??;
    Ok(stream)
}

/// Pass bytes in both directions until both sides are done.
fn join(client: TcpStream, keeper: UnixStream) {
    let (Ok(mut from_client), Ok(mut to_keeper)) = (client.try_clone(), keeper.try_clone()) else {
        return;
    };
    thread::spawn(move || {
        let _ = io::copy(&mut from_client, &mut to_keeper);
        let _ = to_keeper.shutdown(Shutdown::Write);
    });
    let (mut from_keeper, mut to_client) = (keeper, client);
    let _ = io::copy(&mut from_keeper, &mut to_client);
    let _ = to_client.shutdown(Shutdown::Both);
}
