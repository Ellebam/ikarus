use slop_core::{Command, On, api::planets};

pub(crate) const WORKSPACE_EXISTS: &str =
    "workspace exists, inspect it, then continue it with --confirm or --redispatch";
pub(crate) const NO_SAVED_TOOL: &str = "workspace has no saved tool, pass --tool";
/// The documented worker tool when neither `--tool` nor a saved workspace names one.
pub(crate) const DEFAULT_TOOL: &str = "claude";

pub const COMMANDS: &[Command] = &[Command {
    path: &["launch"],
    help: "Start or recover a session",
    on: On::Any,
    flags: &[
        (
            "directory",
            0,
            "Start in a folder of its own without a repository",
        ),
        (
            "tool",
            1,
            "Agent tool, `claude`, `codex`, `agy` or `opencode`",
        ),
        ("model", 1, "Model of the worker"),
        ("kind", 1, "Kind of work, which picks the model"),
        (
            "tier",
            2,
            "Tier `default` or `light` for this start, with the reason",
        ),
        (
            "profile",
            1,
            "Named set of models and checks from the settings",
        ),
        (
            "set",
            1,
            "Change one setting of the profile as `key=value`, repeatable",
        ),
        ("issue", 1, "GitHub issue whose text is the order"),
        (
            "issue-id",
            1,
            "GitHub issue that belongs to the order from standard input",
        ),
        ("weekly-update", 0, "Start the weekly update of the project"),
        (
            "weekly-housekeeping",
            0,
            "Start the weekly clean-up of the project",
        ),
        (
            "repository",
            1,
            "Main checkout of a further repository, repeatable",
        ),
        (
            "push-branch",
            2,
            "Main checkout and the remote branch that it ships to",
        ),
        (
            "managed-by",
            1,
            "Bot that manages the worker, as `bot:<name>`",
        ),
        (
            "proof-for",
            1,
            "Live session that this throwaway session tests for",
        ),
        ("host", 1, "Start on this paired computer"),
        (
            "remote-binary",
            1,
            "Program to use on the paired computer for this start",
        ),
        (
            "redispatch",
            0,
            "Restart the worker in its workspace with a new conversation",
        ),
        (
            "take-over",
            0,
            "Move a worker whose manager is gone to the calling bot",
        ),
        (
            "repin",
            0,
            "Operator-ordered re-pin of the workspace tool, model, effort, support, end reviewer and gate on --redispatch",
        ),
        (
            "allow-shipping",
            0,
            "Let this session ship although its planet denies it, on the operator's order",
        ),
        (
            "upgrade",
            0,
            "Move the workspace to the installed version on --redispatch",
        ),
        (
            "reload",
            0,
            "Write the current rules and skills into the running session",
        ),
        ("confirm", 0, "Check a start again that was not confirmed"),
        (
            "confirm-timeout",
            1,
            "Seconds to wait for the confirmation, 1 to 3600",
        ),
        ("abandon", 0, "Stop the worker and give its issue back"),
        (
            "handoff",
            1,
            "Saved handoff in the workspace, needed by --abandon",
        ),
        ("note", 1, "Note whose text is the order"),
        ("resume", 1, "Claude session to continue on --redispatch"),
        ("preflight", 0, "Check everything and start nothing"),
    ],
}];
pub mod watch;
use crate::slots::SLOT;

use crate::{api::ResultData, plots};
use clap::ArgMatches;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub repo: Option<String>,
    pub plot: String,
    pub name: String,
    pub slot: bool,
    pub(crate) flags: BTreeMap<String, Vec<String>>,
    pub native: Vec<String>,
}

impl Options {
    pub fn has(&self, key: &str) -> bool {
        self.flags.contains_key(key)
    }
    pub fn all(&self, key: &str) -> &[String] {
        self.flags.get(key).map(Vec::as_slice).unwrap_or_default()
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.all(key).first().map(String::as_str)
    }
    pub fn tool(&self) -> &str {
        self.get("tool").unwrap_or(DEFAULT_TOOL)
    }
    pub(crate) fn reuse(&self) -> bool {
        ["redispatch", "confirm", "reload", "abandon"]
            .iter()
            .any(|k| self.has(k))
    }

