//! Foreign branches: woven in at a fixed tip, never rewritten, targeted or
//! pushed (Spec 025).

use std::collections::HashSet;
use std::path::Path;

use anyhow::{Result, bail};
use git2::{BranchType, Oid, Repository};

use crate::core::msg;
use crate::core::repo::{self, Target};
use crate::git;

pub mod boundary;

use boundary::{Boundary, Scope};

/// `branch.<name>.<key>`: `true` for a foreign branch.
pub const KEY: &str = "loomForeign";

/// The config key marking `branch` foreign.
pub(crate) fn key(branch: &str) -> String {
    format!("branch.{branch}.{KEY}")
}

/// Whether `branch` is marked foreign.
pub fn is_foreign(repo: &Repository, branch: &str) -> bool {
    repo.config()
        .and_then(|config| config.get_bool(&key(branch)))
        .unwrap_or(false)
}

/// Every local branch marked foreign.
pub fn foreign_branches(repo: &Repository) -> HashSet<String> {
    let (Ok(branches), Ok(config)) = (
        repo.branches(Some(BranchType::Local)),
        repo.config().and_then(|mut config| config.snapshot()),
    ) else {
        return HashSet::new();
    };
    branches
        .filter_map(|b| b.ok())
        .filter_map(|(b, _)| b.name().ok().flatten().map(str::to_string))
        .filter(|name| config.get_bool(&key(name)).unwrap_or(false))
        .collect()
}

/// Mark `branch` foreign.
pub fn mark(workdir: &Path, branch: &str) -> Result<()> {
    git::run_git(workdir, &["config", "--bool", &key(branch), "true"])
}

/// Clear the mark, if any.
pub fn unmark(repo: &Repository, workdir: &Path, branch: &str) -> Result<()> {
    if repo.config()?.get_entry(&key(branch)).is_err() {
        return Ok(());
    }
    git::run_git(workdir, &["config", "--unset", &key(branch)])
}

/// How many commits of `tip` neither `held` nor any remote-tracking ref
/// holds: what deleting or force-moving a foreign ref at `tip` would lose.
pub fn unpublished(repo: &Repository, tip: Oid, held: &[Oid]) -> Result<usize> {
    let mut walk = repo.revwalk()?;
    walk.push(tip)?;
    walk.hide_glob("refs/remotes")?;
    for oid in held {
        walk.hide(*oid)?;
    }
    Ok(walk.count())
}

/// Refuse deleting `name` at `tip`, when foreign, while that tip holds
/// commits that neither `held` (the integration tip, holding its pins) nor
/// any remote-tracking ref holds: loom never loses them (Spec 025).
pub fn refuse_unpublished_at(repo: &Repository, name: &str, tip: Oid, held: &[Oid]) -> Result<()> {
    if !is_foreign(repo, name) {
        return Ok(());
    }
    match unpublished(repo, tip, held)? {
        0 => Ok(()),
        count => bail!(
            "Foreign branch `{name}` holds {count} commit{} no remote branch holds\n\
             Delete it with `git branch -D {name}` if you do not need them",
            if count == 1 { "" } else { "s" }
        ),
    }
}

/// Refuse taking pins out of the integration branch while one's tip holds
/// commits that neither `kept` (the local tips the operation leaves where
/// they are) nor any remote-tracking ref holds: the merge is all that holds
/// them once the ref moved off it (Spec 025). Each pin is `(owner, tip)`.
pub fn refuse_unpublished_pins(
    repo: &Repository,
    pins: &[(String, Oid)],
    kept: &[Oid],
) -> Result<()> {
    for (name, tip) in pins {
        let count = unpublished(repo, *tip, kept)?;
        if count > 0 {
            let full = tip.to_string();
            let short = git::short_hash(&full);
            bail!(
                "Foreign branch `{name}`'s merged tip {short} holds {count} commit{} no remote branch holds\n\
                 Move the branch there first (`git branch -f {name} {short}`) to keep them",
                if count == 1 { "" } else { "s" }
            );
        }
    }
    Ok(())
}

