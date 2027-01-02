use super::Record;
use crate::{
    Result, candidate,
    gate::{sanitize, selected},
    lock::Session,
    ship,
};
use std::path::Path;

/// A failed local gate cannot be overridden by another worktree.
pub(crate) fn gate(s: &Session, id: &str, base: &str, head: &str) -> Result<String> {
    let missing = s
        .dir
        .join("gate.json")
        .symlink_metadata()
        .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    if missing {
        return joined(s, base, head).ok_or_else(|| "gate not run: missing gate.json".into());
    }
    let r: Record = s.load("gate.json")?;
    if r.candidate == id {
        r.check(s, "gate", id)?;
        return Ok("passed".into());
    }
    let foreign = |why: String| format!("foreign gate record, {why}");
    if r.owner != s.binding() || r.run != s.launch.run {
        return Err(foreign(
            "it belongs to another session, folder or profile".into(),
        ));
    }
    r.check(s, "gate", &r.candidate)?;
    match merges(s, Tested::Local(&r), base, head) {
        Ok(()) => Ok(format!("passed before the merge of {base}")),
        Err(why) => joined(s, base, head).ok_or_else(|| foreign(why)),
    }
}

/// Check the receipt where it was written. A copy would lose its session binding.
fn joined(s: &Session, base: &str, head: &str) -> Option<String> {
    let tree = s.git(&["rev-parse", &format!("{head}^{{tree}}")]).ok()?;
    let common = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let root = s.git(&common).ok()?;
    let gate = selected(&s.settings).ok()?;
    let list = s.git(&["worktree", "list", "--porcelain", "-z"]).ok()?;
    list.split("\0\0").find_map(|entry| {
        let mut lines = entry.split('\0');
        let path = Path::new(lines.next()?.strip_prefix("worktree ")?);
        let commit = lines.next()?.strip_prefix("HEAD ")?;
        if path == s.repo()
            || !candidate::oid(commit)
            || s.git(&["rev-parse", &format!("{commit}^{{tree}}")]).ok()? != tree
            || ship::git(path, &common).ok()? != root
        {
            return None;
        }
        let peer = Session::related(path, "spine.guard").ok()?;
        if peer.launch.environment != s.launch.environment
            || peer.launch.allocation != s.launch.allocation
            || selected(&peer.settings).ok()? != gate
            || !peer
                .git(&[
                    "status",
                    "--porcelain",
                    "--untracked-files=normal",
                    "--ignore-submodules=none",
                ])
                .ok()?
                .is_empty()
        {
            return None;
        }
        let record: Record = peer.load("gate.json").ok()?;
        let c = candidate::at(&peer, commit)
            .or_else(|_| candidate::verify(&peer, commit))
            .ok()?;
        record.check(&peer, "gate", &c.id).ok()?;
        if record.depth != gate.1
            || c.tree != tree
            || peer.git(&["rev-parse", "HEAD"]).ok()? != commit
        {
            return None;
        }
        ship::workspace(&peer).ok()?;
        // History checks ran at the frozen base, even if the files were committed later.
        if !ancestor(s, head, &c.base) {
            merges(s, Tested::Joined(&c.base), base, head).ok()?;
        }
        Some("passed in a linked worktree with the same tree".into())
    })
}

pub(crate) fn paths(s: &Session, from: &str, to: &str) -> Result<Vec<String>> {
    // Without rename detection a renamed file counts under both names.
    let args = "diff-tree -r -z --no-renames --ignore-submodules=none --name-only";
    let args: Vec<_> = args.split(' ').chain([from, to]).collect();
    let list = s.git(&args)?;
    Ok(list.split_terminator('\0').map(Into::into).collect())
}

enum Tested<'a> {
    Local(&'a Record),
    Joined(&'a str),
}

fn ancestor(s: &Session, head: &str, tested: &str) -> bool {
    s.git(&["merge-base", "--is-ancestor", head, tested])
        .is_ok()
}

fn merges(s: &Session, proof: Tested<'_>, base: &str, head: &str) -> Result<()> {
    let live = ship::remote(s, &format!("refs/heads/{base}"))?.ok_or("missing default branch")?;
    let name = format!("refs/remotes/origin/{base}^{{commit}}");
    let fetched = s
        .git(&["rev-parse", "--verify", "-q", &name])
        .map_err(|_| format!("origin/{base} is not fetched"))?;
    let mut newest = Some(fetched);
    let mut at = head.to_owned();
    let final_tree = s.git(&["rev-parse", &format!("{head}^{{tree}}")])?;
    let mut overlap = None;
    loop {
        if let Tested::Joined(commit) = proof
            && ancestor(s, &at, commit)
        {
            return Ok(());
        }
        let tree = s.git(&["rev-parse", &format!("{at}^{{tree}}")])?;
        let line = s.git(&["rev-list", "--parents", "-1", &at])?;
        let parents: Vec<_> = line.split(' ').skip(1).collect();
        // The record names its version by a digest, so a commit proves by itself that it is the tested one.
        // A version that was frozen before its commit names the parent.
        let tested = |start: &str| matches!(proof, Tested::Local(r) if candidate::id(&r.owner, start, &tree) == r.candidate);
        if tested(&at) || matches!(parents[..], [parent] if tested(parent)) {
            return match (newest, overlap) {
                (Some(_), _) => Err(format!("no merge of {base} came after the tested version")),
                (None, Some(why)) if tree != final_tree => Err(why),
                _ => Ok(()),
            };
        }
        let commit = &at[..12];
        let [ours, theirs] = parents[..] else {
            return Err(format!(
                "{commit} is no merge of {base} and came after the tested version, or the branch was rewritten"
            ));
        };
        if newest.take().is_some_and(|id| id != theirs) {
            return Err(format!(
                "{commit} does not merge the newest fetched origin/{base}"
            ));
        }
        let why = |e: String| format!("merge {commit}: {e}");
        let shared = clean(s, base, &live, ours, theirs, &tree).map_err(why)?;
        // Even a later disjoint merge must not extend an exception for an identical tree.
        overlap = overlap.or_else(|| shared.map(why));
        at = ours.into();
    }
}

fn clean(
    s: &Session,
    base: &str,
    live: &str,
    ours: &str,
    theirs: &str,
    tree: &str,
) -> Result<Option<String>> {
    let fork = s.git(&["merge-base", "--all", ours, theirs])?;
    if !candidate::oid(&fork) {
        return Err("its two sides have more than one common start".into());
    }
    let line = s.git(&["rev-list", "--first-parent", live, &format!("^{fork}")])?;
    if !line.lines().any(|id| id == theirs) {
        return Err(format!("it brings in a commit that is not on {base}"));
    }
    let own = paths(s, &fork, ours)?;
    let shared = paths(s, &fork, theirs)?
        .into_iter()
        .find(|p| own.contains(p))
        .map(|path| format!("{base} and the branch both changed {}", sanitize(&path)));
    // Settings can let Git move a new file into a renamed folder, or leave it behind, without a word.
    // That is a conflict here.
    let set = "-c merge.renames=true -c merge.directoryRenames=conflict merge-tree --write-tree";
    let args: Vec<_> = set.split(' ').chain([ours, theirs]).collect();
    let made = s.git(&args).map_err(|_| {
        shared
            .clone()
            .unwrap_or_else(|| "Git cannot make it without a conflict".into())
    })?;
    if made != tree {
        return Err("it holds a change that Git does not make by itself".into());
    }
    Ok(shared)
}
