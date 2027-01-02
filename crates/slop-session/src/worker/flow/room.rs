use super::*;
use slop_core::api::{envelope::Operation, hosts};
use std::path::Path;

pub(super) fn enough(load: f64, cores: usize, memory: u64, disk: u64) -> bool {
    load < cores as f64 && memory >= 2 << 30 && disk >= 10 << 30
}

#[cfg(target_os = "macos")]
fn resources() -> Option<(f64, u64)> {
    let read = |tool: &str| {
        let mut cmd = std::process::Command::new(tool);
        let out = slop_core::api::process::run(
            cmd.env("LC_ALL", "C"),
            std::time::Duration::from_secs(2),
            16384,
        )
        .ok()?;
        (out.code == 0)
            .then(|| String::from_utf8(out.stdout).ok())
            .flatten()
    };
    let load = read("/usr/bin/uptime")?
        .rsplit_once("load averages:")?
        .1
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let stats = read("/usr/bin/vm_stat")?;
    let page: u64 = stats
        .split_once("page size of ")?
        .1
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let count = |key: &str| {
        stats
            .lines()
            .find_map(|s| s.strip_prefix(key))?
            .trim()
            .trim_end_matches('.')
            .parse::<u64>()
            .ok()
    };
    Some((
        load,
        (count("Pages free:")? + count("Pages inactive:")?) * page,
    ))
}

#[cfg(target_os = "linux")]
fn resources() -> Option<(f64, u64)> {
    let load = std::fs::read_to_string("/proc/loadavg")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let memory = std::fs::read_to_string("/proc/meminfo")
        .ok()?
        .split_once("MemAvailable:")?
        .1
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?;
    Some((load, memory * 1024))
}

fn local(dir: &Path) -> Option<(bool, bool)> {
    let (load, memory) = resources()?;
    let d = rustix::fs::statvfs(dir).ok()?;
    let free = enough(
        load,
        std::thread::available_parallelism().ok()?.get(),
        memory,
        d.f_bavail * d.f_frsize,
    );
    let place = (1..=if cfg!(target_os = "macos") { 1 } else { 2 }).any(|n| {
        let file = dir.join(format!("full-test-{n}.lock"));
        Lock::check(&file).is_ok() && (!file.exists() || Lock::acquire_shared(&file).is_ok())
    });
    Some((free, free && place))
}

pub(crate) fn reply() -> Result<Value, String> {
    let (room, place) = local(&workspace::home()?.state()).unwrap_or_default();
    Ok(json!({"room":room,"place":place,"at":super::super::now()}))
}

pub(super) fn available(dir: &Path, config: &Path) -> (bool, bool) {
    let (mut room, mut place) = local(dir).unwrap_or_default();
    for host in hosts::read(&config.join("hosts.json"), hosts::Part::AgentHosts).unwrap_or_default()
    {
        if place {
            break;
        }
        if !super::super::is_local_host(&host)
            && let Ok(v) = crate::remote::request(
                &host,
                Operation::WorkerStatus,
                json!({"host":host,"room":true}),
                false,
            )
            && v["at"]
                .as_u64()
                .is_some_and(|t| t.abs_diff(super::super::now()) <= 60000)
            && v["room"] == true
        {
            room = true;
            place = v["place"] == true;
        }
    }
    (room, place)
}
