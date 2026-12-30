//! Puts the keeper on this Mac and takes it away again.

use std::fs::{self, DirBuilder, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, chown, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::command::{Address, FOLDER, KEY};
use crate::guard;
use crate::message::Message;
use crate::setup::{SERVICE, confirm, need_root, system, version};
use crate::update::{PROGRAM, PUBLIC_KEY, check_place, checksum, load, place_program};

type Result<T = ()> = std::result::Result<T, String>;

const ACCOUNT: &str = "_keyward";
const START_FILE: &str = "/Library/LaunchDaemons/keyward.plist";
const LINK: &str = "/usr/local/bin/keyward";
const PUBLIC_KEY_LENGTH: usize = 32;

fn text(e: io::Error) -> String {
    e.to_string()
}

fn there(path: &str) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn key_folder() -> &'static Path {
    Path::new(KEY).parent().unwrap_or(Path::new(KEY))
}

fn account(kind: &str) -> bool {
    system(
        "/usr/bin/dscl",
        &[".", "-read", &format!("/{kind}/{ACCOUNT}")],
    )
    .is_ok()
}

/// What an installation left behind, as far as somebody can see it.
fn leftovers() -> Vec<String> {
    let mut found: Vec<String> = [FOLDER, START_FILE, &key_folder().to_string_lossy()]
        .into_iter()
        .filter(|path| there(path))
        .map(Into::into)
        .collect();
    if account("Users") || account("Groups") {
        found.push(format!("the account {ACCOUNT}"));
    }
    found
}

pub fn install(service: &Address, release_key: Option<&str>) -> Result {
    if cfg!(not(target_os = "macos")) {
        return Err("The keeper only runs on macOS.".into());
    }
    need_root()?;
    let login = std::env::var("SUDO_UID")
        .ok()
        .and_then(|user| user.parse::<u32>().ok())
        .filter(|user| *user != 0)
        .ok_or("Start this with sudo from the login that will use the keeper.")?;
    if let Some(key) = release_key {
        let good = STANDARD
            .decode(key)
            .is_ok_and(|key| key.len() == PUBLIC_KEY_LENGTH);
        if !good {
            return Err("The public key for updates has a wrong form.".into());
        }
    }
    let found = leftovers();
    if !found.is_empty() {
        return Err(format!(
            "A keeper is already here ({}). Use update, or remove it with uninstall. Nothing was changed.",
            found.join(", ")
        ));
    }
    for place in ["/Library/LaunchDaemons", "/System/Volumes/Preboot"] {
        check_place(Path::new(place), 0)?;
        closed_list(place)?;
    }
    closed_list("/Library")?;
    let own = std::env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(text)?;
    // Another program could stand here since sudo started this one.
    check_place(&own, 0).map_err(|e| {
        format!(
            "Copy the program into a folder of root and start it there. {e} Nothing was changed."
        )
    })?;
    let program = load(&own)?;
    let done = put(&program, login, release_key).and_then(|()| {
        system("/bin/launchctl", &["bootstrap", "system", START_FILE])?;
        prove(service, login)
    });
    if let Err(problem) = done {
        // Everything here is from this run, because nothing was there before.
        return Err(match remove() {
            Ok(()) => format!("{problem} The installation was taken back."),
            Err(e) => format!("{problem} It could not be taken back completely: {e}"),
        });
    }
    println!(
        "OK, the keeper {} runs. Its checksum is {}.",
        env!("CARGO_PKG_VERSION"),
        checksum(&program)
    );
    match link() {
        Ok(()) => println!("The command is {LINK}."),
        Err(e) => println!("The command is {FOLDER}/{PROGRAM}, because {LINK} was not made: {e}"),
    }
    Ok(())
}

/// macOS can give rights by lists that the usual mode does not show.
fn closed_list(path: &str) -> Result {
    if system("/bin/ls", &["-lde", path])?.contains(" allow ") {
        return Err(format!("An access list gives others rights to {path}."));
    }
    Ok(())
}

fn put(program: &[u8], login: u32, release_key: Option<&str>) -> Result {
    let user = add_account()?;
    let folder = Path::new(FOLDER);
    let make = |path: &Path, mode: u32, owner: u32| -> Result {
        let failed = |e: io::Error| format!("{} cannot be made: {e}", path.display());
        DirBuilder::new().mode(0o700).create(path).map_err(failed)?;
        chown(path, Some(owner), Some(owner)).map_err(failed)?;
        fs::set_permissions(path, Permissions::from_mode(mode)).map_err(failed)?;
        closed_list(&path.to_string_lossy())
    };
    make(folder, 0o755, 0)?;
    make(&folder.join("plugins"), 0o755, 0)?;
    make(&folder.join("data"), 0o700, user)?;
    // The login has to reach the sockets. Who may speak is decided for each call.
    make(&folder.join("run"), 0o755, user)?;
    make(key_folder(), 0o700, user)?;
    place_program(folder, PROGRAM, program).map_err(text)?;
    if let Some(key) = release_key {
        write(&folder.join(PUBLIC_KEY), key)?;
    }
    let prepared = Command::new(folder.join(PROGRAM))
        .arg("prepare")
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .uid(user)
        .gid(user)
        .output()
        .map_err(text)?;
    if !prepared.status.success() {
        let problem = String::from_utf8_lossy(&prepared.stderr).trim().to_string();
        return Err(format!("The key cannot be made: {problem}"));
    }
    write(Path::new(START_FILE), &start_file(login))
}

