//! One aggregate reading per pass. The previous ticks live only in this collector.
use serde_json::{Value, json};

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as system;

// Idle first, followed by user, nice, system and interrupt ticks.
type Ticks = [u64; 5];

pub(super) struct Sampler<'a> {
    pub revision: &'a str,
    previous: Option<(i64, Ticks)>,
    last_percent: Option<f64>,
}

impl<'a> Sampler<'a> {
    pub fn new(revision: &'a str) -> Self {
        Self {
            revision,
            previous: None,
            last_percent: None,
        }
    }

    pub fn read(&mut self, at: i64) -> Value {
        let cpu = self.window(at, system::ticks());
        let memory = system::memory();
        json!({"cpuPercent": cpu, "memoryTotal": memory.map(|(total, _)| total),
            "memoryUsed": memory.and_then(|(total, free)| total.checked_sub(free)),
            "load": system::load()})
    }

    fn window(&mut self, at: i64, ticks: Option<Ticks>) -> Option<f64> {
        // Keep the start of the interval between passes so short bursts do not flicker on the map.
        if let (Some((before, start)), Some(now)) = (self.previous, ticks)
            && matches!(at.checked_sub(before), Some(1..10_000))
            && now.iter().zip(start).all(|(tick, old)| *tick >= old)
        {
            return self.last_percent;
        }
        self.last_percent = self.percent(at, ticks);
        self.last_percent
    }

    fn percent(&mut self, at: i64, ticks: Option<Ticks>) -> Option<f64> {
        let (before, previous) = std::mem::replace(&mut self.previous, ticks.map(|t| (at, t)))?;
        if !(1..=crate::receive::FRESH_MS).contains(&at.checked_sub(before)?) {
            return None;
        }
        let ticks = ticks?;
        let idle = ticks[0].checked_sub(previous[0])?;
        let mut busy = 0u64;
        for i in 1..ticks.len() {
            busy = busy.checked_add(ticks[i].checked_sub(previous[i])?)?;
        }
        let total = busy.checked_add(idle)?;
        (total > 0).then(|| 100.0 * busy as f64 / total as f64)
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::Ticks;
    use std::{fs::File, io::Read};

    // Only the aggregate line of stat, never all processors or interrupt counts.
    fn read(path: &str) -> Option<String> {
        let mut text = String::new();
        File::open(path)
            .ok()?
            .take(1024)
            .read_to_string(&mut text)
            .ok()?;
        Some(text)
    }

    pub(super) fn ticks() -> Option<Ticks> {
        let stat = read("/proc/stat")?;
        let mut fields = stat.lines().next()?.split_ascii_whitespace();
        if fields.next()? != "cpu" {
            return None;
        }
        // Match Node's five counters. Guest time is already counted in user and nice.
        let mut next = || fields.next()?.parse().ok();
        let user = next()?;
        let nice = next()?;
        let system = next()?;
        let idle = next()?;
        let _iowait = next()?;
        Some([idle, user, nice, system, next()?])
    }

    pub(super) fn memory() -> Option<(u64, u64)> {
        let info = read("/proc/meminfo")?;
        let bytes = |name| {
            let mut fields = info
                .lines()
                .find_map(|line| line.strip_prefix(name))?
                .split_ascii_whitespace();
            let kb = fields.next()?.parse::<u64>().ok()?;
            (fields.next()? == "kB").then_some(kb)?.checked_mul(1024)
        };
        let total = bytes("MemTotal:")?;
        (total > 0).then_some((total, bytes("MemAvailable:")?))
    }

    pub(super) fn load() -> Option<[f64; 3]> {
        let text = read("/proc/loadavg")?;
        let mut values = text.split_ascii_whitespace();
        let mut next = || values.next()?.parse().ok();
        Some([next()?, next()?, next()?])
    }
}

#[test]
fn processor_needs_two_fresh_readings_without_resets() {
    let mut sampler = Sampler::new("unreleased");
    let mut sample = |at, ticks| sampler.percent(at, ticks);
    let first = [10, 4, 1, 2, 0];
    let next = [12, 9, 1, 4, 1];
    assert_eq!(sample(0, Some(first)), None);
    assert_eq!(sample(1000, Some(next)), Some(80.0));
    assert_eq!(sample(2000, Some(next)), None);
    assert_eq!(sample(3000, None), None);
    assert_eq!(sample(4000, Some(first)), None);
    assert_eq!(sample(30000, Some(next)), None);
    assert_eq!(sample(31000, Some([11, 15, 1, 4, 1])), None);
    assert_eq!(sample(32000, Some([12, 15, 1, 4, 1])), Some(0.0));
}

#[test]
fn processor_repeats_a_complete_interval_until_the_next_one() {
    let mut sampler = Sampler::new("unreleased");
    let mut sample = |at, ticks| sampler.window(at, ticks);
    let first = [10, 4, 1, 2, 0];
    let next = [12, 9, 1, 4, 1];
    assert_eq!(sample(0, Some(first)), None);
    assert_eq!(sample(2000, Some([10, 6, 1, 2, 0])), None);
    assert_eq!(sample(10000, Some(next)), Some(80.0));
    assert_eq!(sample(12000, Some([14, 9, 1, 4, 1])), Some(80.0));
    assert_eq!(sample(20000, Some([22, 9, 1, 4, 1])), Some(0.0));
    assert_eq!(sample(22000, None), None);
    assert_eq!(sample(30000, Some(first)), None);
    assert_eq!(sample(56000, Some(next)), None);
}
