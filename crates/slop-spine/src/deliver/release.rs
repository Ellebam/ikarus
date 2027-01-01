//! The commit with an untouched release of Orca, which has its own branch beside the folder on `main`.
//! docs/orca-import.md describes both. No other delivery sends a second branch.
use crate::{Result, candidate::oid, lock::Session, ship};

/// Only here. A copy of the repository under another owner gets the files with `main`.
const REPOSITORY: [&str; 2] = ["ikarus", "Ellebam"];
const BRANCH: &str = "orca-releases";
const FOLDER: &str = "orca";
const LOCK: &str = "orca.lock";

/// The commit that the server lacks, when this branch itself brings a new release in, and the name of its branch.
/// `ancestor` is the newest commit that the branch shares with the default branch.
pub(super) fn find(
    s: &Session,
    sha: &str,
    branch: &str,
    ancestor: &str,
) -> Result<Option<(String, String)>> {
    let target = s.launch.ship_target.as_ref();
    let remote = &target.ok_or("shipping not allowed")?.remote;
    let mut parts = remote.trim_end_matches(".git").rsplit(['/', ':']);
    if !REPOSITORY
        .map(Some)
        .iter()
        .all(|name| parts.next() == *name)
    {
        return Ok(None);
    }
    if branch == BRANCH {
        return Err(format!("{BRANCH} is no branch for a task"));
    }
    let read = |name: String| s.git(&["rev-parse", "-q", "--verify", "--end-of-options", &name]);
    let lock = read(format!("{sha}:{LOCK}")).ok();
    let Some(blob) = lock.filter(|id| read(format!("{ancestor}:{LOCK}")).ok().as_ref() != Some(id))
    else {
        return Ok(None);
    };
    let text = s.git(&["cat-file", "blob", &blob])?;
    let lock: toml::Table = toml::from_str(&text).map_err(|_| format!("{LOCK} cannot be read"))?;
    let value = |key: &str| {
        let text = lock.get(key).and_then(|v| v.as_str());
        text.ok_or(format!("{LOCK} names no {key}"))
    };
    let (release, tree, id) = (value("release")?, value("tree")?, value("import")?);
    // The checks of this branch read the folder. So the commit may hold nothing that the folder does not show.
    let message = ["log", "-1", "--no-show-signature", "--format=%B", id];
    if !oid(id)
        || read(format!("{sha}:{FOLDER}")).as_deref() != Ok(tree)
        || read(format!("{id}^{{tree}}")).as_deref() != Ok(tree)
        || s.git(&message)? != format!("Orca {release}")
    {
        return Err(format!(
            "{FOLDER}/, {LOCK} and {BRANCH} are not the same release, run ikarus fork verify"
        ));
    }
    let name = format!("refs/heads/{BRANCH}");
    let there = ship::remote(s, &name)?;
    if there.as_deref() == Some(id) {
        return Ok(None);
    }
    let parents = s.git(&["rev-list", "--parents", "-1", id])?;
    if !parents.split(' ').skip(1).eq(there.as_deref()) {
        return Err(format!(
            "{BRANCH} must be exactly one new commit over what the server has, and the server has {}. Nothing is replaced there",
            there.as_deref().unwrap_or("none")
        ));
    }
    Ok(Some((id.into(), name)))
}
