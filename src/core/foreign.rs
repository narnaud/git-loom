//! Foreign branches (Spec 025): someone else's branch, woven in at a pinned
//! commit that loom never rewrites or pushes.

use std::path::Path;

use anyhow::{Result, bail};
use git2::{BranchType, Oid, Repository, Sort};

use crate::core::repo::{self, RepoInfo, Target, TargetKind};
use crate::core::weave;
use crate::git;

/// A branch merged with `merge --foreign`, and the commit that merge holds.
pub struct Foreign {
    pub name: String,
    pub pin: Oid,
}

/// Every mark, `branch.<name>.loomForeign = <pin>`, whichever worktree set it.
/// An unreadable one is an error: going on would rewrite the branch.
pub fn marks(repo: &Repository) -> Result<Vec<Foreign>> {
    let mut found = Vec::new();
    // Git spells section and variable names in lower case.
    repo.config()?
        .entries(Some(r"^branch\..*\.loomforeign$"))?
        .for_each(|entry| {
            // `value` panics on a key without one.
            let value = entry.has_value().then(|| entry.value().ok()).flatten();
            let key = String::from_utf8_lossy(entry.name_bytes()).into_owned();
            found.push((key, value.unwrap_or_default().to_string()));
        })?;
    found
        .into_iter()
        .map(|(name, value)| {
            let name = name["branch.".len()..name.len() - ".loomforeign".len()].to_string();
            // `from_str` takes a short hash, and pads it.
            match Oid::from_str(&value) {
                Ok(pin) if pin.to_string() == value => Ok(Foreign { name, pin }),
                _ => bail!(
                    "`{key}` is not the full hash of a commit\n\
                     `git config --unset-all {key}` makes `{name}` an ordinary branch",
                    key = key(&name)
                ),
            }
        })
        .collect()
}

/// The foreign branches whose merge is on this integration line: a mark counts
/// nowhere else.
pub fn woven(repo: &Repository, info: &RepoInfo) -> Result<Vec<Foreign>> {
    let mut marks = marks(repo)?;
    if marks.is_empty() {
        return Ok(marks);
    }
    let mut line = repo.revwalk()?;
    line.set_sorting(Sort::TOPOLOGICAL)?;
    line.simplify_first_parent()?;
    line.push(repo::head_oid(repo)?)?;
    line.hide(weave::base_oid(repo, info)?)?;
    let mut merged = Vec::new();
    for oid in line {
        merged.extend(repo.find_commit(oid?)?.parent_ids().skip(1));
    }
    marks.retain(|f| merged.contains(&f.pin));
    Ok(marks)
}

/// Where the history of `tip` meets HEAD's, in commits upstream lacks.
fn forks(repo: &Repository, info: &RepoInfo, tip: Oid) -> Result<Vec<Oid>> {
    // An error: unrelated histories.
    let Ok(bases) = repo.merge_bases(tip, repo::head_oid(repo)?) else {
        return Ok(Vec::new());
    };
    let mut forks = bases.to_vec();
    forks.retain(|f| !repo::contains(repo, info.upstream.tip_oid, *f).unwrap_or(false));
    Ok(forks)
}

/// The foreign branch woven here that `tip` is built on, and from which commit.
pub fn below(repo: &Repository, info: &RepoInfo, tip: Oid) -> Result<Option<(Foreign, Oid)>> {
    let forks = forks(repo, info, tip)?;
    let holds = |f: &Foreign, oid| repo::contains(repo, f.pin, oid).unwrap_or(false);
    Ok(woven(repo, info)?.into_iter().find_map(|f| {
        let fork = *forks.iter().find(|fork| holds(&f, **fork))?;
        Some((f, fork))
    }))
}

/// The pin of `name`, whether or not it counts here.
pub fn pin(repo: &Repository, name: &str) -> Result<Option<Oid>> {
    Ok((marks(repo)?.into_iter())
        .find(|f| f.name == name)
        .map(|f| f.pin))
}

/// Clear the mark of `name`, if it has one.
pub fn unmark(repo: &Repository, workdir: &Path, name: &str) -> Result<()> {
    if pin(repo, name)?.is_some() {
        git::run_git(workdir, &["config", "--unset-all", &key(name)])?;
    }
    Ok(())
}

