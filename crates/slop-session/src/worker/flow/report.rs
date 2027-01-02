use super::super::{ci, merged};
use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Group {
    pub plan: Vec<u64>,
    pub trees: BTreeSet<String>,
    pub shared: bool,
    pub waiting: Vec<String>,
    resolved: Vec<String>,
    pub ready: Vec<u64>,
}

fn at(v: &Value) -> Option<u64> {
    ci::parse_rfc3339_ms(v).map(|t| t / 1000)
}

fn numbers(ids: &[u64]) -> String {
    ids.iter()
        .map(|n| format!("#{n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn ready(p: &Value) -> bool {
    p["state"] == "OPEN"
        && p["isDraft"] == false
        && p["mergeable"] == "MERGEABLE"
        && p["mergeStateStatus"] == "CLEAN"
        && p["statusCheckRollup"].as_array().is_some_and(|checks| {
            let passed = |c: &Value| c["conclusion"] == "SUCCESS" || c["state"] == "SUCCESS";
            checks.iter().any(passed)
                && checks.iter().all(|c| {
                    passed(c) || c["conclusion"] == "SKIPPED" || c["conclusion"] == "NEUTRAL"
                })
        })
}

impl Group {
    pub fn observe(
        &mut self,
        task: &str,
        wait: &str,
        project: &str,
        rows: &[Value],
        pulls: &[Value],
    ) {
        let line = wait
            .trim_start_matches("Waiting on:")
            .trim()
            .to_ascii_lowercase();
        let checked = rows
            .iter()
            .rev()
            .find(|r| r["task"] == task && (r["kind"] == "gate" || r["mode"] == "diff"));
        if [
            "full test",
            "mac full test",
            "mac test place",
            "a full test",
            "a place for a full test",
            "a place for the full test",
            "the mac full test",
            "the full test",
            "the mac test place",
            "spine gate",
            "ikarus spine gate",
        ]
        .iter()
        .any(|s| line.starts_with(s))
            && checked.is_some_and(|r| r["verdict"] == "passed")
        {
            self.waiting.push(task.to_owned());
        }
        if (line.starts_with("merge of ") || line.starts_with("the merge of "))
            && let Some(p) = merged::named(&json!({"waitingOn":wait}))
            && p.project.eq_ignore_ascii_case(project)
            && pulls
                .iter()
                .any(|v| v["number"] == p.number && v["state"] == "MERGED")
        {
            self.resolved.push(format!("{task} #{}", p.number));
        }
    }

    pub fn findings(
        &self,
        rows: &[Value],
        pulls: &[Value],
        now: u64,
        room: bool,
        place: bool,
    ) -> Vec<Value> {
        let mut results = vec![];
        let mut add = |kind: &str, count: usize, what: String, next: &str| {
            results.push(json!({"kind":kind,"count":count,"work":what,"next":next}));
        };
        if !self.waiting.is_empty() && ((room && place) || self.shared) {
            add(
                "gate",
                self.waiting.len(),
                self.waiting.join(", "),
                "Check the free test place or share a gate for matching trees.",
            );
        }
        if room && !self.plan.is_empty() {
            add(
                "unclaimed",
                self.plan.len(),
                numbers(&self.plan),
                "Check these ready issues and assign work if permitted.",
            );
        }
        let mut red = BTreeMap::<&str, BTreeSet<&str>>::new();
        for r in rows {
            if r["kind"] == "gate"
                && r["exit_code"].as_i64().is_some_and(|n| n != 0)
                && let Some(task) = r["task"].as_str()
            {
                for name in r["failed_tests"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|s| {
                        !s.is_empty()
                            && s.len() <= 180
                            && s.bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b"_:".contains(&c))
                    })
                {
                    red.entry(name).or_default().insert(task);
                }
            }
        }
        for (name, tasks) in red {
            if tasks.len() > 1 {
                add(
                    "flake",
                    tasks.len(),
                    name.into(),
                    "Compare failures in distinct changes before repeating the test.",
                );
            }
        }
        if !self.resolved.is_empty() {
            add(
                "resolved",
                self.resolved.len(),
                self.resolved.join(", "),
                "Check the merge and resume the waiting work.",
            );
        }
        let cutoff = now.saturating_sub(7200);
        if !self.ready.is_empty()
            && !pulls
                .iter()
                .any(|p| p["state"] == "MERGED" && at(&p["mergedAt"]).is_none_or(|t| t > cutoff))
            && pulls.iter().any(|p| {
                self.ready.contains(&p["number"].as_u64().unwrap_or(0))
                    && at(&p["createdAt"]).is_some_and(|t| t <= cutoff)
            })
        {
            add(
                "stalled",
                self.ready.len(),
                numbers(&self.ready),
                "Check what prevents these green pull requests from merging.",
            );
        }
        results
    }
}