/// Clear the mark of `branch`, which just left the integration branch. A
/// mark left behind only warns.
pub fn release(workdir: &Path, branch: &str) {
    let cleared = Repository::discover(workdir)
        .map_err(anyhow::Error::from)
        .and_then(|repo| unmark(&repo, workdir, branch));
    if let Err(e) = cleared {
        msg::warn(&format!(
            "Could not clear the foreign mark of `{branch}` ({e})\n\
             Clear it with `git config --unset {}`",
            key(branch)
        ));
    }
}

/// The error for a command aimed at foreign branch `name`.
pub fn branch_error(name: &str) -> anyhow::Error {
    anyhow::anyhow!("Branch `{name}` is foreign: loom never rewrites, targets or pushes it")
}

/// The error for a command that would rewrite `oid`, owned by `name`.
pub fn commit_error(oid: Oid, name: &str) -> anyhow::Error {
    anyhow::anyhow!(
        "Commit `{}` belongs to foreign branch `{name}`, which loom never rewrites",
        git::short_hash(&oid.to_string())
    )
}

/// The foreign branch owning `oid` in `scope`: on a foreign checkout, every
/// commit its upstream lacks.
pub fn owner(scope: &Scope, repo: &Repository, oid: Oid) -> Option<String> {
    match scope {
        Scope::Integration(boundary) => boundary.owner_of(repo, oid),
        Scope::ForeignCheckout { name, upstream } => {
            let published = upstream.is_some_and(|u| repo::contains(repo, u, oid).unwrap_or(false));
            (!published).then(|| name.clone())
        }
        Scope::Other => None,
    }
}

/// Whether `oid` is foreign branch `name`'s tip: a pin's or its local one.
/// A remote-tracking tip alone is none: an own ref there sits inside the
/// pin the weave holds (Spec 025).
pub fn is_tip(scope: &Scope, repo: &Repository, name: &str, oid: Oid) -> bool {
    match scope {
        Scope::Integration(boundary) => {
            boundary.pin_at(oid).is_some_and(|p| p.owner == name)
                || boundary.refs.get(name).is_some_and(|r| r.local == oid)
        }
        _ => repo.refname_to_id(&format!("refs/heads/{name}")).ok() == Some(oid),
    }
}

/// Refuse a commit owned by a foreign branch, and any commit while one is
/// checked out: every caller rewrites, and no rewrite runs there.
pub fn refuse_commit(repo: &Repository, oid: Oid) -> Result<()> {
    refuse_head(repo)?;
    match owner(&Boundary::scope(repo)?, repo, oid) {
        Some(name) => Err(commit_error(oid, &name)),
        None => Ok(()),
    }
}

/// Refuse HEAD on a foreign branch: no integration command runs there.
pub fn refuse_head(repo: &Repository) -> Result<()> {
    if let Ok(head) = repo.head()
        && head.is_branch()
        && let Ok(name) = head.shorthand()
        && is_foreign(repo, name)
    {
        bail!("{}\nSwitch to an integration branch", branch_error(name));
    }
    Ok(())
}

/// Refuse a foreign branch.
pub fn refuse_branch(repo: &Repository, name: &str) -> Result<()> {
    if is_foreign(repo, name) {
        bail!(branch_error(name));
    }
    Ok(())
}

/// Refuse a resolved target a rewrite would land on or take from: a foreign
/// branch, or a commit (or commit file) one owns.
pub fn refuse_target(repo: &Repository, target: &Target) -> Result<()> {
    refuse_targets(repo, [target])
}

/// [`refuse_target`] for each of `targets`, against one scope. Like
/// [`refuse_commit`], it refuses everything while a foreign branch is
/// checked out.
pub fn refuse_targets<'a>(
    repo: &Repository,
    targets: impl IntoIterator<Item = &'a Target>,
) -> Result<()> {
    refuse_head(repo)?;
    let mut scope = None;
    for target in targets {
        match target {
            Target::Branch(name) => refuse_branch(repo, name)?,
            Target::Commit(hash) | Target::CommitFile { commit: hash, .. } => {
                let Ok(commit) = repo.revparse_single(hash).and_then(|o| o.peel_to_commit()) else {
                    continue;
                };
                if scope.is_none() {
                    scope = Some(Boundary::scope(repo)?);
                }
                let scope = scope.as_ref().expect("set above");
                if let Some(name) = owner(scope, repo, commit.id()) {
                    return Err(commit_error(commit.id(), &name));
                }
            }
            Target::File(_) | Target::Unstaged => {}
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
