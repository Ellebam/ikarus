//! What the operator does to the installed keeper itself. It needs root and works on the files directly.

use std::fs;
use std::io::{self, BufRead};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::command::Address;
use crate::message::Message;
use crate::rules::check_name;
use crate::update;

type Result<T = ()> = std::result::Result<T, String>;

pub const SERVICE: &str = "system/keyward";
const START_TIME: Duration = Duration::from_secs(20);

pub fn need_root() -> Result {
    if rustix::process::geteuid().is_root() {
        return Ok(());
    }
    Err("Only the operator can do this, with sudo.".into())
}

/// Run a tool of the system by its full path and without the caller's environment.
pub fn system(program: &str, words: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(words)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{program} does not start: {e}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let text = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "{program} {} failed: {}",
        words.join(" "),
        text.trim()
    ))
}

/// Wait until the service answers and return its version.
pub fn version(service: &Address) -> Result<String> {
    let start = Instant::now();
    loop {
        match service.call(&Message::Version) {
            Ok(reply) => return Ok(reply.lines.join(" ")),
            Err(text) if start.elapsed() > START_TIME => return Err(text),
            Err(_) => sleep(Duration::from_millis(200)),
        }
    }
}

fn restart(service: &Address) -> Result<String> {
    system("/bin/launchctl", &["kickstart", "-k", SERVICE])?;
    version(service)
}

pub fn update(folder: &Path, service: &Address, file: &Path) -> Result<String> {
    need_root()?;
    update::check_place(folder, 0)?;
    // This command can be an older one than the installed keeper.
    let program = folder.join(update::PROGRAM);
    let installed = system(&program.to_string_lossy(), &["--version"])?;
    let installed = installed.trim().trim_start_matches("keyward ");
    update::update(folder, file, installed, || restart(service))
}

pub fn back(folder: &Path, service: &Address) -> Result<String> {
    need_root()?;
    update::check_place(folder, 0)?;
    update::back(folder, || restart(service))
}

/// The operator types the word himself. An empty input is a no.
pub fn confirm(question: &str) -> Result {
    eprintln!("{question} Type yes:");
    let mut line = String::new();
    io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    if line.trim() == "yes" {
        return Ok(());
    }
    Err("Nothing was changed.".into())
}

pub fn add_plugin(folder: &Path, service: &Address, file: &Path, sum: Option<&str>) -> Result {
    need_root()?;
    let plugins = folder.join("plugins");
    update::check_place(&plugins, 0)?;
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let name = name.strip_prefix("keyward-").unwrap_or(name);
    check_name(name)?;
    if name == "value" {
        return Err("This name has another meaning.".into());
    }
    let bytes = update::load(file)?;
    update::check_program(&bytes)?;
    let found = update::checksum(&bytes);
    match sum {
        Some(sum) if sum.eq_ignore_ascii_case(&found) => {}
        Some(_) => return Err(format!("The checksum is {found}, so nothing was changed.")),
        None => confirm(&format!(
            "The plugin {name} will see the passwords whose use cases name it.\nIts checksum is {found}.\nAdd it?"
        ))?,
    }
    // The one before comes back when the new one does not work.
    let before = plugins
        .join(name)
        .exists()
        .then(|| update::load(&plugins.join(name)))
        .transpose()?;
    let failed = |e: io::Error| e.to_string();
    update::place_program(&plugins, name, &bytes).map_err(failed)?;
    if service
        .call(&Message::Reload { name: name.into() })?
        .lines
        .iter()
        .any(|known| known == name)
    {
        println!("OK, the plugin {name} works.");
        return Ok(());
    }
    match before {
        Some(before) => update::place_program(&plugins, name, &before).map_err(failed)?,
        None => fs::remove_file(plugins.join(name)).map_err(failed)?,
    }
    service.call(&Message::Reload { name: name.into() })?;
    Err("This plugin does not describe itself, so nothing was changed.".into())
}

pub fn remove_plugin(folder: &Path, service: &Address, name: &str) -> Result {
    need_root()?;
    check_name(name)?;
    let path = folder.join("plugins").join(name);
    fs::remove_file(&path).map_err(|e| format!("The plugin {name} cannot be removed: {e}"))?;
    service.call(&Message::Reload { name: name.into() })?;
    println!("OK, the plugin {name} is gone. Its use cases stay but do nothing.");
    Ok(())
}
