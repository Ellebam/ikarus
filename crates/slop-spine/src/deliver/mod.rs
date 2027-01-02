use slop_core::{Command, On};

pub const COMMANDS: &[Command] = &[Command {
    path: &["deliver"],
    help: "Use --check for readiness across all members. Push the current member with --push-only or supply --title and --body-file for a PR.",
    on: On::Any,
    flags: &[
        crate::CWD,
        ("push-only", 0, "Push the branch without a pull request"),
        (
            "check",
            0,
            "Check whether everything is ready and send nothing",
        ),
        ("tag", 1, "Tag at this commit to push too, with --push-only"),
        ("title", 1, "Title of the pull request"),
        ("body-file", 1, "File with the text of the pull request"),
    ],
}];
use crate::{
    Result, arg, candidate,
    lock::Session,
    read_text,
    receipt::{Record, carry},
    review, ship,
};
use regex::Regex;
use serde_json::{Value, json};
use slop_core::api::names::{NAMES, known, second};
use std::{path::Path, sync::LazyLock};

static PRERELEASE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^v?[0-9]+\.[0-9]+\.[0-9]+-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*$").unwrap()
});
pub(crate) mod github;
mod release;
use review::members::Group;

fn records(s: &Session, id: &str, base: &str, head: &str) -> Result<Value> {
    let mut tests = json!({});
    for (kind, required) in [
        ("gate", true),
        ("bench", s.settings.profile.performance == "high"),
        ("tester", s.settings.profile.stability == "high"),
        (
            "recheck",
            s.settings.profile.stability == "high" && s.dir.join("needs-recheck.json").exists(),
        ),
    ] {
        if kind != "gate"
            && s.dir
                .join(format!("{kind}.json"))
                .symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        {
            if required {
                return Err(format!("{kind} not run: missing {kind}.json"));
            }
            tests[kind] = json!("not run");
            continue;
        }
        let found = match kind {
            "gate" => carry::gate(s, id, base, head),
            _ => Record::require(s, kind, id).map(|()| "passed".into()),
        };
        let found = found.map_err(|e| match kind {
            "tester"|"recheck" => format!("{e}, check ikarus spine explain for registered Runs and use ikarus spine receipt {kind} --run RUN"),
            _ => format!("{e}, run ikarus spine {kind}"),
        })?;
        tests[kind] = json!(found);
    }
    Ok(tests)
}

// The worker keeps findings in its existing notes. Never echo their contents.
fn security(s: &Session) -> Result<()> {
    use rustix::fs::OFlags;
    use std::{io::Read, os::unix::fs::OpenOptionsExt};
    let path = s.repo().join(format!("{}-NOTES.md", s.launch.task));
    let file = std::fs::File::options()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY).bits() as i32)
        .open(path);
    let error = "cannot check security findings in task notes";
    let file = match file {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Ok(file) if file.metadata().is_ok_and(|m| m.is_file()) => file,
        _ => return Err(error.into()),
    };
    let mut notes = String::new();
    const LIMIT: u64 = 1024 * 1024;
    if file
        .take(LIMIT + 1)
        .read_to_string(&mut notes)
        .map_err(|_| error)? as u64
        > LIMIT
    {
        return Err(error.into());
    }
    let open = Regex::new(r"(?im)^\s*(?:[-*+]\s+)?\*\*Security Lens:\*\* open must-fix").unwrap();
    if open.is_match(&notes) {
        return Err(
            "open security must-fix in task notes, recheck that finding after repair".into(),
        );
    }
    Ok(())
}

/// Where the current member goes, as `ship::target` answers it, and the records of all members.
type Checked = (ship::Place, Vec<Value>);

fn check(group: &Group, heads: &[String], dry: bool) -> Result<Checked> {
    security(&group.primary)?;
    let mut tests = Vec::new();
    let mut selected = None;
    for (index, s) in group.primary.members().enumerate() {
        let head = &heads[index];
        let inspect = || {
            let target = ship::target(s, head)?;
            let c = candidate::at(s, head).or_else(|_| candidate::verify(s, head))?;
            if c.tree != s.git(&["rev-parse", &format!("{head}^{{tree}}")])? {
                return Err("commit the frozen tree first".to_owned());
            }
            Ok((target, c.id))
        };
        let (place, id) = inspect().map_err(|e| format!("{}: {e}", s.label()))?;
        let results =
            records(s, &id, &place.base, head).map_err(|e| format!("{}: {e}", s.label()))?;
        if index == group.current {
            selected = Some(place);
        }
        tests.push(json!({"workspace":s.label(),"tests":results}));
        if dry || !group.primary.companions.is_empty() {
            ship::workspace(s).map_err(|e| format!("{}: {e}", s.label()))?;
        }
    }
    Ok((selected.ok_or("missing delivery member")?, tests))
}
/// The rules of a session from before the second name can hold back the first one alone, see `known`.
fn named(s: &Session) -> Result<()> {
    if !second() || known(Some(s.repo())) {
        return Ok(());
    }
    let [first, name] = NAMES;
    Err(format!(
        "the rules of this session do not know {name}, use {first} deliver"
    ))
}

