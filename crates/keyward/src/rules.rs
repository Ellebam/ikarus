//! Who may do what, and until when. Nothing here reads a clock, a file or a socket.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use keyward_plugin::{Settings, Value};

pub const DAY: u64 = 24 * 60 * 60;
pub const LONGEST_GRANT: u64 = DAY;
pub const LONGEST_LEARNING: u64 = 14 * DAY;
const SHORTEST: u64 = 1;
/// Small corrections of the date are normal. A larger step back ends every temporary access.
const DATE_TOLERANCE: u64 = 120;
const MAX_USES: usize = 16;
const MAX_REQUESTS: usize = 20;
/// Questions for more access wait for a day, so they must leave room for the others.
const MAX_ACCESS_REQUESTS: usize = 5;
/// An old question must not be answered by mistake.
const LONGEST_QUESTION: u64 = DAY;
const MAX_RECORDS: usize = 200;
const MAX_VALUE: usize = 64 * 1024;
const MAX_TEXT: usize = 200;

type Result<T = ()> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// Came through `sudo`.
    Root,
    /// The login in which agents work.
    Login,
}

/// The time as the service sees it. `clock` also runs while the computer sleeps and starts again with `boot`.
#[derive(Clone, Debug)]
pub struct Now {
    pub date: u64,
    pub clock: u64,
    pub boot: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    /// Each use needs a yes.
    Ask,
    /// Use without a question.
    Free,
    /// Also change secrets and use cases, only for a time.
    Admin,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Free => "free",
            Self::Admin => "admin",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct End {
    date: u64,
    clock: u64,
    boot: String,
}

impl End {
    fn after(seconds: u64, now: &Now) -> Self {
        Self {
            date: now.date + seconds,
            clock: now.clock + seconds,
            boot: now.boot.clone(),
        }
    }

    fn reached(&self, now: &Now) -> bool {
        now.date >= self.date || (now.boot == self.boot && now.clock >= self.clock)
    }

