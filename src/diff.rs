use std::path::Path;

use anyhow::{Context, Result, bail};
use git2::Repository;

use crate::core::graph;
use crate::core::hidden;
use crate::core::hunk_select;
use crate::core::interdiff;
use crate::core::msg;
use crate::core::pushed;
use crate::core::repo::{self, RepoInfo, Target, TargetKind};
use crate::git;

/// Show a diff using short IDs (like `git diff`).
///
/// By default shows unstaged changes (working tree vs index), like `git diff`.
/// `--staged` shows staged changes (index vs HEAD); `--all` shows everything
/// (working tree vs HEAD).
///
/// `git_args` is whatever followed a `--`, appended after the revisions and
/// ahead of the pathspec loom builds from file targets (see spec 021).
pub fn run(args: Vec<String>, staged: bool, all: bool, git_args: Vec<String>) -> Result<()> {
    let repo = repo::open_repo()?;
    let workdir = repo::require_workdir(&repo, "diff")?;

    let mut cmd: Vec<String> = vec!["diff".to_string()];
    if staged {
        cmd.push("--staged".to_string());
    }

    let mut file_paths: Vec<String> = Vec::new();
    let mut has_commits = false;

    for arg in &args {
        if let Some((left, right)) = split_range(arg) {
            // Commit range: resolve each side leniently (short IDs or raw refs like HEAD)
            let resolved_left = resolve_ref_leniently(&repo, left);
            let resolved_right = resolve_ref_leniently(&repo, right);
            cmd.push(format!("{}..{}", resolved_left, resolved_right));
            has_commits = true;
        } else {
            // Try to resolve as a file (short ID or path) or commit (short ID or hash)
            let resolved = repo::resolve_arg(&repo, arg, &[TargetKind::File, TargetKind::Commit])?;
            match resolved {
                Target::File(path) => file_paths.push(path),
                Target::Commit(hash) => {
                    cmd.push(hash);
                    has_commits = true;
                }
                _ => unreachable!(),
            }
        }
    }

    // With `--all` and no explicit commit, diff the working tree against HEAD so
    // both staged and unstaged changes are shown in a single view.
    if all && !has_commits {
        cmd.push("HEAD".to_string());
    }

    show(workdir, cmd, git_args, file_paths)
}

fn show(
    workdir: &Path,
    mut cmd: Vec<String>,
    git_args: Vec<String>,
    file_paths: Vec<String>,
) -> Result<()> {
    cmd.extend(git_args);

    if !file_paths.is_empty() {
        cmd.push("--".to_string());
        cmd.extend(file_paths);
    }

    let refs: Vec<&str> = cmd.iter().map(|s| s.as_str()).collect();
    git::run_git_paged(workdir, &refs)
}

/// Show what the author changed since what is pushed of a branch. `args` is at
/// most one branch, or one commit to compare alone, and any files.
pub fn run_remote(args: Vec<String>, git_args: Vec<String>) -> Result<()> {
    let repo = repo::open_repo()?;
    let workdir = repo::require_workdir(&repo, "diff")?;
    let info = repo::gather_commit_graph(&repo)?;

    let mut target = None;
    let mut file_paths = vec![];
    for arg in &args {
        let accept = [TargetKind::Branch, TargetKind::File, TargetKind::Commit];
        let named = match repo::resolve_arg(&repo, arg, &accept)? {
            Target::File(path) => {
                file_paths.push(path);
                continue;
            }
            Target::Branch(name) => (name, None),
            Target::Commit(hash) => {
                let commit = git2::Oid::from_str(&hash)?;
                let branch = graph::branch_of(&info, commit)
                    .with_context(|| format!("Commit `{arg}` is on no feature branch"))?;
                (branch, Some(commit))
            }
            _ => unreachable!(),
        };
        if target.replace(named).is_some() {
            bail!("`--remote` takes one branch or commit");
        }
    }
    let (branch, commit) = match target {
        Some(target) => target,
        // No branch or commit: every token is a file.
        None => (pick_branch(&repo, &info, &args, &git_args)?, None),
    };

    let (old, new) = pushed::versions(&repo, &info, &branch, commit)?;
    let changes = interdiff::between(&repo, old, new)?;
    // The root is `.`, which no path starts with.
    let among = |f: &String, path: &str| f == "." || Path::new(path).starts_with(f);
    let asked = |path: &&String| file_paths.is_empty() || file_paths.iter().any(|f| among(f, path));
    let conflicts: Vec<&str> = changes
        .conflicts
        .iter()
        .filter(asked)
        .map(String::as_str)
        .collect();
    if !conflicts.is_empty() {
        msg::warn_aside(&format!(
            "The rebase conflicted, so the diff also shows how that was resolved in: `{}`",
            conflicts.join("`, `")
        ));
    }
    let trees = [changes.carried, changes.new].map(|tree| tree.to_string());
    let cmd = ["diff".to_string()].into_iter().chain(trees).collect();
    show(workdir, cmd, git_args, file_paths)
}

/// Ask which branch, among those not hidden: `push` refuses the others. The
/// hint keeps the file tokens and the git options of the invocation.
fn pick_branch(
    repo: &Repository,
    info: &RepoInfo,
    files: &[String],
    git_args: &[String],
) -> Result<String> {
    let hide_pattern = hidden::hide_pattern(repo);
    let names = info.branches.iter().map(|b| b.name.clone());
    let branches: Vec<String> = names
        .filter(|name| !hidden::is_hidden(name, &hide_pattern))
        .collect();
    if branches.is_empty() {
        bail!("No woven branches to compare");
    }
    let files: String = files
        .iter()
        .map(|file| format!(" {}", git::shell_quote(file)))
        .collect();
    let git_args: Vec<&str> = git_args.iter().map(String::as_str).collect();
    let git_args = hunk_select::git_args_suffix(&git_args);
    msg::select(
        "Select branch to compare with what is pushed",
        branches,
        &format!("re-run with: loom diff --remote <branch>{files}{git_args}"),
    )
}

/// Split `left..right`, unless `..` is a path component (`../file`), which
/// makes the token a path.
fn split_range(arg: &str) -> Option<(&str, &str)> {
    let is_path = std::path::Path::new(arg)
        .components()
        .any(|c| c == std::path::Component::ParentDir);
    if is_path { None } else { arg.split_once("..") }
}

/// Resolve a commit reference leniently: tries short ID and direct ref resolution.
/// Falls back to the raw string for refs that can't be resolved (HEAD, tags, etc.)
/// and does not reject merge commits, making it suitable for range endpoints.
fn resolve_ref_leniently(repo: &git2::Repository, arg: &str) -> String {
    match repo::resolve_arg(repo, arg, &[TargetKind::Commit]) {
        Ok(Target::Commit(hash)) => hash,
        _ => arg.to_string(),
    }
}

#[cfg(test)]
#[path = "diff_test.rs"]
mod tests;
