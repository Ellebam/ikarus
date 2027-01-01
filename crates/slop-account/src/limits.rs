//! Limits that live in memory, in a table that cannot grow without end.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

const KEYS: usize = 10_000;

pub struct Budget {
    most: u32,
    window: Duration,
    spent: Mutex<HashMap<String, (Instant, u32)>>,
}

impl Budget {
    pub fn new(most: u32, window: Duration) -> Self {
        Self {
            most,
            window,
            spent: Mutex::default(),
        }
    }

    fn with<T>(&self, work: impl FnOnce(&mut HashMap<String, (Instant, u32)>) -> T) -> T {
        work(&mut self.spent.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn left(&self, key: &str, now: Instant) -> bool {
        self.with(|spent| {
            spent.get(key).is_none_or(|(start, count)| {
                now.duration_since(*start) >= self.window || *count < self.most
            })
        })
    }

    /// Takes one. A full table refuses keys that it does not know yet.
    pub fn take(&self, key: &str, now: Instant) -> bool {
        self.with(|spent| {
            if !spent.contains_key(key) && spent.len() >= KEYS {
                spent.retain(|_, (start, _)| now.duration_since(*start) < self.window);
                if spent.len() >= KEYS {
                    return false;
                }
            }
            let entry = spent.entry(key.into()).or_insert((now, 0));
            if now.duration_since(entry.0) >= self.window {
                *entry = (now, 0);
            }
            if entry.1 >= self.most {
                return false;
            }
            entry.1 += 1;
            true
        })
    }
}

/// What counts as one address. Who has an IPv6 address has the whole network of 64 bits.
pub fn network(address: &str) -> Option<String> {
    Some(match address.parse::<IpAddr>().ok()?.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let [a, b, c, d, ..] = v6.segments();
            format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_budget_ends_and_comes_back() {
        let (budget, t0) = (Budget::new(2, Duration::from_secs(60)), Instant::now());
        assert!(budget.take("a", t0) && budget.take("a", t0));
        assert!(!budget.left("a", t0) && !budget.take("a", t0));
        assert!(budget.left("b", t0) && budget.take("b", t0));
        let later = t0 + Duration::from_secs(60);
        assert!(budget.left("a", later) && budget.take("a", later) && budget.take("a", later));
        assert!(!budget.take("a", later));
    }

    #[test]
    fn a_full_table_refuses_only_new_keys() {
        let (budget, t0) = (Budget::new(2, Duration::from_secs(60)), Instant::now());
        for i in 0..KEYS {
            assert!(budget.take(&i.to_string(), t0));
        }
        assert!(!budget.take("new", t0) && budget.take("7", t0));
        assert!(budget.take("new", t0 + Duration::from_secs(60)));
    }

    #[test]
    fn an_ipv6_network_counts_as_one() {
        let same = ["2001:db8:1:2::1", "2001:db8:1:2:ffff:1:2:3"].map(network);
        assert_eq!(same[0], same[1]);
        assert_ne!(network("2001:db8:1:3::1"), same[0]);
        assert_eq!(network("::ffff:192.0.2.1"), network("192.0.2.1"));
        assert_ne!(network("192.0.2.2"), network("192.0.2.1"));
        assert_eq!(network("192.0.2.1, 192.0.2.2"), None);
    }
}