    fn left(&self, now: &Now) -> String {
        let minutes = self.date.saturating_sub(now.date).div_ceil(60);
        format!("{}h {}min left", minutes / 60, minutes % 60)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Grant {
    level: Level,
    end: End,
    /// The use cases before Admin. They come back at the end.
    before: BTreeMap<String, Vec<Use>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Area {
    level: Level,
    grant: Option<Grant>,
    learning: Option<End>,
    /// Use cases from the last Admin time that the operator can still keep.
    ended: BTreeMap<String, Vec<Use>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Use {
    pub plugin: String,
    pub settings: Settings,
    pub change: bool,
}

impl Use {
    fn text(&self) -> String {
        let settings: Vec<_> = self
            .settings
            .iter()
            // Each one is short, so that a long one cannot push the target out of sight.
            .map(|(name, value)| format!("{}={}", clean(name), shorten(&clean(value))))
            .collect();
        let may = if self.change { "change" } else { "read" };
        format!("{} {may} {}", self.plugin, settings.join(" "))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Secret {
    area: String,
    value: Value,
    previous: Option<Value>,
    /// The value came from an agent, so `previous` still holds the one before.
    replaced: bool,
    uses: Vec<Use>,
    /// The operator allowed that programs get the value itself.
    hand_out: bool,
    /// Somebody outside the keeper may know the value, so it should be renewed.
    seen: bool,
    /// The operator decided about it, so learning no longer hands it out.
    decided: bool,
    records: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    Use {
        secret: String,
        /// None means the value itself.
        used: Option<Use>,
        change: bool,
        text: String,
    },
    Access {
        areas: Vec<String>,
        level: Level,
        seconds: u64,
        reason: String,
    },
}

/// A question to the operator. It never changes and its number is never used again.
#[derive(Clone, Debug)]
pub struct Request {
    pub number: u64,
    pub wish: Wish,
    pub answer: Option<bool>,
    /// The date of the question.
    asked: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Yes,
    Ask,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    areas: BTreeMap<String, Area>,
    secrets: BTreeMap<String, Secret>,
    last_number: u64,
    /// The latest date the keeper has seen.
    date: u64,
    #[serde(skip)]
    requests: Vec<Request>,
}

impl State {
    /// End what is over. Returns the areas that lost access. Every other call comes after this one.
    pub fn expire(&mut self, now: &Now) -> Vec<String> {
        let back = now.date + DATE_TOLERANCE < self.date;
        let over: Vec<_> = self
            .areas
            .iter()
            .filter(|(_, area)| {
                let ends = area.grant.iter().map(|g| &g.end).chain(&area.learning);
                ends.into_iter().any(|end| back || end.reached(now))
            })
            .map(|(name, _)| name.clone())
            .collect();
        for name in &over {
            let area = &self.areas[name];
            let grant = area
                .grant
                .as_ref()
                .is_some_and(|g| back || g.end.reached(now));
            let learning = area
                .learning
                .as_ref()
                .is_some_and(|e| back || e.reached(now));
            self.stop(name, grant, learning);
        }
        // Nobody waits at the other end of these. The others end with their caller.
        self.requests.retain(|r| {
            !matches!(r.wish, Wish::Access { .. }) || !back && now.date < r.asked + LONGEST_QUESTION
        });
        self.date = if back {
            now.date
        } else {
            self.date.max(now.date)
        };
        over
    }

    /// True while a time runs, so that the service stores the date now and then.
    pub fn temporary(&self) -> bool {
        self.areas
            .values()
            .any(|area| area.grant.is_some() || area.learning.is_some())
    }

    fn stop(&mut self, name: &str, grant: bool, learning: bool) {
        let Some(area) = self.areas.get_mut(name) else {
            return;
        };
        if learning {
            area.learning = None;
        }
        if !grant {
            return;
        }
        let Some(grant) = area.grant.take().filter(|g| g.level == Level::Admin) else {
            return;
        };
        area.ended.clear();
        for (secret, entry) in self.secrets.iter_mut().filter(|(_, s)| s.area == name) {
            let before = grant.before.get(secret).cloned().unwrap_or_default();
            if entry.uses != before {
                let new = std::mem::replace(&mut entry.uses, before);
                area.ended.insert(secret.clone(), new);
            }
        }
    }

    pub fn end(&mut self, area: &str) -> Result {
        self.area(area)?;
        self.stop(area, true, true);
        Ok(())
    }

    fn area(&self, name: &str) -> Result<&Area> {
        self.areas
            .get(name)
            .ok_or_else(|| "There is no such area.".into())
    }

    fn secret(&self, name: &str) -> Result<&Secret> {
        self.secrets
            .get(name)
            .ok_or_else(|| "There is no such secret.".into())
    }

    fn secret_mut(&mut self, name: &str) -> Result<&mut Secret> {
        self.secrets
            .get_mut(name)
            .ok_or_else(|| "There is no such secret.".into())
    }

    pub fn area_of(&self, secret: &str) -> Option<&str> {
        self.secrets.get(secret).map(|s| s.area.as_str())
    }

    pub fn level(&self, area: &str) -> Level {
        self.areas.get(area).map_or(Level::Ask, |a| {
            a.grant.as_ref().map_or(a.level, |g| g.level)
        })
    }

    fn may_change(&self, caller: Caller, area: &str) -> Result {
        if caller == Caller::Root || self.level(area) == Level::Admin {
            return Ok(());
        }
        Err(format!(
            "Only the operator can do this, with sudo or by giving Admin for the area {}.",
            clean(area)
        ))
    }

    pub fn add(&mut self, caller: Caller, name: &str, area: Option<&str>, value: Value) -> Result {
        check_name(name)?;
        if value.bytes().is_empty() || value.bytes().len() > MAX_VALUE {
            return Err("The value is empty or longer than 64 KiB.".into());
        }
        if let Some(secret) = self.secrets.get(name) {
            let home = secret.area.clone();
            if area.is_some_and(|area| area != home) {
                return Err(format!("This secret already exists in the area {home}."));
            }
            self.may_change(caller, &home)?;
            let secret = self.secret_mut(name)?;
            let old = std::mem::replace(&mut secret.value, value);
            if !secret.replaced {
                secret.previous = Some(old);
            }
            secret.replaced = caller != Caller::Root;
            secret.seen = caller != Caller::Root;
            return Ok(());
        }
        let area = area.unwrap_or("main");
        check_name(area)?;
        self.may_change(caller, area)?;
        self.areas.entry(area.into()).or_insert_with(|| Area {
            level: Level::Ask,
            grant: None,
            learning: None,
            ended: BTreeMap::new(),
        });
        self.secrets.insert(
            name.into(),
            Secret {
                area: area.into(),
                value,
                previous: None,
                replaced: false,
                uses: Vec::new(),
                hand_out: false,
                seen: caller != Caller::Root,
                decided: false,
                records: BTreeMap::new(),
            },
        );
        Ok(())
    }

    /// Go back to the value before the last `add`.
    pub fn restore(&mut self, name: &str) -> Result {
        let secret = self.secret_mut(name)?;
        let previous = secret
            .previous
            .take()
            .ok_or("There is no previous value.")?;
        secret.previous = Some(std::mem::replace(&mut secret.value, previous));
        secret.replaced = false;
        Ok(())
    }

    pub fn remove(&mut self, name: &str) -> Result {
        self.secrets
            .remove(name)
            .map(drop)
            .ok_or_else(|| "There is no such secret.".into())
    }

    /// The first look at a new use case, before a plugin gets the value to check it.
    pub fn may_allow(&self, caller: Caller, name: &str, plugin: &str) -> Result<Value> {
        let secret = self.secret(name)?;
        self.may_change(caller, &secret.area)?;
        if caller == Caller::Login && secret.uses.iter().any(|u| u.plugin != plugin) {
            return Err("Only the operator can give a secret to another plugin.".into());
        }
        if caller == Caller::Login && secret.uses.is_empty() && secret.decided {
            return Err("The operator took the use cases away, so only he can set one.".into());
        }
        if secret.uses.len() >= MAX_USES {
            return Err("This secret has too many use cases.".into());
        }
        Ok(secret.value.clone())
    }

    pub fn allow(&mut self, caller: Caller, name: &str, used: Use) -> Result {
        self.may_allow(caller, name, &used.plugin)?;
        let secret = self.secret_mut(name)?;
        secret
            .uses
            .retain(|u| u.plugin != used.plugin || u.settings != used.settings);
        secret.uses.push(used.clone());
        if caller == Caller::Root {
            secret.decided = true;
            // What the operator sets during Admin stays when Admin ends.
            if let Some(before) = self.before_admin(name) {
                before.retain(|u| u.plugin != used.plugin || u.settings != used.settings);
                before.push(used);
            }
        }
        Ok(())
    }

    fn before_admin(&mut self, name: &str) -> Option<&mut Vec<Use>> {
        let area = self.secrets.get(name)?.area.clone();
        let grant = self.areas.get_mut(&area)?.grant.as_mut()?;
        (grant.level == Level::Admin).then(|| grant.before.entry(name.into()).or_default())
    }

    pub fn deny(&mut self, name: &str) -> Result {
        let secret = self.secret_mut(name)?;
        secret.uses.clear();
        secret.hand_out = false;
        secret.decided = true;
        if let Some(before) = self.before_admin(name) {
            before.clear();
        }
        Ok(())
    }

    pub fn hand_out(&mut self, name: &str) -> Result {
        let secret = self.secret_mut(name)?;
        secret.hand_out = true;
        secret.seen = true;
        secret.decided = true;
        Ok(())
    }

    pub fn set_level(&mut self, name: &str, level: Level) -> Result {
        if level == Level::Admin {
            return Err("Admin is only for a time. Use grant.".into());
        }
        self.area(name)?;
        self.areas
            .entry(name.into())
            .and_modify(|a| a.level = level);
        Ok(())
    }

    /// Turn "all" or names into areas that exist.
    fn choose(&self, names: &[String]) -> Result<Vec<String>> {
        if names == ["all"] {
            return Ok(self.areas.keys().cloned().collect());
        }
        let chosen: BTreeSet<_> = names.iter().cloned().collect();
        for name in &chosen {
            self.area(name)?;
        }
        Ok(chosen.into_iter().collect())
    }

    pub fn grant(&mut self, names: &[String], level: Level, seconds: u64, now: &Now) -> Result {
        if level == Level::Ask || !(SHORTEST..=LONGEST_GRANT).contains(&seconds) {
            return Err("Give free or admin, for at most 24 hours.".into());
        }
        for name in self.choose(names)? {
            self.stop(&name, true, false);
            let mut before = BTreeMap::new();
            if level == Level::Admin {
                for (secret, entry) in self.secrets.iter_mut().filter(|(_, s)| s.area == name) {
                    before.insert(secret.clone(), entry.uses.clone());
                    // Admin can point a secret to another target.
                    entry.seen = true;
                }
            }
            if let Some(area) = self.areas.get_mut(&name) {
                area.grant = Some(Grant {
                    level,
                    end: End::after(seconds, now),
                    before,
                });
            }
        }
        Ok(())
    }

    pub fn learn(&mut self, name: &str, seconds: u64, now: &Now) -> Result {
        if !(SHORTEST..=LONGEST_LEARNING).contains(&seconds) {
            return Err("Learning takes at most 14 days.".into());
        }
        check_name(name)?;
        let area = self.areas.entry(name.into()).or_insert_with(|| Area {
            level: Level::Ask,
            grant: None,
            learning: None,
            ended: BTreeMap::new(),
        });
        // What nobody decides asks each time afterwards.
        area.level = Level::Ask;
        area.learning = Some(End::after(seconds, now));
        Ok(())
    }

    /// Keep the use cases that a secret got during the last Admin time. They can no longer change then.
    pub fn keep(&mut self, name: &str) -> Result {
        let home = self.secret(name)?.area.clone();
        let area = self.areas.get_mut(&home).ok_or("There is no such area.")?;
        if area.grant.as_ref().is_some_and(|g| g.level == Level::Admin) {
            return Err(
                "Admin still runs, so the use cases can still change. End it first.".into(),
            );
        }
        let uses = area
            .ended
            .remove(name)
            .ok_or("There is nothing to keep for this secret.")?;
        let secret = self.secret_mut(name)?;
        secret.uses = uses;
        secret.decided = true;
        Ok(())
    }

    pub fn uses(&self, secret: &str, plugin: &str) -> Result<Vec<Use>> {
        let uses: Vec<_> = self
            .secret(secret)?
            .uses
            .iter()
            .filter(|u| u.plugin == plugin)
            .cloned()
            .collect();
        if uses.is_empty() {
            return Err("This secret has no use case for this plugin.".into());
        }
        Ok(uses)
    }

    /// All pairs of plugin and secret with a use case.
    pub fn pairs(&self) -> BTreeSet<(String, String)> {
        self.secrets
            .iter()
            .flat_map(|(name, s)| s.uses.iter().map(|u| (u.plugin.clone(), name.clone())))
            .collect()
    }

    /// The rule for one use, asked again for every action.
    pub fn decide(&self, secret: &str, used: &Use, change: bool) -> Result<Decision> {
        let entry = self.secret(secret)?;
        if !entry.uses.contains(used) {
            return Err("This use case does not exist any more.".into());
        }
        if change && !used.change {
            return Err("This use case only reads.".into());
        }
        Ok(self.by_level(&entry.area))
    }

    /// The rule for handing out the value itself.
    pub fn decide_value(&self, secret: &str) -> Result<Decision> {
        let entry = self.secret(secret)?;
        let learning = self.area(&entry.area)?.learning.is_some();
        if learning && !entry.decided {
            return Ok(Decision::Yes);
        }
        if entry.hand_out {
            return Ok(self.by_level(&entry.area));
        }
        Err(
            "The value of this secret is not handed out. It only works through its use cases."
                .into(),
        )
    }

    fn by_level(&self, area: &str) -> Decision {
        if self.level(area) == Level::Ask {
            Decision::Ask
        } else {
            Decision::Yes
        }
    }

    pub fn value(&self, secret: &str) -> Result<Value> {
        Ok(self.secret(secret)?.value.clone())
    }

    /// Note who got a value. The caller names the program, so this is a hint and no proof.
    pub fn record(&mut self, secret: &str, program: &str) -> Result {
        let entry = self.secret_mut(secret)?;
        entry.seen = true;
        if entry.records.len() < MAX_RECORDS || entry.records.contains_key(program) {
            *entry.records.entry(program.into()).or_default() += 1;
        }
        Ok(())
    }

    pub fn ask(&mut self, wish: Wish) -> Result<u64> {
        if let Wish::Access {
            areas,
            level,
            seconds,
            ..
        } = &wish
        {
            self.choose(areas)?;
            if *level == Level::Ask || !(SHORTEST..=LONGEST_GRANT).contains(seconds) {
                return Err("Ask for free or admin, for at most 24 hours.".into());
            }
        }
        // An access request waits for nobody, so the same one again keeps its number.
        if let Some(open) = self
            .requests
            .iter()
            .find(|r| matches!(wish, Wish::Access { .. }) && r.wish == wish)
        {
            return Ok(open.number);
        }
        let access = |wish: &Wish| matches!(wish, Wish::Access { .. });
        let open = self.requests.iter().filter(|r| access(&r.wish)).count();
        if self.requests.len() >= MAX_REQUESTS || access(&wish) && open >= MAX_ACCESS_REQUESTS {
            return Err("Too many questions are open. The operator must answer some first.".into());
        }
        self.last_number += 1;
        self.requests.push(Request {
            number: self.last_number,
            wish,
            answer: None,
            asked: self.date,
        });
        Ok(self.last_number)
    }

    /// The operator answers one question. Returns what he decided about, in the keeper's own words.
    pub fn answer(&mut self, number: u64, yes: bool, now: &Now) -> Result<Vec<String>> {
        let place = self
            .requests
            .iter()
            .position(|r| r.number == number && r.answer.is_none())
            .ok_or("There is no open question with this number.")?;
        let lines = self.requests[place].lines();
        if let Wish::Access {
            areas,
            level,
            seconds,
            ..
        } = self.requests[place].wish.clone()
        {
            if yes {
                self.grant(&areas, level, seconds, now)?;
            }
            self.requests.remove(place);
        } else {
            self.requests[place].answer = Some(yes);
        }
        Ok(lines)
    }

    pub fn answered(&self, number: u64) -> Option<bool> {
        self.requests.iter().find(|r| r.number == number)?.answer
    }

    pub fn forget(&mut self, number: u64) {
        self.requests.retain(|r| r.number != number);
    }

    pub fn status(&self, now: &Now) -> Vec<String> {
        let mut lines = Vec::new();
        for (name, area) in &self.areas {
            let mut line = format!("{name}: {}", area.level.name());
            if let Some(grant) = &area.grant {
                line += &format!(", now {} ({})", grant.level.name(), grant.end.left(now));
            }
            if let Some(end) = &area.learning {
                line += &format!(", learning ({})", end.left(now));
            }
            lines.push(line);
            for (secret, entry) in self.secrets.iter().filter(|(_, s)| s.area == *name) {
                let mut notes = Vec::new();
                if entry.hand_out {
                    notes.push("VALUE IS HANDED OUT");
                }
                if entry.seen {
                    notes.push("renew it, others may know it");
                }
                lines.push(format!("  {secret} {}", notes.join(", ")).trim_end().into());
                lines.extend(entry.uses.iter().map(|u| format!("    {}", u.text())));
                if let Some(uses) = area.ended.get(secret) {
                    lines.push(format!(
                        "    ended with Admin, sudo keyward keep {secret} brings back:"
                    ));
                    lines.extend(uses.iter().map(|u| format!("      {}", u.text())));
                }
            }
        }
        for request in self.requests.iter().filter(|r| r.answer.is_none()) {
            lines.extend(request.lines());
        }
        lines
    }

    /// What learning saw. `plugins` names the plugin that fits a program.
    pub fn review(&self, name: &str, plugins: &BTreeMap<String, String>) -> Result<Vec<String>> {
        self.area(name)?;
        let mut lines = vec!["The callers named these programs themselves.".to_string()];
        for (secret, entry) in self.secrets.iter().filter(|(_, s)| s.area == name) {
            let state = if entry.decided { "decided" } else { "open" };
            lines.push(format!("{secret} ({state})"));
            let mut fits = BTreeSet::new();
            for (program, count) in &entry.records {
                lines.push(format!("  {count} x {program}"));
                let program = program.split(' ').next().unwrap_or_default();
                fits.extend(plugins.get(program));
            }
            if !entry.decided {
                lines.extend(fits.iter().map(|plugin| {
                    format!("  proposal: sudo keyward allow {secret} {plugin} <where to>")
                }));
            }
        }
        Ok(lines)
    }
}

impl Request {
    /// The keeper's own facts come first. Words of the caller stand on a line of their own.
    pub fn lines(&self) -> Vec<String> {
        let number = self.number;
        match &self.wish {
            Wish::Use {
                secret,
                used,
                change,
                text,
            } => {
                let target = used
                    .as_ref()
                    .map_or("HAND OUT THE VALUE ITSELF".into(), Use::text);
                let does = if *change { "changes" } else { "reads" };
                vec![
                    format!("question {number}: use {secret} once, {does}, allowed for: {target}"),
                    format!("  the request: {}", clean(text)),
                ]
            }
            Wish::Access {
                areas,
                level,
                seconds,
                reason,
            } => vec![
                format!(
                    "question {number}: {} for {} during {} minutes",
                    level.name(),
                    clean(&areas.join(", ")),
                    seconds.div_ceil(60)
                ),
                format!("  the caller says: {}", clean(reason)),
            ],
        }
    }
}

/// Names go into file names and onto the operator's screen.
pub fn check_name(name: &str) -> Result {
    let good = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    if name.len() > 40
        || name == "all"
        || !name.starts_with(|c: char| c.is_ascii_lowercase())
        || !name.chars().all(good)
    {
        return Err(
            "A name has up to 40 characters from a-z, 0-9, - and _ and starts with a letter."
                .into(),
        );
    }
    Ok(())
}

fn shorten(text: &str) -> String {
    const LENGTH: usize = 80;
    let mut short: String = text.chars().take(LENGTH).collect();
    if text.chars().nth(LENGTH).is_some() {
        short.push_str("...");
    }
    short
}

/// Text from outside, made harmless for a terminal. Control and direction characters become a question mark.
pub fn clean(text: &str) -> String {
    let harmless =
        |c: char| c == ' ' || c.is_ascii_graphic() || (!c.is_ascii() && c.is_alphanumeric());
    let mut short: String = text
        .chars()
        .take(MAX_TEXT)
        .map(|c| if harmless(c) { c } else { '?' })
        .collect();
    if text.chars().nth(MAX_TEXT).is_some() {
        short.push_str("...");
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(date: u64, clock: u64, boot: &str) -> Now {
        Now {
            date,
            clock,
            boot: boot.into(),
        }
    }

    fn state() -> State {
        let mut state = State::default();
        state.expire(&at(1_000_000, 100, "a"));
        state
            .add(
                Caller::Root,
                "robot",
                Some("work"),
                Value::new(b"x".to_vec()),
            )
            .unwrap();
        state
    }

    fn free(seconds: u64) -> State {
        let mut state = state();
        state
            .grant(
                &["all".into()],
                Level::Free,
                seconds,
                &at(1_000_000, 100, "a"),
            )
            .unwrap();
        state
    }

    #[test]
    fn a_time_ends_by_date_or_by_clock() {
        for (now, level) in [
            (at(1_000_059, 159, "a"), Level::Free),
            (at(1_000_060, 159, "a"), Level::Ask),
            // The date was held back a little, the clock was not.
            (at(1_000_001, 160, "a"), Level::Ask),
            // A new start of the computer begins a new clock.
            (at(1_000_059, 5_000, "b"), Level::Free),
            (at(1_000_060, 1, "b"), Level::Ask),
        ] {
            let mut state = free(60);
            state.expire(&now);
            assert_eq!(state.level("work"), level, "{now:?}");
        }
    }

    #[test]
    fn a_date_that_goes_back_ends_everything() {
        let mut state = free(3600);
        state.learn("home", 3600, &at(1_000_000, 100, "a")).unwrap();
        state.expire(&at(1_000_500, 1, "b"));
        assert_eq!(state.level("work"), Level::Free);
        assert_eq!(state.expire(&at(1_000_300, 2, "b")), ["home", "work"]);
        assert_eq!(state.level("work"), Level::Ask);
        assert!(!state.temporary());
    }

    #[test]
    fn an_agent_cannot_move_a_password_to_another_plugin() {
        let mut state = state();
        let used = |plugin: &str| Use {
            plugin: plugin.into(),
            settings: Settings::new(),
            change: false,
        };
        state.allow(Caller::Root, "robot", used("ssh")).unwrap();
        let now = at(1_000_000, 100, "a");
        state
            .grant(&["work".into()], Level::Admin, 60, &now)
            .unwrap();
        assert!(state.allow(Caller::Login, "robot", used("web")).is_err());
        state.allow(Caller::Root, "robot", used("web")).unwrap();
        state.end("work").unwrap();
        assert_eq!(state.secrets["robot"].uses.len(), 2);
    }

    #[test]
    fn times_and_names_have_limits() {
        let mut state = state();
        let now = at(1_000_000, 100, "a");
        let all = ["all".to_string()];
        assert!(
            state
                .grant(&all, Level::Free, LONGEST_GRANT + 1, &now)
                .is_err()
        );
        assert!(state.grant(&all, Level::Free, u64::MAX, &now).is_err());
        assert!(state.learn("work", LONGEST_LEARNING + 1, &now).is_err());
        assert!(state.set_level("work", Level::Admin).is_err());
        for name in [
            "",
            "all",
            "../x",
            "a/b",
            "A",
            "1a",
            "a b",
            "a\u{430}",
            &"a".repeat(41),
        ] {
            assert!(check_name(name).is_err(), "{name}");
        }
    }

    #[test]
    fn a_question_is_answered_once_and_never_changes() {
        let mut state = state();
        let now = at(1_000_000, 100, "a");
        let wish = |seconds| Wish::Access {
            areas: vec!["work".into()],
            level: Level::Free,
            seconds,
            reason: "x\n".repeat(500),
        };
        let first = state.ask(wish(60)).unwrap();
        assert_eq!(state.ask(wish(60)).unwrap(), first);
        assert_ne!(state.ask(wish(61)).unwrap(), first);
        let lines = state.answer(first, false, &now).unwrap();
        assert!(
            lines
                .iter()
                .all(|line| line.len() < 300 && !line.contains('\n'))
        );
        assert!(state.answer(first, true, &now).is_err());
        assert_eq!(state.level("work"), Level::Ask);
        assert!(state.ask(wish(60)).unwrap() > first);
    }

    fn robot(plugin: &str, target: &str, change: bool) -> Use {
        Use {
            plugin: plugin.into(),
            settings: Settings::from([("to".into(), target.into())]),
            change,
        }
    }

    #[test]
    fn the_longest_times_and_values_still_work() {
        let mut state = state();
        let now = at(1_000_000, 100, "a");
        assert!(!state.temporary());
        state.learn("home", 14 * 86_400, &now).unwrap();
        assert!(state.temporary());
        state.end("home").unwrap();
        state
            .grant(&["work".into()], Level::Free, 86_400, &now)
            .unwrap();
        assert!(state.temporary());
        assert_eq!(state.status(&now)[1], "work: ask, now free (24h 0min left)");
        let later = at(1_003_541, 200, "a");
        assert_eq!(
            state.status(&later)[1],
            "work: ask, now free (23h 1min left)"
        );
        let mut add = |length| {
            let value = Value::new(vec![b'x'; length]);
            state.add(Caller::Root, "robot", None, value).is_ok()
        };
        assert_eq!(
            [add(0), add(1), add(65_536), add(65_537)],
            [false, true, true, false]
        );
        assert!(check_name(&"a".repeat(40)).is_ok());
        assert!(check_name("a-1_b").is_ok());
        assert!(check_name("-a").is_err());
    }

    #[test]
    fn a_small_correction_of_the_date_ends_nothing() {
        for (date, level) in [(999_880, Level::Free), (999_879, Level::Ask)] {
            let mut state = free(3600);
            state.expire(&at(date, 101, "a"));
            assert_eq!(state.level("work"), level, "{date}");
        }
    }

    #[test]
    fn small_steps_back_add_up() {
        let mut state = free(3600);
        for date in [999_900, 999_800] {
            state.expire(&at(date, 101, "a"));
        }
        assert_eq!(state.level("work"), Level::Ask);
    }

    #[test]
    fn use_cases_and_questions_have_a_highest_number() {
        let mut state = state();
        for number in 0..16 {
            state
                .allow(
                    Caller::Root,
                    "robot",
                    robot("web", &number.to_string(), false),
                )
                .unwrap();
        }
        assert!(
            state
                .allow(Caller::Root, "robot", robot("web", "x", false))
                .is_err()
        );
        let wish = || Wish::Use {
            secret: "robot".into(),
            used: None,
            change: false,
            text: String::new(),
        };
        let numbers: BTreeSet<_> = (0..20).map(|_| state.ask(wish()).unwrap()).collect();
        assert_eq!(numbers.len(), 20);
        assert!(state.ask(wish()).is_err());
        state.forget(1);
        assert_eq!(state.ask(wish()), Ok(21));
    }

    #[test]
    fn a_use_case_is_replaced_and_checked_for_each_action() {
        let mut state = state();
        let read = robot("web", "here", false);
        let change = robot("web", "here", true);
        state.allow(Caller::Root, "robot", read.clone()).unwrap();
        assert_eq!(state.decide("robot", &read, false), Ok(Decision::Ask));
        assert!(state.decide("robot", &read, true).is_err());
        state
            .allow(Caller::Root, "robot", robot("web", "there", false))
            .unwrap();
        state
            .allow(Caller::Root, "robot", robot("ssh", "here", false))
            .unwrap();
        state.allow(Caller::Root, "robot", change.clone()).unwrap();
        assert_eq!(state.uses("robot", "web").unwrap().len(), 2);
        assert_eq!(state.uses("robot", "ssh").unwrap().len(), 1);
        assert!(state.uses("robot", "echo").is_err());
        assert!(state.decide("robot", &read, false).is_err());
        state.set_level("work", Level::Free).unwrap();
        assert_eq!(state.decide("robot", &change, true), Ok(Decision::Yes));
        state.deny("robot").unwrap();
        assert!(state.decide("robot", &change, true).is_err());
        assert!(state.pairs().is_empty());
    }

    #[test]
    fn what_admin_did_ends_with_it_unless_the_operator_did_or_keeps_it() {
        let now = at(1_000_000, 100, "a");
        let mut state = state();
        state
            .allow(Caller::Root, "robot", robot("web", "first", false))
            .unwrap();
        state
            .grant(&["work".into()], Level::Admin, 60, &now)
            .unwrap();
        state
            .allow(Caller::Login, "robot", robot("web", "agent", true))
            .unwrap();
        state
            .allow(Caller::Root, "robot", robot("web", "first", true))
            .unwrap();
        state
            .allow(Caller::Root, "robot", robot("web", "operator", false))
            .unwrap();
        assert!(state.keep("robot").is_err());
        state.expire(&at(1_000_060, 160, "a"));
        let kept = [robot("web", "first", true), robot("web", "operator", false)];
        assert_eq!(state.uses("robot", "web").unwrap(), kept);
        let shown = state.status(&now);
        assert!(shown[1].contains("renew it"));
        assert_eq!(shown[2], "    web change to=first");
        assert_eq!(
            shown[4],
            "    ended with Admin, sudo keyward keep robot brings back:"
        );
        assert_eq!(shown[5], "      web change to=agent");
        state.keep("robot").unwrap();
        assert_eq!(state.uses("robot", "web").unwrap().len(), 3);
        assert!(state.keep("robot").is_err());
        state
            .grant(&["work".into()], Level::Admin, 60, &now)
            .unwrap();
        state.deny("robot").unwrap();
        state.end("work").unwrap();
        assert!(state.uses("robot", "web").is_err());
    }

    #[test]
    fn learning_hands_out_only_what_nobody_decided() {
        let now = at(1_000_000, 100, "a");
        let mut state = state();
        assert!(state.decide_value("robot").is_err());
        state.set_level("work", Level::Free).unwrap();
        assert!(state.decide_value("robot").is_err());
        state.learn("work", 60, &now).unwrap();
        assert_eq!(state.level("work"), Level::Ask);
        assert_eq!(state.decide_value("robot"), Ok(Decision::Yes));
        assert!(state.status(&now)[0].ends_with("learning (0h 1min left)"));
        state.record("robot", "git push").unwrap();
        state.record("robot", "git push").unwrap();
        let plugins = BTreeMap::from([("git".to_string(), "ssh".to_string())]);
        let seen = state.review("work", &plugins).unwrap();
        assert_eq!(seen[1], "robot (open)");
        assert_eq!(seen[2], "  2 x git push");
        assert_eq!(
            seen[3],
            "  proposal: sudo keyward allow robot ssh <where to>"
        );
        state
            .allow(Caller::Root, "robot", robot("ssh", "here", true))
            .unwrap();
        assert!(state.decide_value("robot").is_err());
        assert_eq!(state.review("work", &plugins).unwrap().len(), 3);
        state.hand_out("robot").unwrap();
        assert_eq!(state.decide_value("robot"), Ok(Decision::Ask));
        assert!(state.status(&now)[1].contains("VALUE IS HANDED OUT"));
        for number in 0..300 {
            state.record("robot", &number.to_string()).unwrap();
        }
        assert_eq!(state.review("work", &plugins).unwrap().len(), 202);
    }

    #[test]
    fn a_replaced_value_comes_back_and_a_deleted_one_does_not() {
        let mut state = state();
        assert!(state.restore("robot").is_err());
        let value = |text: &str| Value::new(text.into());
        assert!(state.add(Caller::Login, "robot", None, value("y")).is_err());
        assert!(
            state
                .add(Caller::Root, "robot", Some("home"), value("y"))
                .is_err()
        );
        state
            .add(Caller::Root, "robot", Some("work"), value("y"))
            .unwrap();
        assert_eq!(state.value("robot").unwrap().bytes(), b"y");
        state.restore("robot").unwrap();
        assert_eq!(state.value("robot").unwrap().bytes(), b"x");
        assert_eq!(state.area_of("robot"), Some("work"));
        state.remove("robot").unwrap();
        assert!(state.value("robot").is_err());
        assert!(state.remove("robot").is_err());
    }

    #[test]
    fn a_question_shows_the_target_of_the_keeper_first() {
        let request = |change, used| Request {
            number: 7,
            wish: Wish::Use {
                secret: "robot".into(),
                used,
                change,
                text: "GET /\u{202e}\u{1b}[2J".into(),
            },
            answer: None,
            asked: 0,
        };
        let long = robot("web", &"x".repeat(81), true);
        assert_eq!(
            request(true, Some(long)).lines(),
            [
                format!(
                    "question 7: use robot once, changes, allowed for: web change to={}...",
                    "x".repeat(80)
                ),
                "  the request: GET /??[2J".into()
            ]
        );
        assert!(
            request(false, None).lines()[0]
                .ends_with("reads, allowed for: HAND OUT THE VALUE ITSELF")
        );
        assert_eq!(clean(&"x".repeat(200)), "x".repeat(200));
        assert_eq!(clean(&"x".repeat(201)), "x".repeat(200) + "...");
        assert_eq!(clean("sch\u{f6}n"), "sch\u{f6}n");
    }

    #[test]
    fn an_agent_cannot_push_the_value_of_the_operator_out() {
        let now = at(1_000_000, 100, "a");
        let mut state = state();
        let value = |text: &str| Value::new(text.into());
        state
            .grant(&["work".into()], Level::Admin, 60, &now)
            .unwrap();
        for text in ["one", "two", "three"] {
            state
                .add(Caller::Login, "robot", None, value(text))
                .unwrap();
        }
        state.end("work").unwrap();
        state.restore("robot").unwrap();
        assert_eq!(state.value("robot").unwrap().bytes(), b"x");
        // The same once more, after the operator went back.
        state
            .grant(&["work".into()], Level::Admin, 60, &now)
            .unwrap();
        state
            .add(Caller::Login, "robot", None, value("four"))
            .unwrap();
        state
            .add(Caller::Login, "robot", None, value("five"))
            .unwrap();
        state.restore("robot").unwrap();
        assert_eq!(state.value("robot").unwrap().bytes(), b"x");
        // Only a value that the operator set himself is one that nobody else knows.
        state
            .add(Caller::Login, "robot", None, value("six"))
            .unwrap();
        assert!(state.status(&now)[1].contains("renew it"));
        state
            .add(Caller::Root, "robot", None, value("seven"))
            .unwrap();
        assert!(!state.status(&now)[1].contains("renew it"));
        state
            .add(Caller::Login, "robot", None, value("eight"))
            .unwrap();
        state.restore("robot").unwrap();
        assert_eq!(state.value("robot").unwrap().bytes(), b"seven");
        // An own password of the agent has a previous value too.
        state
            .add(Caller::Login, "own", Some("work"), value("a"))
            .unwrap();
        assert!(state.status(&now)[1].contains("own renew it"));
        state.add(Caller::Login, "own", None, value("b")).unwrap();
        state.restore("own").unwrap();
        assert_eq!(state.value("own").unwrap().bytes(), b"a");
    }

    #[test]
    fn an_agent_cannot_bring_back_what_the_operator_denied() {
        let now = at(1_000_000, 100, "a");
        let mut state = state();
        let used = || robot("web", "here", false);
        state
            .add(
                Caller::Root,
                "fresh",
                Some("work"),
                Value::new(b"y".to_vec()),
            )
            .unwrap();
        assert!(!state.status(&now)[2].contains("renew it"));
        state.allow(Caller::Root, "robot", used()).unwrap();
        state.deny("robot").unwrap();
        state
            .grant(&["work".into()], Level::Admin, 60, &now)
            .unwrap();
        assert!(state.allow(Caller::Login, "robot", used()).is_err());
        state.allow(Caller::Login, "fresh", used()).unwrap();
        state.allow(Caller::Root, "robot", used()).unwrap();
    }

    #[test]
    fn questions_for_access_leave_room_for_uses() {
        let mut state = state();
        let access = |seconds| Wish::Access {
            areas: vec!["work".into()],
            level: Level::Free,
            seconds,
            reason: String::new(),
        };
        let wish = || Wish::Use {
            secret: "robot".into(),
            used: None,
            change: false,
            text: String::new(),
        };
        for seconds in 1..=5 {
            state.ask(access(seconds)).unwrap();
        }
        assert!(state.ask(access(6)).is_err());
        assert_eq!(state.ask(access(5)), Ok(5));
        for number in 6..=20 {
            assert_eq!(state.ask(wish()), Ok(number));
        }
        assert!(state.ask(wish()).is_err());
        state.forget(3);
        assert_eq!(state.answered(4), None);
        assert!(state.answer(4, false, &at(1_000_000, 100, "a")).is_ok());
        assert!(state.answer(3, false, &at(1_000_000, 100, "a")).is_err());
        assert!(state.ask(access(86_401)).is_err());
        assert!(
            state
                .ask(Wish::Access {
                    areas: vec!["work".into()],
                    level: Level::Ask,
                    seconds: 5,
                    reason: String::new()
                })
                .is_err()
        );
    }

    #[test]
    fn a_question_for_access_ends_after_a_day() {
        let access = || Wish::Access {
            areas: vec!["work".into()],
            level: Level::Free,
            seconds: 60,
            reason: String::new(),
        };
        let used = Wish::Use {
            secret: "robot".into(),
            used: None,
            change: false,
            text: String::new(),
        };
        for (date, open) in [
            (1_086_399, true),
            (1_086_400, false),
            (999_880, true),
            (999_879, false),
        ] {
            let mut state = state();
            let number = state.ask(access()).unwrap();
            let waiting = state.ask(used.clone()).unwrap();
            state.expire(&at(1_000_010, 110, "a"));
            // The same question again does not make it younger.
            assert_eq!(state.ask(access()), Ok(number));
            state.date = 1_000_000;
            let now = at(date, 120, "a");
            state.expire(&now);
            assert_eq!(state.answer(number, true, &now).is_ok(), open, "{date}");
            assert!(state.answer(waiting, true, &now).is_ok(), "{date}");
        }
    }

    #[test]
    fn keep_works_while_the_area_is_only_free() {
        let now = at(1_000_000, 100, "a");
        let mut state = state();
        state
            .grant(&["work".into()], Level::Admin, 60, &now)
            .unwrap();
        state
            .allow(Caller::Login, "robot", robot("web", "there", false))
            .unwrap();
        state.end("work").unwrap();
        state
            .grant(&["work".into()], Level::Free, 60, &now)
            .unwrap();
        state.keep("robot").unwrap();
        assert_eq!(state.uses("robot", "web").unwrap().len(), 1);
    }
}
