//! Worktree listing and naming, and worktree ref safety.
//!
//! A weave rebase moves branch refs two ways: the explicit `update-ref` todo
//! lines move the feature branches, and completing the rebase moves HEAD's own
//! branch. Neither goes through git's porcelain check against moving a branch
//! that is checked out in another worktree, and moving such a ref desyncs that
//! worktree: its index and files stay at the old tip, so `git status` there
//! reports the old→new delta as phantom staged changes.
//!
//! Loom therefore applies git's own rule itself, before the rebase starts.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

/// One entry of `git worktree list --porcelain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    /// Branch name without the `refs/heads/` prefix; `None` when detached or bare.
    pub branch: Option<String>,
    pub bare: bool,
    /// Registered, but its directory is gone.
    pub prunable: bool,
}

/// A local branch checked out in a worktree, as git counts it: its HEAD, the
/// branch a rebase or bisect there started from (HEAD detached), or a branch
/// a rebase there updates.
///
/// Bare and prunable (directory gone) worktrees are excluded.
#[derive(Debug, PartialEq, Eq)]
pub struct WorktreeCheckout {
    pub path: PathBuf,
    /// Branch name without the `refs/heads/` prefix.
    pub branch: String,
    /// Held only because a rebase there updates it as it finishes
    /// (`rebase-merge/update-refs`): that worktree is on another branch.
    pub updated_by_rebase: bool,
}

/// Every registered worktree, the main one first, as git lists them.
pub fn list_worktrees(workdir: &Path) -> Result<Vec<Worktree>> {
    let stdout = super::run_git_stdout(workdir, &["worktree", "list", "--porcelain"])?;
    Ok(parse_worktrees(&stdout))
}

/// A linked worktree's name: its directory name `dir` minus `<main_dir>-`, or
/// the whole of `dir` when it does not start that way.
pub fn name_of(dir: &str, main_dir: &str) -> String {
    dir.strip_prefix(&format!("{main_dir}-"))
        .filter(|rest| !rest.is_empty())
        .unwrap_or(dir)
        .to_string()
}

/// The last component of `path`, as worktree names are read off it.
pub fn dir_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Every local branch checked out in a worktree, one entry per branch and
/// worktree. Every guard against moving a checked-out branch reads this list.
pub fn worktree_checkouts(workdir: &Path) -> Result<Vec<WorktreeCheckout>> {
    let worktrees = list_worktrees(workdir)?;
    let busy: Vec<WorktreeCheckout> = worktrees
        .iter()
        .filter(|w| !w.bare && !w.prunable)
        .flat_map(|w| {
            busy_branches(&w.path)
                .into_iter()
                .map(|(branch, updated_by_rebase)| WorktreeCheckout {
                    path: w.path.clone(),
                    branch,
                    updated_by_rebase,
                })
        })
        .collect();
    let mut result = checkouts(worktrees);
    for checkout in busy {
        // A bisect leaves HEAD on its branch until it checks out a commit.
        if !result.contains(&checkout) {
            result.push(checkout);
        }
    }
    Ok(result)
}

/// The branches a rebase (`rebase-merge/head-name`, `rebase-apply/head-name`)
/// or a bisect (`BISECT_START`) in the worktree at `path` started from, then
/// those a rebase there updates (`rebase-merge/update-refs`, flagged `true`):
/// git refuses to check them out or delete them elsewhere, and finishing the
/// rebase or bisect writes them back.
fn busy_branches(path: &Path) -> Vec<(String, bool)> {
    let Ok(repo) = git2::Repository::open(path) else {
        return Vec::new();
    };
    let read = |file: &str| {
        std::fs::read_to_string(repo.path().join(file))
            .ok()
            .map(|text| text.trim_end().to_string())
    };
    let rebasing = ["rebase-merge/head-name", "rebase-apply/head-name"]
        .into_iter()
        .filter_map(|file| read(file)?.strip_prefix("refs/heads/").map(str::to_string));
    // A bisect started on a branch records its short name.
    let bisecting = read("BISECT_START").filter(|name| !name.is_empty());
    // Lines of three, the ref then its old and new object names, which never
    // start like a ref.
    let update_refs = read("rebase-merge/update-refs").unwrap_or_default();
    let updated = update_refs
        .lines()
        .filter_map(|line| line.strip_prefix("refs/heads/"))
        .map(|branch| (branch.to_string(), true));
    rebasing
        .chain(bisecting)
        .map(|branch| (branch, false))
        .chain(updated)
        .collect()
}