pub fn key(name: &str) -> String {
    format!("branch.{name}.loomForeign")
}

/// [`repo::resolve_arg`] for a target about to be rewritten: a foreign branch
/// is refused. Its commits are in no weave section, which refuses them.
pub fn resolve_own_arg(repo: &Repository, arg: &str, accept: &[TargetKind]) -> Result<Target> {
    let target = repo::resolve_arg(repo, arg, accept)?;
    if let Target::Branch(name) = &target {
        refuse_branch(repo, name)?;
    }
    Ok(target)
}

/// Refuse a foreign branch, and an own one whose tip a foreign one holds.
pub fn refuse_branch(repo: &Repository, name: &str) -> Result<()> {
    let tip = repo.refname_to_id(&format!("refs/heads/{name}"))?;
    refuse(repo, &format!("Branch `{name}`"), tip, Some(name))
}

pub fn refuse_commit(repo: &Repository, hash: &str) -> Result<()> {
    let what = format!("Commit `{}`", git::short_hash(hash));
    refuse(repo, &what, Oid::from_str(hash)?, None)
}

fn refuse(repo: &Repository, what: &str, oid: Oid, branch: Option<&str>) -> Result<()> {
    // No integration branch here: nothing is woven.
    let Ok(info) = repo::gather_commit_graph(repo) else {
        return Ok(());
    };
    let taken = repo::contains(repo, info.upstream.tip_oid, oid)?;
    for Foreign { name, pin } in &woven(repo, &info)? {
        if branch == Some(name) || (!taken && repo::contains(repo, *pin, oid)?) {
            bail!(
                "{what} is foreign: loom never rewrites or pushes what `{name}` holds\n\
                 `loom unmerge {name}` takes it out; `loom merge {0}` after that makes `{0}` yours",
                branch.unwrap_or(name)
            );
        }
    }
    Ok(())
}

/// Refuse to merge a branch that is woven here as foreign, wherever its ref is
/// now, or that is built on one that is.
pub fn refuse_merge(repo: &Repository, info: &RepoInfo, name: &str) -> Result<()> {
    let (branch, local) = match repo.find_branch(name, BranchType::Local) {
        Ok(branch) => (branch, name.to_string()),
        Err(_) => match repo.find_branch(name, BranchType::Remote) {
            Ok(branch) => (branch, repo::upstream_local_branch(name)),
            Err(_) => return Ok(()),
        },
    };
    if woven(repo, info)?.iter().any(|f| f.name == local) {
        bail!(
            "Branch `{local}` is already woven here, as a foreign branch\n\
             `loom unmerge {local}` first, then for a new version `git branch -f {local} <new tip>`"
        );
    }
    let tip = branch.get().peel_to_commit()?.id();
    if let Some((foreign, fork)) = below(repo, info, tip)? {
        // `git rebase` needs a local branch, and leaves HEAD on it.
        let own = if name != local {
            let create = match repo.find_branch(&local, BranchType::Local) {
                Ok(_) => String::new(),
                Err(_) => format!("`git branch {local} {name}`, then "),
            };
            format!("{create}`loom merge {local}`, which says how to take it off")
        } else {
            let base = weave::base_oid(repo, info)?.to_string();
            format!(
                "take it off: `git rebase --onto {} {} {name}`, `git switch {}`, \
                 then `loom merge {name}`",
                git::short_hash(&base),
                git::short_hash(&fork.to_string()),
                info.branch_name
            )
        };
        bail!(
            "Branch `{name}` is built on foreign branch `{0}`, which loom never rewrites\n\
             If it is yours, {own}\n\
             If not, unmerge `{0}`, then merge this one with `--foreign`",
            foreign.name
        );
    }
    Ok(())
}

/// Refuse to merge as foreign a branch built on commits loom may rewrite.
pub fn refuse_built_on_own(repo: &Repository, info: &RepoInfo, name: &str) -> Result<()> {
    let tip = repo.revparse_single(name)?.peel_to_commit()?.id();
    if let Some(fork) = forks(repo, info, tip)?.first() {
        bail!(
            "Branch `{name}` shares commit `{fork}` with this integration branch, \
             so loom could not keep it as it is\n\
             Unmerge the branch that holds `{fork}`, then merge this one again",
            fork = git::short_hash(&fork.to_string())
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "foreign_test.rs"]
mod tests;