    fn parse(args: &[&str], m: &ArgMatches, slot: bool) -> Result<Self, String> {
        let (repo, plot, name) = match args {
            [repo, plot, name] => (Some((*repo).into()), *plot, *name),
            [plot, name] => (None, *plot, *name),
            _ => return Err("expected [repo] planet name".into()),
        };
        let mut flags = BTreeMap::new();
        for &(key, n, _) in COMMANDS[0].flags.iter().chain(slot.then_some(&SLOT)) {
            if n == 0 {
                if m.get_flag(key) {
                    flags.insert(key.into(), vec![]);
                }
            } else if let Some(values) = m.get_many::<String>(key) {
                flags.insert(key.into(), values.cloned().collect());
            }
        }
        let native = m
            .get_many::<String>("native")
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        let opts = Self {
            repo,
            plot: plot.into(),
            name: name.into(),
            slot,
            flags,
            native,
        };
        opts.validate()?;
        // This stops a wrong name before anything is read. The launch then asks for the one spelling of the declaration. Another computer checks with its own planet files.
        let names = planets::installed().unwrap_or_default();
        let shown = planets::spelling(plot, names.get(plot).map(String::as_str));
        if !opts.reuse()
            && !opts.has("host")
            && ![plot, &shown]
                .iter()
                .any(|s| name.starts_with(&format!("{s}-")))
        {
            return Err("session name must begin with the planet and a dash".into());
        }
        Ok(opts)
    }
    pub fn validate(&self) -> Result<(), String> {
        for (key, values) in &self.flags {
            let n = COMMANDS[0]
                .flags
                .iter()
                .chain(self.slot.then_some(&SLOT))
                .find(|(k, ..)| *k == key)
                .ok_or("unknown launch option")?
                .1;
            if (n == 0 && !values.is_empty())
                || (n > 0
                    && (values.is_empty()
                        || values.len() % n != 0
                        || (values.len() != n
                            && !matches!(key.as_str(), "set" | "repository" | "push-branch"))))
                || values
                    .iter()
                    .any(|v| v.is_empty() || v.chars().any(char::is_control))
            {
                return Err(format!("invalid or repeated --{key}"));
            }
        }
        if !plots::name(&self.plot) || !plots::name(&self.name) || self.name.len() > 64 {
            return Err("session name needs up to 64 lowercase letters, digits and hyphens".into());
        }
        if self.has("upgrade") && !self.has("redispatch") {
            return Err("--upgrade requires --redispatch".into());
        }
        if self.has("repin") && !self.has("redispatch") {
            return Err("--repin requires --redispatch".into());
        }
        if self.has("allow-shipping") && !self.has("redispatch") {
            return Err("--allow-shipping requires --redispatch".into());
        }
        if self.has("directory")
            && (self.repo.is_some()
                || self.slot
                || self.has("repository")
                || self.has("push-branch"))
        {
            return Err("--directory excludes repository and slot options".into());
        }
        let count = |keys: &[&str]| keys.iter().filter(|k| self.has(k)).count();
        if self.has("take-over")
            && (count(&["redispatch", "managed-by"]) != 2
                || count(&["host", "repin", "upgrade", "resume"]) != 0
                || count(&["allow-shipping", "push-branch"]) != 0)
        {
            return Err("--take-over needs --redispatch and --managed-by on the worker's own host and no other change".into());
        }
        // A reuse without --tool runs the saved tool. `recovery::restore` sets it and validates again.
        let tool_known = self.has("tool") || !self.reuse();
        if count(&["issue", "issue-id", "note"]) > 1 {
            return Err("choose one kickoff source".into());
        }
        if let Some(issue) = self.get("issue-id").or(self.get("issue")) {
            crate::claims::number(issue)?;
        }
        if self.has("proof-for") {
            let excluded = [
                "issue",
                "issue-id",
                "repository",
                "push-branch",
                "redispatch",
                "abandon",
                "confirm",
                "reload",
                "managed-by",
            ];
            let mut found = excluded.iter().find(|k| self.has(k)).map(|k| k.to_string());
            if !matches!(self.tool(), "codex" | "claude") {
                found = found.or(Some(format!("tool {}", self.tool())));
            }
            if let Some(option) = found {
                return Err(format!(
                    "--proof-for excludes --{option}. Start a new Claude or Codex session without a claim, group or manager"
                ));
            }
        }
        // SSH runs the selected executable through a shell on the paired host.
        if let Some(path) = self.get("remote-binary")
            && (!self.has("host")
                || !path.starts_with('/')
                || !path.ends_with("/slop")
                || path.len() > 4096
                || path[1..].split('/').any(|p| matches!(p, "" | "." | ".."))
                || !path
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"/_-.".contains(&c)))
        {
            return Err("invalid --remote-binary path or missing --host".into());
        }
        if count(&["abandon", "redispatch", "reload", "confirm"]) > 1
            || self.has("abandon") != self.has("handoff")
            || self.has("resume")
                && (!self.has("redispatch")
                    || self.has("repin")
                    || tool_known && self.tool() != "claude"
                    || self.has("issue")
                    || self.has("note"))
        {
            return Err("invalid recovery options".into());
        }
        if self.has("confirm") && self.has("push-branch") {
            return Err("--confirm only reads the receipt. Change the shipping branch with --redispatch --push-branch".into());
        }
        let weekly = count(&["weekly-update", "weekly-housekeeping"]);
        if weekly > 1
            || (weekly == 1
                && (self.tool() != "claude"
                    || count(&["proof-for", "redispatch", "abandon", "directory"]) != 0))
        {
            return Err("weekly roles require one new Claude repository worker".into());
        }
        if !supported(self.tool()) {
            return Err("unsupported tool".into());
        }
        if self.tool() == "opencode" && (self.has("kind") || self.has("tier")) {
            return Err("OpenCode worker does not support kind, tier or proof sessions".into());
        }
        if self.has("model") && (self.has("tier") || self.has("kind"))
            || self
                .get("model")
                .is_some_and(|v| v.starts_with('-') || v.trim().is_empty())
        {
            return Err("invalid model selection".into());
        }
        if self
            .get("tier")
            .is_some_and(|v| !matches!(v, "default" | "light"))
        {
            return Err("expected default or light tier".into());
        }
        if let [_, reason] = self.all("tier") {
            let reason = reason.trim();
            if !models::printable(reason) || reason.starts_with('-') || reason.chars().count() > 200
            {
                return Err("--tier needs one printable reason of at most 200 characters".into());
            }
        }
        if self.has("redispatch")
            && !self.has("repin")
            && (self.has("kind") || self.get("tier") == Some("light"))
        {
            return Err("redispatch only supports --tier default <reason>".into());
        }
        self.wait()?;
        if tool_known {
            self.native_effort()?;
        }
        Ok(())
    }
    pub fn user_wait(&self) -> bool {
        self.tool() == "claude"
            || self.tool() == "codex"
                && self
                    .native
                    .iter()
                    .any(|a| a.starts_with("approvals_reviewer="))
    }
    pub fn wait(&self) -> Result<u64, String> {
        let env = std::env::var("SLOPMEISTER_LAUNCH_WAIT_SECONDS").ok();
        self.get("confirm-timeout")
            .or(env.as_deref().filter(|v| !v.is_empty()))
            .unwrap_or("60")
            .parse::<u64>()
            .ok()
            .filter(|s| (1..=3600).contains(s))
            .ok_or_else(|| "confirmation wait must be 1 to 3600 seconds".into())
    }
    fn profile(&self, light_allowed: bool) -> Result<slop_spine::profile::Resolved, String> {
        use slop_spine::profile::{Request, load};
        let mut request = Request::new(&self.plot);
        request.kind = self.get("kind").unwrap_or("planning");
        request.profile = self.get("profile");
        request.worker = self.tool();
        let mut sets = String::new();
        for item in self.all("set") {
            let (k, v) = item.split_once('=').ok_or("expected --set key=value")?;
            if !k.split('.').all(|s| plots::name(&s.replace('_', "-"))) || v.is_empty() {
                return Err("invalid setting".into());
            }
            let value = if matches!(v, "true" | "false") || v.parse::<u8>().is_ok() {
                v.to_string()
            } else {
                format!("{v:?}")
            };
            sets.push_str(&format!("{k}={value}\n"));
        }
        let default_only = !light_allowed
            || self.tool() == "agy"
            || self.has("proof-for")
            || self.has("weekly-update")
            || self.has("weekly-housekeeping")
            || matches!(self.get("kind"), Some("review" | "testing"));
        if default_only && self.get("tier") == Some("light") {
            return Err("light tier unavailable".into());
        }
        if default_only && matches!(request.kind, "routine" | "mechanical" | "retrieval") {
            request.kind = "planning";
        }
        if let Some(tier) = self.get("tier") {
            sets.push_str(&format!("worker.tier={tier:?}\n"));
        }
        if self.tool() == "opencode"
            && let Some(model) = self.get("model")
        {
            sets.push_str(&format!("worker.model={model:?}\n"));
        }
        request.order = toml::from_str(&sets).map_err(|_| "invalid or duplicate setting")?;
        let mut resolved = load(request)?;
        let worker = resolved
            .roles
            .get_mut("worker")
            .ok_or("missing worker role")?;
        if default_only && self.has("kind") && worker.tier == "light" {
            return Err("light tier unavailable".into());
        }
        if worker.tool != self.tool() {
            return Err("profile and client disagree".into());
        }
        if let Some(model) = self.get("model") {
            worker.model = model.into();
        }
        Ok(resolved)
    }
}

pub(crate) fn supported(tool: &str) -> bool {
    matches!(tool, "codex" | "claude" | "agy" | "opencode")
}

pub(crate) mod input;
pub(crate) mod live;
mod models;
mod recovery;
pub(crate) use recovery::timestamp_utc;
mod session;
pub(crate) mod sheet;
pub(crate) mod tier;
pub(crate) use session::{execute, prepare};
pub(crate) fn run(
    args: &[&str],
    m: &ArgMatches,
    slot: bool,
    render: crate::api::Renderer,
) -> ResultData {
    let opts = Options::parse(args, m, slot).map_err(|e| (2, e))?;
    let report = !m.get_flag("json") && !opts.has("preflight") && !opts.has("reload");
    let (code, value) = if opts.has("host") {
        crate::remote::launch(opts)?
    } else {
        (
            0,
            execute(&opts, render, None, None, &mut None).map_err(|e| (1, e))?,
        )
    };
    if report && code == 0 && value["confirmed"] == true {
        return Ok((0, format!("plot-session: delivered {value}").into()));
    }
    Ok((code, value))
}
pub mod pin;
#[cfg(test)]
mod tests;