fn checkouts(worktrees: Vec<Worktree>) -> Vec<WorktreeCheckout> {
    worktrees
        .into_iter()
        .filter(|w| !w.bare && !w.prunable)
        .filter_map(|w| {
            Some(WorktreeCheckout {
                path: w.path,
                branch: w.branch?,
                updated_by_rebase: false,
            })
        })
        .collect()
}

/// Parse `git worktree list --porcelain` output.
///
/// Each worktree is a block of `attribute [value]` lines separated by a blank
/// line: `worktree <path>`, `HEAD <sha>`, then `branch refs/heads/<name>` or
/// `detached`, optionally `bare`, `locked [reason]`, `prunable [reason]`.
fn parse_worktrees(porcelain: &str) -> Vec<Worktree> {
    let mut result = Vec::new();
    let mut current: Option<Worktree> = None;

    // Trailing sentinel so the last block is flushed even without a blank line.
    for line in porcelain.lines().chain(std::iter::once("")) {
        if line.is_empty() {
            result.extend(current.take());
        } else if let Some(p) = line.strip_prefix("worktree ") {
            current = Some(Worktree {
                path: PathBuf::from(p),
                branch: None,
                bare: false,
                prunable: false,
            });
        } else if let Some(w) = current.as_mut() {
            if let Some(b) = line.strip_prefix("branch refs/heads/") {
                w.branch = Some(b.to_string());
            } else if line == "bare" {
                w.bare = true;
            } else if line.starts_with("prunable") {
                w.prunable = true;
            }
        }
    }
    result
}

#[cfg(test)]
fn parse_worktree_list(porcelain: &str) -> Vec<WorktreeCheckout> {
    checkouts(parse_worktrees(porcelain))
}

/// Refuse the operation if any of `branches` is checked out in another
/// worktree, before anything has been rewritten.
///
/// The worktree loom runs in, `workdir` with its `git_dir`, is exempt: the
/// rebase moves its ref, index and files together.
pub fn ensure_not_checked_out_elsewhere(
    workdir: &Path,
    git_dir: &Path,
    branches: &[String],
) -> Result<()> {
    if branches.is_empty() {
        return Ok(());
    }
    let current = workdir
        .canonicalize()
        .unwrap_or_else(|_| workdir.to_path_buf());
    // git prints the main worktree at its git dir minus a trailing `/.git` —
    // the checkout itself only when the git dir sits inside it (Spec 004).
    // Never the common dir: from a linked worktree that would exempt the main
    // worktree loom is not standing in.
    let mut listed_as = git_dir.to_path_buf();
    if listed_as.file_name().is_some_and(|name| name == ".git") {
        listed_as.pop();
    }
    let listed_as = listed_as.canonicalize().unwrap_or(listed_as);

    let mut blocked = Vec::new();
    for checkout in worktree_checkouts(workdir)? {
        if !branches.contains(&checkout.branch) {
            continue;
        }
        // A locked worktree whose directory is gone is not marked prunable;
        // treat it like a prunable one (not checked out).
        if !checkout.path.exists() {
            continue;
        }
        let canonical = checkout
            .path
            .canonicalize()
            .unwrap_or_else(|_| checkout.path.clone());
        if canonical == current || canonical == listed_as {
            continue;
        }
        blocked.push(checkout);
    }

    match blocked.as_slice() {
        [] => Ok(()),
        [one] if one.updated_by_rebase => bail!(
            "Cannot rewrite branch `{}` — a rebase at `{}` updates it as it finishes\n\
             That rebase could no longer write it. Finish it there with `loom continue` or \
             `loom abort`, then retry",
            one.branch,
            one.path.display()
        ),
        // Ending a rebase or bisect checks out the branch it started from again.
        [one] => bail!(
            "Cannot rewrite branch `{}` — it is checked out at `{}`\n\
             That worktree's index and files would stay at the old tip. End any rebase or \
             bisect there (`loom continue`, `loom abort`, `git bisect reset`) and check out \
             another branch there (or remove the worktree), then retry",
            one.branch,
            one.path.display()
        ),
        many => {
            let list: Vec<String> = many
                .iter()
                .map(|c| {
                    let updated = if c.updated_by_rebase {
                        " (a rebase there updates it)"
                    } else {
                        ""
                    };
                    format!("  `{}` at `{}`{updated}", c.branch, c.path.display())
                })
                .collect();
            bail!(
                "Cannot rewrite branches that are checked out in other worktrees:\n{}\n\
                 Their indexes and files would stay at the old tips. End any rebase or bisect \
                 there (`loom continue`, `loom abort`, `git bisect reset`) and check out other \
                 branches where they are checked out (or remove the worktrees), then retry",
                list.join("\n")
            )
        }
    }
}

#[cfg(test)]
#[path = "git_worktree_test.rs"]
mod tests;