fn write(path: &Path, content: &str) -> Result {
    fs::write(path, content)
        .and_then(|()| fs::set_permissions(path, Permissions::from_mode(0o644)))
        .map_err(|e| format!("{} cannot be written: {e}", path.display()))
}

fn start_file(login: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>keyward</string>
    <key>UserName</key><string>{ACCOUNT}</string>
    <key>GroupName</key><string>{ACCOUNT}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{FOLDER}/{PROGRAM}</string>
        <string>serve</string>
        <string>--user</string>
        <string>{login}</string>
    </array>
    <key>KeepAlive</key><true/>
    <key>RunAtLoad</key><true/>
    <key>Umask</key><integer>63</integer>
    <key>HardResourceLimits</key><dict><key>Core</key><integer>0</integer></dict>
    <key>SoftResourceLimits</key><dict><key>Core</key><integer>0</integer></dict>
</dict>
</plist>
"#
    )
}

/// A hidden account that nobody can log in to. Its group has the same number.
fn add_account() -> Result<u32> {
    let dscl = |words: &[&str]| system("/usr/bin/dscl", &[&["."], words].concat());
    let used: Vec<u32> = [
        dscl(&["-list", "/Users", "UniqueID"])?,
        dscl(&["-list", "/Groups", "PrimaryGroupID"])?,
    ]
    .iter()
    .flat_map(|list| list.lines())
    .filter_map(|line| line.split_whitespace().last()?.parse().ok())
    .collect();
    let number = (300..500)
        .rev()
        .find(|number| !used.contains(number))
        .ok_or("There is no free number for the hidden account.")?;
    let name = number.to_string();
    let (user, group) = (format!("/Users/{ACCOUNT}"), format!("/Groups/{ACCOUNT}"));
    dscl(&["-create", &group, "PrimaryGroupID", &name])?;
    dscl(&["-create", &group, "Password", "*"])?;
    for (key, value) in [
        ("UniqueID", name.as_str()),
        ("PrimaryGroupID", &name),
        ("UserShell", "/usr/bin/false"),
        ("NFSHomeDirectory", "/var/empty"),
        ("RealName", "Keyward"),
        ("Password", "*"),
        ("IsHidden", "1"),
    ] {
        dscl(&["-create", &user, key, value])?;
    }
    Ok(number)
}

/// Finish only when the service answers and the login really cannot get to the files.
fn prove(service: &Address, login: u32) -> Result {
    let answer = version(service)?;
    if answer != env!("CARGO_PKG_VERSION") {
        return Err(format!("Another program answers: {answer}."));
    }
    let program = format!("{FOLDER}/{PROGRAM}");
    system(
        "/usr/bin/sudo",
        &["-n", "-u", &format!("#{login}"), "--", &program, "status"],
    )
    .map_err(|e| format!("The keeper does not answer the login: {e}"))?;
    let store = PathBuf::from(FOLDER).join("data/store");
    if guard::readable(&store, Some(login)).is_some() {
        return Err("The normal login can read the stored passwords.".into());
    }
    let key = Path::new(KEY);
    match guard::readable(key, Some(login)).or_else(|| guard::snapshots(key)) {
        Some(warning) => Err(warning),
        None => Ok(()),
    }
}

fn link() -> Result {
    if let Some(folder) = Path::new(LINK).parent() {
        check_place(folder, 0)?;
        closed_list(&folder.to_string_lossy())?;
    }
    symlink(Path::new(FOLDER).join(PROGRAM), LINK).map_err(text)
}

pub fn uninstall(service: &Address) -> Result {
    need_root()?;
    let found = leftovers();
    if found.is_empty() {
        return Err("There is no keeper on this Mac.".into());
    }
    println!("This deletes for ever: {}.", found.join(", "));
    match service.call(&Message::Status) {
        Ok(reply) => reply.lines.iter().for_each(|line| println!("  {line}")),
        Err(e) => println!("  The passwords cannot be listed: {e}"),
    }
    confirm("All passwords in the keeper are lost afterwards. Go on?")?;
    remove()?;
    println!("OK, the keeper is gone.");
    Ok(())
}

/// Take everything away and go on after a problem, so that as little as possible stays.
fn remove() -> Result {
    let mut problems = Vec::new();
    // It fails when the service is not loaded. The check below decides.
    let _ = system("/bin/launchctl", &["bootout", SERVICE]);
    if system("/bin/launchctl", &["print", SERVICE]).is_ok() {
        return Err("The service does not stop, so nothing was deleted.".into());
    }
    let program = Path::new(FOLDER).join(PROGRAM);
    if fs::read_link(LINK).is_ok_and(|target| target == program) {
        problems.extend(fs::remove_file(LINK).err().map(text));
    }
    if there(START_FILE) {
        problems.extend(fs::remove_file(START_FILE).err().map(text));
    }
    for folder in [key_folder(), Path::new(FOLDER)] {
        if fs::symlink_metadata(folder).is_ok() {
            problems.extend(fs::remove_dir_all(folder).err().map(text));
        }
    }
    for kind in ["Users", "Groups"] {
        if account(kind) {
            problems.extend(
                system(
                    "/usr/bin/dscl",
                    &[".", "-delete", &format!("/{kind}/{ACCOUNT}")],
                )
                .err(),
            );
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join(" "))
    }
}
