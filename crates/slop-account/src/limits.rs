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

    /// Takes one. A full table forgets the keys that took the least, so many quiet strangers
    /// neither lock a new one out nor set a loud one free.
    pub fn take(&self, key: &str, now: Instant) -> bool {
        self.with(|spent| {
            if !spent.contains_key(key) && spent.len() >= KEYS {
                spent.retain(|_, (start, _)| now.duration_since(*start) < self.window);
                if spent.len() >= KEYS {
                    let least = spent.values().map(|(_, count)| *count).min();
                    spent.retain(|_, (_, count)| Some(*count) > least);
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

    /// How long a key that has nothing left must wait, in minutes, rounded up.
    pub fn minutes_left(&self, key: &str, now: Instant) -> u64 {
        self.with(|spent| {
            let left = spent.get(key).map(|(start, _)| {
                self.window
                    .saturating_sub(now.duration_since(*start))
                    .as_secs()
            });
            left.unwrap_or_default().div_ceil(60).max(1)
        })
    }

    /// Whether the key could take one more in its window.
    pub fn left(&self, key: &str) -> bool {
        self.with(|spent| spent.get(key).is_none_or(|(_, count)| *count < self.most))
    }

    /// For a call that turned out to be a good one.
    pub fn give_back(&self, key: &str) {
        self.with(|spent| {
            if let Some((_, count)) = spent.get_mut(key) {
                *count = count.saturating_sub(1);
            }
        });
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
        assert!(!budget.take("a", t0));
        assert!(budget.take("b", t0));
        let later = t0 + Duration::from_secs(60);
        assert!(budget.take("a", later) && budget.take("a", later));
        assert!(!budget.take("a", later));
    }

    #[test]
    fn a_place_can_be_given_back_once() {
        let (budget, t0) = (Budget::new(2, Duration::from_secs(60)), Instant::now());
        budget.give_back("nobody");
        assert!(budget.take("a", t0) && budget.take("a", t0));
        budget.give_back("a");
        assert!(budget.take("a", t0) && !budget.take("a", t0));
        for _ in 0..9 {
            budget.give_back("a");
        }
        assert!(budget.take("a", t0) && budget.take("a", t0) && !budget.take("a", t0));
    }

    #[test]
    fn a_full_table_forgets_the_quiet_keys_and_no_loud_one() {
        let (budget, t0) = (Budget::new(2, Duration::from_secs(60)), Instant::now());
        assert!(budget.take("loud", t0) && budget.take("loud", t0));
        for i in 0..3 * KEYS {
            assert!(budget.take(&i.to_string(), t0), "{i} is new");
            assert!(budget.with(|spent| spent.len()) <= KEYS);
        }
        assert!(!budget.take("loud", t0));
        let later = t0 + Duration::from_secs(60);
        for i in 0..KEYS {
            budget.take(&i.to_string(), later);
        }
        assert!(budget.take("loud", later));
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
