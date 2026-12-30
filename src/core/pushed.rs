//! What is pushed of a branch, beside what is here (Spec 016).

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail};
use git2::{Oid, Repository};

use crate::core::changeid;
use crate::core::gerrit;
use crate::core::graph;
use crate::core::interdiff::Version;
use crate::core::remote::{
    RemoteType, detect_remote_type, integration_remote, resolve_push_remote,
};
use crate::core::repo::{self, CommitInfo, RepoInfo};
use crate::git;

/// The pushed and the local version of the commits the woven `branch` owns,
/// or of its one `commit`, whose Change-Id finds the pushed one. A Gerrit patch
/// set that is not here is fetched, or an error without `fetch`.
pub fn versions(
    repo: &Repository,
    info: &RepoInfo,
    branch: &str,
    commit: Option<Oid>,
    fetch: bool,
) -> Result<(Version, Version)> {
    let local = info.branches.iter().find(|b| b.name == branch);
    let local = local
        .with_context(|| format!("Branch `{branch}` is not woven into the integration branch"))?;
    let upstream = info.upstream.tip_oid;
    // A commit comes with no branch name: any at its branch's tip may be the
    // pushed one.
    let names: Vec<&str> = match commit {
        Some(_) => {
            let at_tip = info.branches.iter().filter(|b| b.tip_oid == local.tip_oid);
            at_tip.map(|b| b.name.as_str()).collect()
        }
        None => vec![branch],
    };
    let pushed = pushed_tip(repo, info, &names, fetch)?;

    let Some(commit) = commit else {
        let oldest = graph::commits_in_branch(info, branch).last().copied();
        let below = oldest.and_then(|oid| info.commits.iter().find(|c| c.oid == oid)?.parent_oid);
        let tip = local.tip_oid;
        // A branch that owns no commit is empty.
        let base = below.unwrap_or(tip);
        let old = Version {
            base: pushed_base(repo, info, base, pushed)?,
            tip: pushed,
        };
        return Ok((old, Version { base, tip }));
    };
    let pushed = same_change(repo, commit, pushed, upstream)?
        .with_context(|| format!("That commit is not in the pushed `{branch}`"))?;
    let alone = |tip| -> Result<Version> {
        let base = repo.find_commit(tip)?.parent_id(0)?;
        Ok(Version { base, tip })
    };
    Ok((alone(pushed)?, alone(commit)?))
}

/// Where the commits a branch owns start in its pushed version, whose tip is
/// `pushed`: at the first commit from there down that is below the branch
/// here, at `below`, as itself or by its Change-Id; else where the pushed
/// version left the upstream.
fn pushed_base(repo: &Repository, info: &RepoInfo, below: Oid, pushed: Oid) -> Result<Oid> {
    let commits: HashMap<Oid, &CommitInfo> = info.commits.iter().map(|c| (c.oid, c)).collect();
    let mut here = HashSet::new();
    let mut ids = HashSet::new();
    let mut at = Some(below);
    while let Some(commit) = at.and_then(|oid| commits.get(&oid)) {
        here.insert(commit.oid);
        ids.extend(commit.change_id.as_deref());
        at = commit.parent_oid;
    }
    let upstream = info.upstream.tip_oid;
    let mut walk = repo.revwalk()?;
    walk.push(pushed)?;
    walk.hide(upstream)?;
    walk.simplify_first_parent()?;
    for oid in walk {
        let oid = oid?;
        let same_change = |id: String| ids.contains(id.as_str());
        if here.contains(&oid) || change_id(repo, oid)?.is_some_and(same_change) {
            return Ok(oid);
        }
    }
    Ok(repo.merge_base(pushed, upstream)?)
}

fn change_id(repo: &Repository, oid: Oid) -> Result<Option<String>> {
    let commit = repo.find_commit(oid)?;
    Ok(commit.message().ok().and_then(changeid::from_message))
}

/// The commit with the Change-Id of `commit` among those `tip` has over
/// `upstream`.
fn same_change(repo: &Repository, commit: Oid, tip: Oid, upstream: Oid) -> Result<Option<Oid>> {
    let wanted = change_id(repo, commit)?.context("That commit has no Change-Id to find it by")?;
    let mut walk = repo.revwalk()?;
    walk.push(tip)?;
    walk.hide(upstream)?;
    for oid in walk {
        let oid = oid?;
        if change_id(repo, oid)?.as_ref() == Some(&wanted) {
            return Ok(Some(oid));
        }
    }
    Ok(None)
}

/// The tip pushed of the first of `names` that has one: on Gerrit, where a
/// review push leaves no ref, the revision `push` or `update` saved last; else
/// the remote-tracking ref, a branch's upstream or its own name on the push
/// remote.
fn pushed_tip(repo: &Repository, info: &RepoInfo, names: &[&str], fetch: bool) -> Result<Oid> {
    let integration = integration_remote(repo, &info.upstream.remote)?;
    let remote_type = detect_remote_type(repo, &integration);
    let push_remote = resolve_push_remote(repo, &integration, &remote_type);
    let mut saved = None;
    if remote_type == RemoteType::Gerrit {
        let config = repo.config()?;
        let mut keys = names.iter().map(|name| gerrit::key(name));
        saved = keys.find_map(|key| config.get_string(&key).ok());
    }
    if let Some(tip) = saved.as_deref().and_then(|s| Oid::from_str(s).ok()) {
        if !fetch && repo.find_commit(tip).is_err() {
            let tip = tip.to_string();
            let tip = git::short_hash(&tip);
            bail!("The patch set `{tip}` is not here: run `loom diff --remote`, then reload");
        }
        fetch_missing(repo, &push_remote, tip)?;
        return Ok(tip);
    }
    let tracking = |branch: &str| {
        let upstream = repo::upstream_remote_and_branch(repo, &format!("refs/heads/{branch}"));
        match upstream {
            Ok((remote, name)) if remote != "." => (remote, name),
            _ => (push_remote.clone(), branch.to_string()),
        }
    };
    let pushed = names.iter().find_map(|branch| {
        let (remote, name) = tracking(branch);
        repo.refname_to_id(&format!("refs/remotes/{remote}/{name}"))
            .ok()
    });
    pushed.with_context(|| {
        let branch = names[0];
        if saved.as_deref() == Some(gerrit::CLOSED) {
            return format!("The Gerrit change of `{branch}` is merged or abandoned");
        }
        let (remote, _) = tracking(branch);
        format!("Nothing of `{branch}` is on `{remote}`\nPush it with `loom push {branch}`")
    })
}

/// Fetch the patch set `tip` by hash unless it is here, for no ref, from the
/// URL `remote` pushes to: a mirror it fetches from holds no patch set.
fn fetch_missing(repo: &Repository, remote: &str, tip: Oid) -> Result<()> {
    if repo.find_commit(tip).is_ok() {
        return Ok(());
    }
    let dir = repo.workdir().unwrap_or(repo.path());
    let url = gerrit::push_url(repo, remote);
    let tip = tip.to_string();
    let args = [
        "fetch",
        "--no-tags",
        "--no-prune",
        "--no-write-fetch-head",
        "--no-recurse-submodules",
        "--no-auto-maintenance",
        // A URL starting with `-` is not an option.
        "--end-of-options",
        url.as_deref().unwrap_or(remote),
        &tip,
    ];
    git::run_git(dir, &args).with_context(|| {
        let short = git::short_hash(&tip);
        format!("Could not fetch the patch set `{short}` from `{remote}`")
    })
}

#[cfg(test)]
#[path = "pushed_test.rs"]
mod tests;
