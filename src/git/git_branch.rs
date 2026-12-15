use std::path::Path;

use anyhow::{Context, Result, bail};

use super::run_git;
use crate::core::msg;

/// Validate a branch name using `git check-ref-format`.
///
/// Runs in `workdir` so it does not depend on the process-global cwd (which
/// git reads even for `--branch`; a deleted cwd makes it fail).
pub fn branch_validate_name(workdir: &Path, name: &str) -> Result<()> {
    let output = crate::core::process::command("git")
        .current_dir(workdir)
        .args(["check-ref-format", "--branch", name])
        .output()
        .context("Failed to run git check-ref-format")?;

    if !output.status.success() {
        bail!("Branch name '{}' is not valid", name);
    }
    Ok(())
}

/// Create a branch at a specific commit.
///
/// Wraps `git branch <name> <commit_hash>`.
pub fn branch_create(workdir: &Path, name: &str, commit_hash: &str) -> Result<()> {
    run_git(workdir, &["branch", name, commit_hash]).context("Failed to create branch")?;

    Ok(())
}

/// Create or move a branch to a specific commit (force).
///
/// Wraps `git branch -f <name> <commit_hash>`.
pub fn branch_force_create(workdir: &Path, name: &str, commit_hash: &str) -> Result<()> {
    run_git(workdir, &["branch", "-f", name, commit_hash])
        .context("Failed to force-create branch")?;

    Ok(())
}

/// Delete a local branch (force, to handle branches whose commits were dropped).
///
/// Wraps `git branch -D <name>`.
pub fn branch_delete(workdir: &Path, name: &str) -> Result<()> {
    run_git(workdir, &["branch", "-D", name])
        .with_context(|| format!("Failed to delete branch '{}'", name))?;

    Ok(())
}

/// Delete local branch `name` only while it is at `oid`, as `git branch -D`
/// does otherwise: the ref by compare-and-swap, then its `branch.<name>`
/// config. Refused for a branch checked out in any worktree, or queued for
/// update by a rebase there, which `update-ref` would delete regardless. The
/// config of a branch recreated meanwhile is kept, and a config cleanup that
/// fails after the ref is gone only warns.
pub fn branch_delete_at(workdir: &Path, name: &str, oid: &str) -> Result<()> {
    if super::git_worktree::worktree_checkouts(workdir)?
        .iter()
        .any(|c| c.branch == name)
    {
        bail!("Branch `{name}` is checked out or being rebased in a worktree");
    }
    run_git(
        workdir,
        &[
            "update-ref",
            "--no-deref",
            "-d",
            &format!("refs/heads/{name}"),
            oid,
        ],
    )
    .with_context(|| {
        format!(
            "Failed to delete branch '{}' (run `loom trace` for the git error)",
            name
        )
    })?;
    // As `git branch -D` does, keep the config of a branch recreated since.
    let recreated = git2::Repository::discover(workdir)
        .is_ok_and(|repo| repo.find_reference(&format!("refs/heads/{name}")).is_ok());
    if !recreated && let Err(e) = remove_branch_config(workdir, name) {
        msg::warn(&format!(
            "Removed branch `{name}` but could not remove its config: {e:#}"
        ));
    }
    Ok(())
}

/// Remove the `branch.<name>` config section, if the local config has one.
/// `branch.<name>.child.remote` belongs to branch `<name>.child`, not to `<name>`.
fn remove_branch_config(workdir: &Path, name: &str) -> Result<()> {
    let mut configured = false;
    git2::Repository::discover(workdir)?
        .config()?
        .open_level(git2::ConfigLevel::Local)?
        .snapshot()?
        .entries(None)?
        .for_each(|entry| {
            configured |= entry
                .name()
                .ok()
                .and_then(|n| n.strip_prefix("branch."))
                .and_then(|rest| rest.rsplit_once('.'))
                .is_some_and(|(subsection, _)| subsection == name)
        })?;
    if configured {
        run_git(
            workdir,
            &["config", "--remove-section", &format!("branch.{name}")],
        )
        .context("Failed to remove the branch config section")?;
    }
    Ok(())
}

/// Switch to an existing local branch.
///
/// Wraps `git switch <name>`.
pub fn branch_switch(workdir: &Path, name: &str) -> Result<()> {
    run_git(workdir, &["switch", name])
        .with_context(|| format!("Failed to switch to branch '{}'", name))?;
    Ok(())
}

/// Detach HEAD at a ref without creating a local branch.
///
/// Wraps `git switch --detach <refspec>`.
pub fn branch_switch_detach(workdir: &Path, refspec: &str) -> Result<()> {
    run_git(workdir, &["switch", "--detach", refspec])
        .with_context(|| format!("Failed to detach HEAD at '{}'", refspec))?;
    Ok(())
}

/// Create a new branch at a remote tracking ref and switch to it.
///
/// Wraps `git switch -c <name> --track <upstream>`.
pub fn branch_switch_create_tracking(workdir: &Path, name: &str, upstream: &str) -> Result<()> {
    run_git(workdir, &["switch", "-c", name, "--track", upstream])
        .context("Failed to create tracking branch")?;

    Ok(())
}

/// Rename a branch using git branch -m.
///
/// Wraps `git branch -m <old_name> <new_name>`.
pub fn branch_rename(workdir: &Path, old_name: &str, new_name: &str) -> Result<()> {
    run_git(workdir, &["branch", "-m", old_name, new_name]).context("Failed to rename branch")?;

    Ok(())
}