pub(crate) fn run(group: &Group, args: &clap::ArgMatches, ask: review::Ask) -> Result<Value> {
    let s = group
        .primary
        .members()
        .nth(group.current)
        .ok_or("missing delivery member")?;
    named(s)?;
    let dry = args.get_flag("check");
    let only = args.get_flag("push-only");
    let tag = arg(args, "tag");
    let title = arg(args, "title");
    let body = arg(args, "body-file");
    if dry && (only || title.is_some() || body.is_some() || tag.is_some()) {
        return Err("use --check without push, tag or PR flags".into());
    }
    if only && (title.is_some() || body.is_some())
        || !dry && !only && (tag.is_some() || title.is_none() || body.is_none())
    {
        return Err("PR requires --title and --body-file, tags require --push-only".into());
    }
    // A repeat check before a second write must see the same commits in every workspace.
    let heads = group
        .primary
        .members()
        .map(|member| member.git(&["rev-parse", "HEAD"]))
        .collect::<Result<Vec<_>>>()?;
    let sha = heads[group.current].as_str();
    let _proof = group
        .primary
        .members()
        .map(crate::receipt::proof_guard)
        .collect::<Result<Vec<_>>>()?;
    let checked = check(group, &heads, dry)?;
    let (
        ship::Place {
            branch,
            base,
            ancestor,
        },
        tests,
    ) = &checked;
    let release = release::find(s, sha, branch, ancestor)?;
    if release.is_some() && tag.is_some() {
        return Err("no tag together with a release of Orca".into());
    }
    // Stage timing tells us whether a review ran since freeze, never its verdict.
    let reviewed = group
        .primary
        .load::<Vec<crate::stage::Stage>>("stages.json")
        .is_ok_and(|stages| {
            stages
                .iter()
                .rev()
                .take_while(|stage| stage.name != "proof")
                .any(|stage| {
                    matches!(
                        stage.name.as_str(),
                        "support_review" | "security_review" | "end_review"
                    )
                })
        });
    let review = if reviewed {
        "advisory review ran"
    } else {
        "not recorded"
    };
    let mut result = json!({"sha":sha, "branch":branch, "workspaces":tests, "review":review});
    if let Some((id, _)) = &release {
        result["orca_releases"] = json!(id);
    }
    if dry {
        result["ready"] = json!(true);
        result["members"] = json!(group.primary.companions.len() + 1);
        result["next"] = json!(
            "In each ready workspace run ikarus deliver --push-only or ikarus deliver --title TITLE --body-file FILE"
        );
        return Ok(result);
    }
    let pr = if let (Some(t), Some(b)) = (title, body) {
        let body = read_text(Path::new(b))?;
        let pr = github::Request::new(s, branch, base, t, &body)?;
        pr.current(s, sha)?;
        Some(pr)
    } else {
        None
    };
    let mut tag_push = None;
    if let Some(t) = tag {
        if !PRERELEASE.is_match(t) {
            return Err("only prerelease tags allowed".into());
        }
        let name = format!("refs/tags/{t}");
        let local = s.git(&["rev-parse", "--verify", "--end-of-options", &name])?;
        if s.git(&[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{local}^{{commit}}"),
        ])? != sha
        {
            return Err("tag not at HEAD".into());
        }
        match ship::remote(s, &name)? {
            Some(old) if old != local => return Err("remote tag differs".into()),
            None => tag_push = Some((local, name)),
            _ => (),
        }
    }
    let name = format!("refs/heads/{branch}");
    let pushed = release.is_some() || ship::remote(s, &name)?.as_deref() != Some(sha);
    if pushed {
        let second = release
            .iter()
            .map(|(id, name)| (id.as_str(), name.as_str()));
        let refs: Vec<_> = [(sha, name.as_str())].into_iter().chain(second).collect();
        ship::push(s, &refs)?;
    }
    result["pushed"] = json!(pushed);
    if let Some(t) = tag {
        result["tag"] = json!(t);
        result["tag_pushed"] = json!(tag_push.is_some());
        if let Some((local, r)) = tag_push {
            if check(group, &heads, false)? != checked {
                return Err("target changed".into());
            }
            ship::push(s, &[(&local, &r)])?;
        }
    }
    if let Some(pr) = pr {
        if check(group, &heads, false)? != checked {
            return Err("target changed".into());
        }
        pr.write(s, sha, &mut result)?;
    }
    crate::stage::mark(s, "deliver", 0, "operator")?;
    if review::used_up(&group.primary)
        && let Err(e) = ask(group.primary.repo(), None, None)
    {
        result["one_more_review"] = json!(format!(
            "the board did not take the open review question back: {e}"
        ));
    }
    Ok(result)
}
