//! What the operating system tells the keeper: who calls and what time it is.

use std::io;
use std::os::unix::net::UnixStream;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use rustix::time::{ClockId, clock_gettime};

use crate::rules::Now;

/// The user at the other end. The kernel says it, so nobody can claim to be someone else.
#[cfg(target_os = "macos")]
pub fn peer(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;
    let (mut user, mut group) = (0, 0);
    // SAFETY: the descriptor is open for the whole call and both pointers are valid for writing.
    if unsafe { libc::getpeereid(stream.as_raw_fd(), &raw mut user, &raw mut group) } == 0 {
        Ok(user)
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(target_os = "linux")]
pub fn peer(stream: &UnixStream) -> io::Result<u32> {
    Ok(rustix::net::sockopt::socket_peercred(stream)?.uid.as_raw())
}

pub fn now() -> io::Result<Now> {
    static BOOT: OnceLock<String> = OnceLock::new();
    let boot = match BOOT.get() {
        Some(boot) => boot,
        None => {
            let boot = boot()?;
            BOOT.get_or_init(|| boot)
        }
    };
    Ok(Now {
        date: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs(),
        // Unlike std's Instant this clock also runs while a Mac sleeps.
        clock: u64::try_from(clock_gettime(ClockId::Monotonic).tv_sec).unwrap_or_default(),
        boot: boot.clone(),
    })
}

#[cfg(target_os = "macos")]
fn boot() -> io::Result<String> {
    let output = std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "kern.bootsessionuuid"])
        .output()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        return Err(io::Error::other(
            "the computer does not name its last start",
        ));
    }
    Ok(text)
}

#[cfg(target_os = "linux")]
fn boot() -> io::Result<String> {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
}
