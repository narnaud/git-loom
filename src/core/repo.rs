use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result, bail};
use chrono::DateTime;
use git2::{BranchType, Repository, StatusOptions};

use crate::core::foreign;
use crate::core::gerrit;
use crate::core::msg;
use crate::git;

/// Open a `Repository` by discovering it from the current working directory.
pub fn open_repo() -> Result<Repository> {
    let cwd = std::env::current_dir()?;
    Ok(Repository::discover(cwd)?)
}

/// Return the working directory of the repository, or error if bare.
///
/// `operation` is a verb phrase used in the error message (e.g. "commit", "fold").
pub fn require_workdir<'a>(repo: &'a Repository, operation: &str) -> Result<&'a Path> {
    repo.workdir()
        .with_context(|| format!("Cannot {operation} in bare repository"))
}

pub fn head_oid(repo: &Repository) -> Result<git2::Oid> {
    repo.head()?.target().context("HEAD has no target")
}

/// Whether `oid` is `tip` itself or one of its ancestors.
///
/// `graph_descendant_of` alone is strict: a commit is not its own descendant.
pub fn contains(repo: &Repository, tip: git2::Oid, oid: git2::Oid) -> Result<bool> {
    Ok(tip == oid || repo.graph_descendant_of(tip, oid)?)
}

/// Check if `target` is on the first-parent path from `from` down to `stop`.
///
/// Walks the first-parent chain (skipping merge second-parents) and returns
/// true if `target` is found before reaching `stop`.
pub fn is_on_first_parent_line(
    repo: &Repository,
    from: git2::Oid,
    stop: git2::Oid,
    target: git2::Oid,
) -> Result<bool> {
    let mut current = from;
    let mut visited: HashSet<git2::Oid> = HashSet::new();
    loop {
        if current == stop {
            return Ok(false);
        }
        if !visited.insert(current) {
            bail!("cycle detected in commit graph at {}", current);
        }
        let commit = repo.find_commit(current)?;
        // Follow only the first parent
        let first_parent = match commit.parent_id(0) {
            Ok(oid) => oid,
            Err(_) => return Ok(false), // reached root
        };
        if first_parent == target {
            return Ok(true);
        }
        current = first_parent;
    }
}

/// Return the subject line (first line) of a commit message.
pub fn commit_subject(commit: &git2::Commit) -> String {
    commit.summary().ok().flatten().unwrap_or("").to_string()
}

/// Capture all local branch name→OID mappings for rollback.
pub fn snapshot_branch_refs(repo: &Repository) -> Result<HashMap<String, git2::Oid>> {
    let mut refs = HashMap::new();
    for branch_result in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch_result?;
        if let Some(name) = branch.name()?
            && let Some(oid) = branch.get().target()
        {
            refs.insert(name.to_string(), oid);
        }
    }
    Ok(refs)
}

/// Restore branches to snapshot OIDs, deleting any branches not in the snapshot.
pub fn restore_branch_refs(workdir: &Path, snapshot: &HashMap<String, git2::Oid>) -> Result<()> {
    let repo = Repository::discover(workdir)?;
    let current_branches = snapshot_branch_refs(&repo)?;

    let head_branch = repo
        .head()
        .ok()
        .and_then(|h| h.shorthand().ok().map(|s| s.to_string()));

    let mut failures: Vec<String> = Vec::new();

    for name in current_branches.keys() {
        if !snapshot.contains_key(name)
            && Some(name.as_str()) != head_branch.as_deref()
            && let Err(e) = git::branch_delete(workdir, name)
        {
            failures.push(format!("delete '{}': {}", name, e));
        }
    }

    for (name, oid) in snapshot {
        if Some(name.as_str()) == head_branch.as_deref() {
            continue; // HEAD's branch is handled by reset --hard
        }
        let oid_str = oid.to_string();
        if let Err(e) = git::branch_force_create(workdir, name, &oid_str) {
            failures.push(format!("restore '{}': {}", name, e));
        }
    }

    if !failures.is_empty() {
        msg::warn(&format!(
            "Partial rollback — some branch refs could not be restored:\n{}",
            failures.join("\n")
        ));
    }

    Ok(())
}

pub fn ensure_branch_not_exists(repo: &Repository, name: &str) -> Result<()> {
    if repo.find_branch(name, BranchType::Local).is_ok() {
        bail!("Branch '{name}' already exists");
    }
    Ok(())
}

/// The context depth to display: the argument, else git config
/// `loom.statusContext`, else 1.
pub fn resolve_context(repo: &Repository, arg: Option<usize>) -> usize {
    arg.or_else(|| status_context(repo)).unwrap_or(1)
}

/// Read the default status context depth from git config `loom.statusContext`
/// (spec 001): the number of commits shown at and before the base. Values
/// below 1 and unparsable ones are ignored, leaving the built-in default.
fn status_context(repo: &Repository) -> Option<usize> {
    let depth = repo.config().ok()?.get_i32("loom.statusContext").ok()?;
    usize::try_from(depth).ok().filter(|n| *n >= 1)
}

/// Read git config `loom.pruneGoneBranches`: when true, `loom update` removes
/// merged and gone-upstream local branches without prompting. False if unset.
pub fn prune_gone_branches(repo: &Repository) -> bool {
    repo.config()
        .ok()
        .and_then(|config| config.get_bool("loom.pruneGoneBranches").ok())
        .unwrap_or(false)
}

/// Read git config `loom.tuiTabWidth`: the spaces each tab in a diff of the
/// TUI or the window shows as (spec 020). Values below 1 and unparsable ones are ignored,
/// leaving the built-in default.
pub fn tui_tab_width(repo: &Repository) -> Option<usize> {
    let width = repo.config().ok()?.get_i32("loom.tuiTabWidth").ok()?;
    usize::try_from(width).ok().filter(|n| *n >= 1)
}

/// Read git config `loom.tuiShowDiffPane`: whether the status TUI shows its
/// diff pane, as the last toggle left it (spec 020). Shown if unset or unparsable.
pub fn tui_show_diff_pane(repo: &Repository) -> bool {
    repo.config()
        .ok()
        .and_then(|config| config.get_bool("loom.tuiShowDiffPane").ok())
        .unwrap_or(true)
}

/// Save `loom.tuiShowDiffPane` to the repo's local config.
pub fn set_tui_show_diff_pane(repo: &Repository, shown: bool) -> Result<()> {
    repo.config()?
        .open_level(git2::ConfigLevel::Local)?
        .set_bool("loom.tuiShowDiffPane", shown)?;
    Ok(())
}

/// Extract the local branch name from a remote tracking ref.
///
/// e.g. `"origin/main"` → `"main"`, `"origin/feat/foo"` → `"feat/foo"`.
pub fn upstream_local_branch(upstream_ref: &str) -> String {
    upstream_ref
        .split('/')
        .skip(1)
        .collect::<Vec<_>>()
        .join("/")
}

/// The remote (`.` for a local branch) and the branch name there that the
/// branch `refname` tracks, from `branch.<name>.remote` and `.merge`: a remote
/// name can hold a `/`, so the upstream's shorthand cannot be cut into them.
pub fn upstream_remote_and_branch(repo: &Repository, refname: &str) -> Result<(String, String)> {
    let remote = repo
        .branch_upstream_remote(refname)
        .context("Failed to resolve the upstream remote")?;
    let remote = remote
        .as_str()
        .context("Upstream remote name is not valid UTF-8")?
        .to_string();
    let merge = repo
        .branch_upstream_merge(refname)
        .context("Failed to resolve the upstream branch")?;
    let merge = merge
        .as_str()
        .context("Upstream branch name is not valid UTF-8")?;
    let branch = merge
        .strip_prefix("refs/heads/")
        .unwrap_or(merge)
        .to_string();
    Ok((remote, branch))
}

/// Detect the upstream tracking ref to use for the new integration branch.
///
/// Strategy:
/// 1. On GitHub repos with an "upstream" remote (fork workflow), use it.
/// 2. If the current branch has an upstream, use it (e.g., "origin/main").
/// 3. The upstream of `main_branch`, the main worktree's branch.
/// 4. Otherwise, check each remote's HEAD symref (e.g., refs/remotes/origin/HEAD).
/// 5. Fall back to scanning for common branch names (main, master, develop).
/// 6. If exactly one candidate, use it. If multiple, prompt the user.
pub fn detect_upstream(repo: &Repository, main_branch: Option<&str>) -> Result<String> {
    // On GitHub repos with a fork workflow, prefer the "upstream" remote
    if let Some(upstream) = try_github_upstream(repo) {
        return Ok(upstream);
    }

    // Try the current branch's upstream first
    if let Ok(head) = repo.head()
        && head.is_branch()
        && let Ok(branch_name) = head.shorthand()
        && let Ok(local_branch) = repo.find_branch(branch_name, BranchType::Local)
        && let Ok(upstream) = local_branch.upstream()
        && let Ok(Some(upstream_name)) = upstream.name()
    {
        return Ok(upstream_name.to_string());
    }

    if let Some(branch) = main_branch
        && let Some(upstream) = branch_upstream(repo, branch)
    {
        return Ok(upstream);
    }

    // No upstream on current branch — gather remote candidates
    let candidates = gather_remote_candidates(repo)?;

    match candidates.len() {
        0 => bail!(
            "No remote tracking branches found\n\
             Set up a remote with: `git remote add origin <url>`"
        ),
        1 => Ok(candidates[0].clone()),
        _ => {
            // Prompt the user to pick
            msg::select(
                "Which remote branch should this integration track?",
                candidates,
                "no flag selects the upstream — ask the user, run `git remote set-head <remote> -a`, then re-run: loom init",
            )
        }
    }
}

pub fn branch_upstream(repo: &Repository, branch: &str) -> Option<String> {
    let local = repo.find_branch(branch, BranchType::Local).ok()?;
    let upstream = local.upstream().ok()?;
    upstream.name().ok().flatten().map(str::to_string)
}

/// On GitHub repositories with an "upstream" remote, find its default branch.
///
/// In the fork workflow, "origin" is the user's fork and "upstream" is the
/// original repository. The integration branch should track the original repo.
fn try_github_upstream(repo: &Repository) -> Option<String> {
    // Check if any remote URL points to GitHub
    let remotes = repo.remotes().ok()?;
    let is_github = remotes.iter().flatten().flatten().any(|name| {
        repo.find_remote(name)
            .ok()
            .and_then(|r| r.url().ok().map(|u| u.contains("github.com")))
            .unwrap_or(false)
    });
    if !is_github {
        return None;
    }

    // Check if there's an "upstream" remote
    repo.find_remote("upstream").ok()?;

    // Find the upstream remote's default branch via HEAD symref
    let head_ref = "refs/remotes/upstream/HEAD";
    if let Ok(reference) = repo.find_reference(head_ref)
        && let Ok(resolved) = reference.resolve()
        && let Ok(name) = resolved.shorthand()
    {
        return Some(name.to_string());
    }

    // Fall back to common branch names
    for branch_name in &["main", "master", "develop"] {
        let ref_name = format!("upstream/{}", branch_name);
        if repo.find_branch(&ref_name, BranchType::Remote).is_ok() {
            return Some(ref_name);
        }
    }

    None
}

/// Gather candidate remote tracking branches.
///
/// For each remote, first checks the remote's HEAD symref (e.g., refs/remotes/origin/HEAD)
/// which points to the remote's default branch. Falls back to scanning for common
/// branch names (main, master, develop) if the HEAD symref is not available.
fn gather_remote_candidates(repo: &Repository) -> Result<Vec<String>> {
    let mut candidates = Vec::new();

    let remotes = repo.remotes()?;
    for remote_name in remotes.iter() {
        let Ok(Some(remote_name)) = remote_name else {
            continue;
        };

        // Try the remote's HEAD symref first (e.g., refs/remotes/origin/HEAD → origin/main)
        let head_ref = format!("refs/remotes/{}/HEAD", remote_name);
        if let Ok(reference) = repo.find_reference(&head_ref)
            && let Ok(resolved) = reference.resolve()
            && let Ok(name) = resolved.shorthand()
        {
            candidates.push(name.to_string());
            continue;
        }

        // Fall back to common default branch names
        for branch_name in &["main", "master", "develop"] {
            let ref_name = format!("{}/{}", remote_name, branch_name);
            if repo.find_branch(&ref_name, BranchType::Remote).is_ok() {
                candidates.push(ref_name);
                break; // Use the first match per remote
            }
        }
    }

    Ok(candidates)
}

/// What a target identifier resolved to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A commit (full or partial hash).
    Commit(String),
    Branch(String),
    /// A file path (working tree change).
    File(String),
    /// A file within a specific commit (e.g. short ID `02:0`).
    CommitFile {
        commit: String,
        path: String,
    },
    /// The unstaged working directory (short ID: `zz`).
    Unstaged,
}

impl Target {
    /// Unwrap a `Branch` variant, or bail with a descriptive error.
    pub fn expect_branch(self) -> Result<String> {
        match self {
            Target::Branch(name) => Ok(name),
            Target::Commit(_) => bail!("Target must be a branch, not a commit"),
            Target::File(_) => bail!("Target must be a branch, not a file"),
            Target::Unstaged => bail!("Target must be a branch"),
            Target::CommitFile { .. } => bail!("Target must be a branch, not a commit file"),
        }
    }
}

/// Which kinds of targets `resolve_arg` should try matching.
/// The order in the `accept` slice determines priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    File,
    Branch,
    Commit,
    CommitFile,
    Unstaged,
}

impl std::fmt::Display for TargetKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TargetKind::File => write!(f, "file"),
            TargetKind::Branch => write!(f, "branch"),
            TargetKind::Commit => write!(f, "commit"),
            TargetKind::CommitFile => write!(f, "commit file"),
            TargetKind::Unstaged => write!(f, "unstaged changes"),
        }
    }
}

/// Resolve `branch_arg` to a branch woven into the integration branch.
pub fn resolve_woven_branch(
    repo: &Repository,
    info: &RepoInfo,
    branch_arg: &str,
) -> Result<String> {
    let name = resolve_arg(repo, branch_arg, &[TargetKind::Branch])?.expect_branch()?;
    if info.is_woven(&name) {
        Ok(name)
    } else {
        bail!("Branch '{}' is not woven into the integration branch", name)
    }
}

/// Resolve a user-provided argument to a `Target`.
///
/// Only the resolution strategies for the kinds listed in `accept` are
/// attempted, in the order given.  The first match wins.  If nothing
/// matches, a generic error lists the accepted types.
pub fn resolve_arg(repo: &Repository, arg: &str, accept: &[TargetKind]) -> Result<Target> {
    // Phase 1: direct checks (cheap, no graph building)
    for kind in accept {
        let result = match kind {
            TargetKind::File => try_resolve_file(repo, arg)?,
            TargetKind::Branch => try_resolve_branch(repo, arg)?,
            TargetKind::Commit => try_resolve_commit(repo, arg)?,
            TargetKind::CommitFile | TargetKind::Unstaged => None,
        };
        if let Some(target) = result {
            reject_hash_shadowing_a_short_id(repo, arg, accept, &target)?;
            return Ok(target);
        }
    }

    // Phase 2: shortid resolution (expensive, builds the graph)
    if let Some(target) = try_resolve_shortid(repo, arg, accept)? {
        return Ok(target);
    }

    let types: Vec<_> = accept.iter().map(|k| k.to_string()).collect();
    bail!("'{}' did not resolve to a {}", arg, types.join(" or "))
}

/// Whether `arg` is an abbreviated hash that can also be a persistent ID: 4 to
/// 40 hex characters shaped like letters, naming no ref (Spec 002). Any other
/// hash-shaped argument is git's without a graph build.
pub fn is_hash_and_letter_shaped(repo: &Repository, arg: &str) -> bool {
    (4..=40).contains(&arg.len())
        && arg.bytes().all(|b| b.is_ascii_hexdigit())
        && crate::core::changeid::is_letters(arg)
        && repo.resolve_reference_from_short_name(arg).is_err()
}

/// Spec 002: when git resolved `arg` as an abbreviated hash and the short IDs
/// resolve it to something else, loom cannot know which the user meant and
/// refuses rather than pick. A gather failure (no integration context) leaves
/// git's answer standing: there are no short IDs to collide with.
fn reject_hash_shadowing_a_short_id(
    repo: &Repository,
    arg: &str,
    accept: &[TargetKind],
    target: &Target,
) -> Result<()> {
    let Target::Commit(hash) = target else {
        return Ok(());
    };
    if !is_hash_and_letter_shaped(repo, arg) {
        return Ok(());
    }
    match try_resolve_shortid(repo, arg, accept) {
        Ok(Some(other)) if &other != target => bail!(
            "'{arg}' is ambiguous: a prefix of commit {}'s hash, and the short ID of {}\nUse the full hash, or the commit's Change-Id",
            crate::git::short_hash(hash),
            describe_target(&other)
        ),
        _ => Ok(()),
    }
}

fn describe_target(target: &Target) -> String {
    match target {
        Target::Commit(hash) => format!("commit {}", crate::git::short_hash(hash)),
        Target::Branch(name) => format!("branch `{name}`"),
        Target::File(path) => format!("file `{path}`"),
        Target::CommitFile { commit, path } => {
            format!("file `{path}` of commit {}", crate::git::short_hash(commit))
        }
        Target::Unstaged => "the local changes".to_string(),
    }
}

fn reject_merge_commit(repo: &Repository, oid: git2::Oid) -> Result<()> {
    let commit = repo.find_commit(oid)?;
    if commit.parent_count() > 1 {
        bail!("Cannot operate on a merge commit");
    }
    Ok(())
}

/// Try to resolve `arg` as a file path (absolute or CWD-relative → repo-relative).
fn try_resolve_file(repo: &Repository, arg: &str) -> Result<Option<Target>> {
    let workdir = match repo.workdir() {
        Some(w) => w,
        None => return Ok(None),
    };
    let repo_path = if Path::new(arg).is_absolute() {
        // Like git, an absolute path outside the repo is an error, not a miss.
        abs_to_repo_path(workdir, arg)?
    } else {
        cwd_to_repo_path(repo, arg).unwrap_or_else(|_| arg.to_string())
    };
    let full_path = workdir.join(&repo_path);
    // symlink_metadata, not exists(): a broken symlink is still a file.
    if full_path.symlink_metadata().is_ok() {
        return Ok(Some(Target::File(repo_path)));
    }
    // Check for deleted files (removed from disk but changed vs HEAD)
    let diff = crate::git::diff_head_file(workdir, &repo_path)?;
    if !diff.is_empty() {
        return Ok(Some(Target::File(repo_path)));
    }
    // Staged as new, then deleted: in neither HEAD nor the working tree.
    let status = repo.status_file(Path::new(&repo_path));
    if status.is_ok_and(|status| !status.is_empty()) {
        return Ok(Some(Target::File(repo_path)));
    }
    Ok(None)
}

/// Try to resolve `arg` as a local branch name.
fn try_resolve_branch(repo: &Repository, arg: &str) -> Result<Option<Target>> {
    if let Ok(branch) = repo.find_branch(arg, BranchType::Local) {
        let name = branch
            .name()?
            .context("Branch name is not valid UTF-8")?
            .to_string();
        return Ok(Some(Target::Branch(name)));
    }
    Ok(None)
}

/// Try to resolve `arg` as a git reference (hash, HEAD, tag, etc.).
/// Rejects merge commits. Does NOT resolve local branch names as commits —
/// use `try_resolve_branch` for that.
fn try_resolve_commit(repo: &Repository, arg: &str) -> Result<Option<Target>> {
    // Explicitly exclude local branch names so that branch and commit targets
    // remain distinct when the caller specifies only TargetKind::Commit.
    if repo.find_branch(arg, BranchType::Local).is_ok() {
        return Ok(None);
    }
    if let Ok(obj) = repo.revparse_single(arg)
        && let Ok(commit) = obj.peel_to_commit()
    {
        let oid = commit.id();
        reject_merge_commit(repo, oid)?;
        return Ok(Some(Target::Commit(oid.to_string())));
    }
    Ok(None)
}

/// Try to resolve `arg` via the shortid allocator, but only return
/// results matching one of the `accept` kinds: first an exact displayed ID of
/// any accepted kind, then a persistent commit ID prefix or Change-Id literal
/// (Spec 002). Two passes, so a file or branch whose exact ID is `arg` wins
/// over the commits whose letters merely start with it.
fn try_resolve_shortid(
    repo: &Repository,
    arg: &str,
    accept: &[TargetKind],
) -> Result<Option<Target>> {
    // `<commit>:<n>` names a file inside a commit.
    let commit_file = arg
        .split_once(':')
        .and_then(|(commit, index)| index.parse::<usize>().ok().map(|i| (commit, i)));
    // File short IDs are the only ones that need the working tree scanned;
    // branch and commit IDs are allocated before files, so leaving them out
    // does not shift any ID. Context commits get no short IDs at all.
    let info = gather(
        repo,
        GatherOpts {
            commit_files: commit_file.is_some(),
            context: 0,
            working_changes: accept.contains(&TargetKind::File),
        },
    )?;
    let entities = info.collect_entities();
    let allocator = crate::core::shortid::IdAllocator::new(entities);

    for kind in accept {
        match kind {
            TargetKind::Unstaged => {
                if allocator.get_unstaged() == arg {
                    return Ok(Some(Target::Unstaged));
                }
            }
            TargetKind::Branch => {
                for branch in &info.branches {
                    if allocator.get_branch(&branch.name) == arg {
                        return Ok(Some(Target::Branch(branch.name.clone())));
                    }
                }
            }
            TargetKind::Commit => {
                for commit in &info.commits {
                    if allocator.get_commit(commit.oid) == arg {
                        reject_merge_commit(repo, commit.oid)?;
                        return Ok(Some(Target::Commit(commit.oid.to_string())));
                    }
                }
            }
            TargetKind::File => {
                for file in &info.working_changes {
                    if allocator.get_file(&file.path) == arg || file.path == arg {
                        return Ok(Some(Target::File(file.path.clone())));
                    }
                }
            }
            TargetKind::CommitFile => {
                if let Some((commit_part, index)) = commit_file {
                    for commit in &info.commits {
                        if allocator.get_commit(commit.oid) == commit_part {
                            return commit_file_target(commit, index).map(Some);
                        }
                    }
                }
            }
        }
    }

    let (commit_part, index) = match commit_file {
        Some((commit_part, index)) if accept.contains(&TargetKind::CommitFile) => {
            (commit_part, Some(index))
        }
        None if accept.contains(&TargetKind::Commit) => (arg, None),
        _ => return Ok(None),
    };
    let oid = match allocator.find_persistent(commit_part).as_slice() {
        [] => return Ok(None),
        [oid] => *oid,
        many => bail!(
            "{}",
            ambiguous_commit_message(commit_part, many, &info, &allocator)
        ),
    };
    // The allocator was built from these commits, so a miss is a bug.
    let commit = info
        .commits
        .iter()
        .find(|c| c.oid == oid)
        .context("Resolved commit is missing from the graph")?;
    match index {
        None => Ok(Some(Target::Commit(oid.to_string()))),
        Some(index) => commit_file_target(commit, index).map(Some),
    }
}

fn commit_file_target(commit: &CommitInfo, index: usize) -> Result<Target> {
    match commit.files.get(index) {
        Some(file) => Ok(Target::CommitFile {
            commit: commit.oid.to_string(),
            path: file.path.clone(),
        }),
        None => bail!(
            "Commit has no file at index {}\nRun `loom status -f` to see available IDs",
            index
        ),
    }
}

/// The error for a persistent-ID prefix or Change-Id shared by several
/// commits, listing each so a hidden-branch commit is explainable too.
fn ambiguous_commit_message(
    arg: &str,
    oids: &[git2::Oid],
    info: &RepoInfo,
    allocator: &crate::core::shortid::IdAllocator,
) -> String {
    let mut lines = vec![format!("'{arg}' matches several commits:")];
    for commit in info.commits.iter().filter(|c| oids.contains(&c.oid)) {
        lines.push(format!(
            "  {} {} {}",
            allocator.get_commit(commit.oid),
            commit.short_id,
            commit.message
        ));
    }
    lines.push("Use one of the IDs above".to_string());
    lines.join("\n")
}

/// Convert a user-supplied path — absolute or CWD-relative — to a repo-relative
/// path, the way git accepts either form.
pub fn to_repo_path(repo: &Repository, arg: &str) -> Result<String> {
    if Path::new(arg).is_absolute() {
        let workdir = repo
            .workdir()
            .context("Repository has no working directory")?;
        abs_to_repo_path(workdir, arg)
    } else {
        cwd_to_repo_path(repo, arg)
    }
}

/// Convert an absolute path to a repo-relative path.
///
/// Errors when the path lies outside the repository, like git does.
fn abs_to_repo_path(workdir: &Path, arg: &str) -> Result<String> {
    // Canonicalize both sides so symlinked repo paths still match.  It fails on
    // paths that no longer exist (deleted files), so fall back to the path itself.
    let workdir_canonical =
        std::fs::canonicalize(workdir).unwrap_or_else(|_| workdir.to_path_buf());
    let path = Path::new(arg);
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());

    let rel = canonical
        .strip_prefix(&workdir_canonical)
        .map_err(|_| anyhow::anyhow!("'{}' is outside repository", arg))?;
    Ok(normalize_path(rel))
}

/// Convert a CWD-relative path to a repo-relative path.
///
/// If CWD is `<repo>/src/` and `arg` is `"git.rs"`, returns `"src/git.rs"`.
fn cwd_to_repo_path(repo: &Repository, arg: &str) -> Result<String> {
    let prefix = cwd_relative_to_repo(repo)?;
    Ok(normalize_path(&Path::new(&prefix).join(arg)))
}

/// One spelling per repo-relative path (`./a`, `a/`, `b/../a` become `a`; on
/// Windows `a\\b` becomes `a/b`), so resolved file targets compare equal by
/// string.
/// The repo root itself is `.`, git's spelling for "everything".
fn normalize_path(path: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir if parts.last().is_some_and(|p| p != "..") => {
                parts.pop();
            }
            c => parts.push(c.as_os_str().to_string_lossy().into_owned()),
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// Compute the CWD relative to the repo root as a forward-slash string.
///
/// Returns an empty string when CWD is the repo root.
pub fn cwd_relative_to_repo(repo: &Repository) -> Result<String> {
    let workdir = repo
        .workdir()
        .context("Repository has no working directory")?;
    let cwd = std::env::current_dir()?;
    // Canonicalize both paths to normalize platform-specific representations
    // (e.g., drive letter case and path separator style on Windows).
    let workdir_canonical =
        std::fs::canonicalize(workdir).unwrap_or_else(|_| workdir.to_path_buf());
    let cwd_canonical = std::fs::canonicalize(&cwd).unwrap_or(cwd);
    let rel = cwd_canonical
        .strip_prefix(&workdir_canonical)
        .unwrap_or(std::path::Path::new(""));
    let s = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    Ok(s)
}

/// Convert a repo-relative path to a CWD-relative display string given
/// a pre-computed CWD prefix (as returned by [`cwd_relative_to_repo`]).
///
/// - Empty prefix → path returned unchanged (CWD is repo root).
/// - Path starts with prefix → strip it (file is under CWD).
/// - Otherwise → prepend the appropriate number of `../` components.
pub fn cwd_relative_path(repo_path: &str, cwd_prefix: &str) -> String {
    if cwd_prefix.is_empty() {
        return repo_path.to_string();
    }
    let cwd_parts: Vec<&str> = cwd_prefix.split('/').collect();
    let file_parts: Vec<&str> = repo_path.split('/').collect();
    let common = cwd_parts
        .iter()
        .zip(file_parts.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let ups = cwd_parts.len() - common;
    let remaining = &file_parts[common..];
    let mut result: Vec<&str> = vec![".."; ups];
    result.extend_from_slice(remaining);
    result.join("/")
}

/// Info about the upstream tracking branch and the merge-base with HEAD.
#[derive(Debug, Clone)]
pub struct UpstreamInfo {
    /// Full name of the upstream ref (e.g. "origin/main").
    pub label: String,
    /// The remote it is on: `.` for a local branch. See
    /// [`upstream_remote_and_branch`].
    pub remote: String,
    /// Its branch name on `remote` (e.g. "main").
    pub branch: String,
    pub tip_oid: git2::Oid,
    pub merge_base_oid: git2::Oid,
    /// Short hash of the merge-base commit.
    pub base_short_id: String,
    /// First line of the merge-base commit message.
    pub base_message: String,
    /// Date of the merge-base commit (YYYY-MM-DD).
    pub base_date: String,
    /// How many commits upstream is ahead of the merge-base (0 = up-to-date).
    pub commits_ahead: usize,
}

/// All data needed to render the status: commits between HEAD and the upstream
/// tracking branch, detected feature branches, and working tree status.
#[derive(Debug, Clone)]
pub struct RepoInfo {
    /// Name of the current (integration) branch.
    pub branch_name: String,
    pub upstream: UpstreamInfo,
    /// Non-merge commits in topological order (newest first) between HEAD
    /// and the merge-base. Merge commits are filtered out.
    pub commits: Vec<CommitInfo>,
    /// Local branches whose tip is in the commit range (excluding the
    /// current integration branch).
    pub branches: Vec<BranchInfo>,
    /// Staged and unstaged working tree changes. Empty when gathered via
    /// [`gather_commit_graph`].
    pub working_changes: Vec<FileChange>,
    /// Context commits before the base (for history context display).
    pub context_commits: Vec<ContextCommit>,
    /// The foreign branch owning each pinned commit (Spec 025), which a
    /// parent walk from its tip misses past a merge.
    pub foreign_owners: HashMap<git2::Oid, String>,
}

impl RepoInfo {
    /// Whether `name` is one of the woven feature branches.
    pub fn is_woven(&self, name: &str) -> bool {
        self.branches.iter().any(|b| b.name == name)
    }

    /// Build a list of entities for shortid allocation.
    /// Returns entities in the order: Unstaged, Branches, Commits, Files.
    pub fn collect_entities(&self) -> Vec<crate::core::shortid::Entity> {
        let mut entities = vec![crate::core::shortid::Entity::Unstaged];

        for branch in &self.branches {
            entities.push(crate::core::shortid::Entity::Branch(branch.name.clone()));
        }

        for commit in &self.commits {
            entities.push(crate::core::shortid::Entity::Commit {
                oid: commit.oid,
                change_id: commit.change_id.clone(),
            });
        }

        for file in &self.working_changes {
            entities.push(crate::core::shortid::Entity::File(file.path.clone()));
        }

        entities
    }
}

/// A single non-merge commit in the range upstream..HEAD.
#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub oid: git2::Oid,
    /// Abbreviated hash respecting the repo's core.abbrev setting.
    pub short_id: String,
    /// First line of the commit message.
    pub message: String,
    /// Parent commit OID (None for root commits). Always a single parent
    /// since merge commits are excluded.
    pub parent_oid: Option<git2::Oid>,
    /// Canonical Change-Id from the message trailers, when present (Spec 002).
    pub change_id: Option<String>,
    /// Files changed in this commit (only populated when `-f` is active).
    pub files: Vec<FileChange>,
}

/// Remote tracking status for a feature branch.
#[derive(Debug, Clone)]
pub enum RemoteStatus {
    /// Remote tracking ref exists and local tip matches it.
    Synced,
    /// Remote tracking ref exists but its tip is not the local one: the
    /// branch has commits the remote does not, was rewritten since it was
    /// published, or both. A push sends it either way, so nothing downstream
    /// needs the three cases told apart.
    Different,
    /// Upstream was configured but the remote ref no longer exists.
    Gone,
}

/// A local branch whose tip falls within the upstream..HEAD range.
#[derive(Debug, Clone)]
pub struct BranchInfo {
    pub name: String,
    pub tip_oid: git2::Oid,
    pub remote: Option<RemoteStatus>,
}

/// A context commit shown below the upstream base for history context.
/// These are display-only (no short ID, not actionable).
#[derive(Debug, Clone)]
pub struct ContextCommit {
    pub short_hash: String,
    pub message: String,
    pub date: String,
}

/// A file with staged or unstaged changes in the working tree.
#[derive(Debug, Clone)]
pub struct FileChange {
    pub path: String,
    /// Index (staged) status: ' ', 'A', 'M', 'D', or '?'
    pub index: char,
    /// Worktree (unstaged) status: ' ', 'M', 'D', '?', or '!' (conflict)
    pub worktree: char,
}

/// How success messages name a commit (Spec 019): `` `pop` (1a2b3c4) `` when
/// it has a persistent ID, else `` `1a2b3c4` ``. Never fails, so a message is
/// printed even when the graph cannot be gathered.
pub fn describe_commit(workdir: &Path, hash: &str) -> String {
    let short = crate::git::short_hash(hash);
    match persistent_id(workdir, hash) {
        Some(id) => format!("`{id}` ({short})"),
        None => format!("`{short}`"),
    }
}

/// How success messages name a commit they rewrote (Spec 019):
/// `` `pop` (was: 1a2b3c4, now: 5d6e7f8) `` when it has a persistent ID, else
/// `` `1a2b3c4` (now `5d6e7f8`) ``.
pub fn describe_rewritten(workdir: &Path, old_hash: &str, new_hash: &str) -> String {
    let old = crate::git::short_hash(old_hash);
    let new = crate::git::short_hash(new_hash);
    match persistent_id(workdir, new_hash) {
        Some(id) => format!("`{id}` (was: {old}, now: {new})"),
        None => format!("`{old}` (now `{new}`)"),
    }
}

/// The commit's persistent short ID (Spec 002), if it has one and the graph
/// can be gathered.
pub fn persistent_id(workdir: &Path, hash: &str) -> Option<String> {
    let repo = Repository::discover(workdir).ok()?;
    let oid = repo.revparse_single(hash).ok()?.peel_to_commit().ok()?.id();
    let info = gather_commit_graph(&repo).ok()?;
    let ids = crate::core::shortid::IdAllocator::new(info.collect_entities());
    ids.persistent_commit(oid).map(str::to_string)
}

/// Whether the repo has an integration context: HEAD on a branch that has an
/// upstream. Commands that fall back to plain-git behavior outside such a
/// context check this first, so they can propagate every other failure from
/// [`gather_repo_info`] instead of swallowing it.
pub fn has_integration_context(repo: &Repository) -> bool {
    let Ok(head) = repo.head() else {
        return false;
    };
    if !head.is_branch() {
        return false;
    }
    let Ok(name) = head.shorthand() else {
        return false;
    };
    repo.find_branch(name, BranchType::Local)
        .and_then(|b| b.upstream())
        .is_ok()
}

/// What [`gather`] collects on top of the commit graph. Everything off by
/// default: each extra costs a walk or a full working tree scan.
#[derive(Default, Clone, Copy)]
struct GatherOpts {
    /// List the files each commit touches.
    commit_files: bool,
    /// How many context commits to walk below the merge-base.
    context: usize,
    /// Scan the working tree for staged and unstaged changes.
    working_changes: bool,
}

/// Collect all data needed for the status display: commits from HEAD to the
/// upstream tracking branch, feature branches, and working tree status.
/// `show_files` adds each commit's file list.
pub fn gather_repo_info(repo: &Repository, show_files: bool, context: usize) -> Result<RepoInfo> {
    gather(
        repo,
        GatherOpts {
            commit_files: show_files,
            context,
            working_changes: true,
        },
    )
}

/// [`gather_repo_info`] and the short IDs `loom status` shows, allocated from
/// the full graph so that hiding branches afterwards never shifts an ID.
pub fn gather_status(
    repo: &Repository,
    show_files: bool,
    context: usize,
) -> Result<(RepoInfo, crate::core::shortid::IdAllocator)> {
    let info = gather_repo_info(repo, show_files, context)?;
    let ids = crate::core::shortid::IdAllocator::new(info.collect_entities());
    Ok((info, ids))
}

/// Like [`gather_repo_info`], but skips the working tree scan — `working_changes`
/// comes back empty. For commands that only need the commit graph and would
/// otherwise pay for a full `git status` on every invocation.
///
/// Refuses HEAD on a foreign branch, before any command built on it changes
/// anything (Spec 025).
pub fn gather_commit_graph(repo: &Repository) -> Result<RepoInfo> {
    foreign::refuse_head(repo)?;
    gather(repo, GatherOpts::default())
}

fn gather(repo: &Repository, opts: GatherOpts) -> Result<RepoInfo> {
    let head = repo.head()?;

    if !head.is_branch() {
        bail!("HEAD is detached\nSwitch to an integration branch");
    }

    let head_oid = head.target().context("HEAD does not point to a commit")?;

    let branch_name = head.shorthand().unwrap_or("HEAD").to_string();

    let local_branch = repo
        .find_branch(&branch_name, BranchType::Local)
        .with_context(|| format!("Branch '{}' not found — are you on a branch?", branch_name))?;

    let upstream = local_branch.upstream().with_context(|| {
        format!(
            "Branch '{}' has no upstream tracking branch\n\
             Set one with: git branch --set-upstream-to=<upstream> {}",
            branch_name, branch_name
        )
    })?;

    let upstream_name = upstream
        .name()?
        .context("Upstream branch name is not valid UTF-8")?
        .to_string();
    let head_refname = head.name().context("HEAD ref name is not valid UTF-8")?;
    let (upstream_remote, upstream_branch) = upstream_remote_and_branch(repo, head_refname)?;

    let upstream_oid = upstream
        .get()
        .target()
        .context("Upstream does not point to a commit")?;

    let merge_base_oid = match repo.merge_base(head_oid, upstream_oid) {
        Err(e) if e.code() == git2::ErrorCode::NotFound => bail!(
            "Branch '{}' shares no history with its upstream '{}'\n\
             Set the right one with: git branch --set-upstream-to=<upstream> {}",
            branch_name,
            upstream_name,
            branch_name
        ),
        result => result?,
    };

    let commits = walk_commits(repo, head_oid, merge_base_oid, opts.commit_files)?;
    let commit_set: std::collections::HashSet<git2::Oid> = commits.iter().map(|c| c.oid).collect();
    let mut branches = find_branches_in_range(
        repo,
        &commit_set,
        head_oid,
        &branch_name,
        &UpstreamCounterpart {
            label: upstream_name.clone(),
            branch: upstream_branch.clone(),
            merge_base: merge_base_oid,
        },
    )?;
    let foreign_owners = place_foreign_pins(
        repo,
        &mut branches,
        &branch_name,
        head_oid,
        upstream_oid,
        merge_base_oid,
    )?;
    let working_changes = if opts.working_changes {
        get_working_changes(repo)?
    } else {
        vec![]
    };

    let commits_ahead = count_commits(repo, upstream_oid, merge_base_oid)?;

    let base_commit = repo.find_commit(merge_base_oid)?;
    let base_short_id = base_commit
        .as_object()
        .short_id()?
        .as_str()
        .context("Base commit short_id is not valid UTF-8")?
        .to_string();
    let base_message = commit_subject(&base_commit);
    let base_time = base_commit.time();
    let base_date = format_epoch(base_time.seconds());

    let context_commits = walk_context_commits(repo, merge_base_oid, opts.context)?;

    Ok(RepoInfo {
        branch_name,
        upstream: UpstreamInfo {
            label: upstream_name,
            remote: upstream_remote,
            branch: upstream_branch,
            tip_oid: upstream_oid,
            merge_base_oid,
            base_short_id,
            base_message,
            base_date,
            commits_ahead,
        },
        commits,
        branches,
        working_changes,
        context_commits,
        foreign_owners,
    })
}

pub fn path_has_changes(repo: &Repository, path: &str) -> Result<bool> {
    let mut opts = StatusOptions::new();
    opts.pathspec(path)
        .include_untracked(true)
        .recurse_untracked_dirs(true);

    let statuses = repo.statuses(Some(&mut opts))?;
    Ok(!statuses.is_empty())
}

pub fn get_staged_files(repo: &Repository) -> Result<Vec<String>> {
    let mut opts = StatusOptions::new();
    opts.include_untracked(false);
    let statuses = repo.statuses(Some(&mut opts))?;
    let mut paths = Vec::new();
    for entry in statuses.iter() {
        let status = entry.status();
        if (status.is_index_new()
            || status.is_index_modified()
            || status.is_index_deleted()
            || status.is_index_renamed()
            || status.is_index_typechange())
            && let Ok(path) = entry.path()
        {
            paths.push(path.to_string());
        }
    }
    Ok(paths)
}

/// Resolve a user argument to a file path.
pub fn resolve_file_arg(repo: &Repository, arg: &str) -> Result<String> {
    match resolve_arg(repo, arg, &[TargetKind::File])? {
        Target::File(path) => Ok(path),
        _ => unreachable!(),
    }
}

/// Check that the index has at least one staged change; bail if not.
pub fn verify_has_staged_changes(repo: &Repository) -> Result<()> {
    if get_staged_files(repo)?.is_empty() {
        anyhow::bail!("Nothing to commit");
    }
    Ok(())
}

/// Count the number of commits reachable from `from` but not from `hide`.
fn count_commits(repo: &Repository, from: git2::Oid, hide: git2::Oid) -> Result<usize> {
    if from == hide {
        return Ok(0);
    }
    let mut revwalk = repo.revwalk()?;
    revwalk.push(from)?;
    revwalk.hide(hide)?;
    let mut count = 0usize;
    for oid_result in revwalk {
        oid_result?;
        count += 1;
    }
    Ok(count)
}

/// Walk N-1 commits before the merge-base to provide history context.
/// Returns an empty vec when `count` is 0 or 1 (the base itself is already
/// shown in the upstream section).
fn walk_context_commits(
    repo: &Repository,
    merge_base_oid: git2::Oid,
    count: usize,
) -> Result<Vec<ContextCommit>> {
    if count <= 1 {
        return Ok(vec![]);
    }
    let base_commit = repo.find_commit(merge_base_oid)?;
    let mut commits = Vec::new();
    let mut current = base_commit.parent(0).ok();
    let remaining = count - 1;
    while let Some(commit) = current {
        if commits.len() >= remaining {
            break;
        }
        let short_hash = commit
            .as_object()
            .short_id()?
            .as_str()
            .context("Context commit short_id is not valid UTF-8")?
            .to_string();
        let message = commit_subject(&commit);
        let date = format_epoch(commit.time().seconds());
        commits.push(ContextCommit {
            short_hash,
            message,
            date,
        });
        current = commit.parent(0).ok();
    }
    Ok(commits)
}

/// Format a Unix epoch timestamp as YYYY-MM-DD.
fn format_epoch(epoch: i64) -> String {
    DateTime::from_timestamp(epoch, 0)
        .map(|dt| dt.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "????-??-??".to_string())
}

/// Walk commits from HEAD to the merge-base in topological order,
/// skipping merge commits.
fn walk_commits(
    repo: &Repository,
    head_oid: git2::Oid,
    stop_oid: git2::Oid,
    show_files: bool,
) -> Result<Vec<CommitInfo>> {
    let mut revwalk = repo.revwalk()?;
    revwalk.push(head_oid)?;
    revwalk.hide(stop_oid)?;
    revwalk.set_sorting(git2::Sort::TOPOLOGICAL)?;

    let mut commits = Vec::new();
    for oid_result in revwalk {
        let oid = oid_result?;
        let commit = repo.find_commit(oid)?;
        if commit.parent_count() > 1 {
            continue;
        }
        let short_id = commit
            .as_object()
            .short_id()?
            .as_str()
            .context("Commit short_id is not valid UTF-8")?
            .to_string();
        let message = commit_subject(&commit);
        let change_id = commit
            .message()
            .ok()
            .and_then(crate::core::changeid::from_message);
        let parent_oid = commit.parent_id(0).ok();
        let files = if show_files {
            get_commit_files(repo, &commit)?
        } else {
            vec![]
        };
        commits.push(CommitInfo {
            oid,
            short_id,
            message,
            change_id,
            parent_oid,
            files,
        });
    }

    Ok(commits)
}

pub fn commit_file_paths(repo: &Repository, oid: git2::Oid) -> Result<Vec<String>> {
    let commit = repo.find_commit(oid)?;
    let files = get_commit_files(repo, &commit)?;
    Ok(files.into_iter().map(|f| f.path).collect())
}

/// Get the files changed in a commit by diffing against its parent tree.
/// For root commits (no parent), diffs against an empty tree.
fn get_commit_files(repo: &Repository, commit: &git2::Commit) -> Result<Vec<FileChange>> {
    let commit_tree = commit.tree()?;
    let parent_tree = if commit.parent_count() > 0 {
        Some(commit.parent(0)?.tree()?)
    } else {
        None
    };

    let diff = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&commit_tree), None)?;

    let mut files = Vec::new();
    for delta in diff.deltas() {
        let status = match delta.status() {
            git2::Delta::Added => 'A',
            git2::Delta::Modified => 'M',
            git2::Delta::Deleted => 'D',
            git2::Delta::Renamed => 'R',
            _ => '?',
        };
        let path = delta
            .new_file()
            .path()
            .and_then(|p| p.to_str())
            .unwrap_or("")
            .to_string();
        files.push(FileChange {
            path,
            index: status,
            worktree: ' ',
        });
    }

    Ok(files)
}

/// The integration branch's upstream, whose local counterparts are no
/// feature branch (Spec 001).
pub(crate) struct UpstreamCounterpart {
    /// As `origin/main`.
    label: String,
    /// The upstream's branch, as `main`.
    branch: String,
    merge_base: git2::Oid,
}

impl UpstreamCounterpart {
    /// `integration`'s upstream, `integration` standing at `tip`; None
    /// without one.
    pub(crate) fn of(repo: &Repository, integration: &str, tip: git2::Oid) -> Option<Self> {
        let upstream = repo
            .find_branch(integration, BranchType::Local)
            .ok()?
            .upstream()
            .ok()?;
        let label = upstream.name().ok()??.to_string();
        let (_, branch) =
            upstream_remote_and_branch(repo, &format!("refs/heads/{integration}")).ok()?;
        let merge_base = repo.merge_base(tip, upstream.get().target()?).ok()?;
        Some(Self {
            label,
            branch,
            merge_base,
        })
    }

    /// Whether local branch `name` at `tip` is one: it tracks the upstream
    /// (`main` tracking `origin/main`), or it is named after the upstream's
    /// branch and sits at the merge-base, whatever it tracks.
    pub(crate) fn is(&self, branch: &git2::Branch, name: &str, tip: git2::Oid) -> bool {
        let tracks = branch
            .upstream()
            .ok()
            .is_some_and(|up| up.name().ok().flatten() == Some(self.label.as_str()));
        tracks || (tip == self.merge_base && name == self.branch)
    }
}

/// Find all local branches whose tip is in the commit range or at the
/// merge-base, excluding the current (integration) branch and branches
/// that track the same upstream remote. A foreign branch may end in a merge
/// commit, which the range leaves out: its tip, and a ref at it, count when
/// HEAD holds it and the merge-base does not, wherever the branch forked
/// (Spec 025).
fn find_branches_in_range(
    repo: &Repository,
    commit_set: &std::collections::HashSet<git2::Oid>,
    head_oid: git2::Oid,
    current_branch: &str,
    counterpart: &UpstreamCounterpart,
) -> Result<Vec<BranchInfo>> {
    let merge_base_oid = counterpart.merge_base;
    let foreign_tips: HashSet<git2::Oid> = foreign::foreign_branches(repo)
        .iter()
        .filter_map(|name| repo.refname_to_id(&format!("refs/heads/{name}")).ok())
        .collect();
    let foreign_merge_tip = |tip: git2::Oid| -> Result<bool> {
        Ok(foreign_tips.contains(&tip)
            && repo.find_commit(tip)?.parent_count() > 1
            && repo.graph_descendant_of(head_oid, tip)?
            && !repo.graph_descendant_of(merge_base_oid, tip)?)
    };
    let mut branches = Vec::new();
    for branch_result in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch_result?;
        let Some(name) = branch.name()? else {
            // Skip branches with non-UTF-8 names
            continue;
        };
        let name = name.to_string();
        if name == current_branch {
            continue;
        }
        if let Some(tip_oid) = branch.get().target() {
            if counterpart.is(&branch, &name, tip_oid) {
                continue;
            }
            if commit_set.contains(&tip_oid)
                || tip_oid == merge_base_oid
                || foreign_merge_tip(tip_oid)?
            {
                let remote = detect_remote_status(repo, &branch, tip_oid);
                branches.push(BranchInfo {
                    name,
                    tip_oid,
                    remote,
                });
            }
        }
    }

    Ok(branches)
}

/// Place the pins as the weave sees them (Spec 025): list each foreign
/// branch whose ref moved on past the pin named after it at that pin's tip,
/// and each own ref at a pin's tip, so status, `drop` and `unmerge` find
/// them, and return the owner of every pinned commit. A weave the boundary
/// refuses gets neither.
fn place_foreign_pins(
    repo: &Repository,
    branches: &mut Vec<BranchInfo>,
    branch_name: &str,
    head_oid: git2::Oid,
    upstream_oid: git2::Oid,
    merge_base_oid: git2::Oid,
) -> Result<HashMap<git2::Oid, String>> {
    let mut owners = HashMap::new();
    let refs = foreign::boundary::ForeignRefs::read(repo)?;
    if refs.is_empty() {
        return Ok(owners);
    }
    let integration = foreign::boundary::Integration::new(
        repo,
        branch_name,
        head_oid,
        upstream_oid,
        merge_base_oid,
    )?;
    let Ok(boundary) = foreign::boundary::Boundary::compute(repo, integration, refs) else {
        return Ok(owners);
    };
    for pin in &boundary.pins {
        for oid in &pin.commits {
            if let Some(owner) = boundary.pinned_owner(*oid) {
                owners.insert(*oid, owner.to_string());
            }
        }
        // An own ref at a pin topped by a merge is in no commit range
        // either, once the foreign ref moved on past it.
        for name in pin.foreign_at_tip.iter().chain(&pin.own_at_tip) {
            if branches.iter().any(|b| b.name == *name) {
                continue;
            }
            let Ok(branch) = repo.find_branch(name, BranchType::Local) else {
                continue;
            };
            let Some(local) = branch.get().target() else {
                continue;
            };
            branches.push(BranchInfo {
                name: name.clone(),
                tip_oid: pin.tip,
                remote: detect_remote_status(repo, &branch, local),
            });
        }
    }
    Ok(owners)
}

/// Determine the remote tracking status of a feature branch.
///
/// Returns `None` if the branch has never been pushed.
fn detect_remote_status(
    repo: &Repository,
    branch: &git2::Branch,
    tip_oid: git2::Oid,
) -> Option<RemoteStatus> {
    let Some(upstream) = resolve_upstream(repo, branch) else {
        let name = branch.name().ok()??;
        // A Gerrit review push sets no upstream (Spec 001).
        let revision = repo.config().ok()?.get_string(&gerrit::key(name)).ok()?;
        return Some(if revision == gerrit::CLOSED {
            RemoteStatus::Gone
        } else if revision == tip_oid.to_string() {
            RemoteStatus::Synced
        } else {
            RemoteStatus::Different
        });
    };
    Some(match upstream {
        Upstream::Present(Some(upstream_oid)) if upstream_oid == tip_oid => RemoteStatus::Synced,
        Upstream::Present(_) => RemoteStatus::Different,
        Upstream::Gone => RemoteStatus::Gone,
    })
}

/// How many commits of its own the branch `name`, at `tip_oid`, has that its
/// remote does not. Those `base_oid` reaches, where the integration branch
/// stands on its upstream, are the upstream's: a branch rebased on a newer
/// base has them over its remote too. `None` when it was never pushed, its
/// remote is gone, or what the remote holds is not a commit known here.
#[cfg_attr(not(feature = "gui"), allow(dead_code))]
pub(crate) fn unpushed_commits(
    repo: &Repository,
    name: &str,
    tip_oid: git2::Oid,
    base_oid: git2::Oid,
) -> Option<usize> {
    let branch = repo.find_branch(name, git2::BranchType::Local).ok()?;
    let published = match resolve_upstream(repo, &branch) {
        Some(Upstream::Present(oid)) => oid?,
        Some(Upstream::Gone) => return None,
        // What Gerrit last held of it (Spec 001).
        None => {
            let revision = repo.config().ok()?.get_string(&gerrit::key(name)).ok()?;
            git2::Oid::from_str(&revision).ok()?
        }
    };
    let mut walk = repo.revwalk().ok()?;
    walk.push(tip_oid).ok()?;
    walk.hide(published).ok()?;
    walk.hide(base_oid).ok()?;
    // A walk that fails part-way counts nothing rather than too few.
    walk.try_fold(0, |count, oid| oid.ok().map(|_| count + 1))
}

/// Where a branch's configured upstream stands.
pub(crate) enum Upstream {
    /// The upstream ref exists; holds its target.
    Present(Option<git2::Oid>),
    /// The upstream resolves through its remote's fetch refspecs to a ref
    /// that no longer exists: a fetch pruned it.
    Gone,
}

/// Resolve `branch`'s upstream as Git does; `None` when there is none to track.
///
/// An upstream that does not resolve (unknown remote, no matching refspec) is
/// untracked to Git, not gone. A missing local upstream (remote `.`) is not
/// gone either: no fetch prunes it, so its absence says nothing about whether
/// the work landed (Spec 010).
pub(crate) fn resolve_upstream(repo: &Repository, branch: &git2::Branch) -> Option<Upstream> {
    let refname = branch.get().name().ok()?;
    let upstream_name = repo.branch_upstream_name(refname).ok()?;
    let upstream_name = upstream_name.as_str().ok()?;
    match repo.find_reference(upstream_name) {
        Ok(upstream) => Some(Upstream::Present(upstream.target())),
        Err(e) if e.code() == git2::ErrorCode::NotFound => {
            let remote = repo.branch_upstream_remote(refname).ok()?;
            (remote.as_str().ok() != Some(".")).then_some(Upstream::Gone)
        }
        Err(_) => None,
    }
}

pub(crate) fn get_working_changes(repo: &Repository) -> Result<Vec<FileChange>> {
    get_working_changes_opts(repo, false)
}

/// Like `get_working_changes` but with the option to recurse into untracked directories
/// so that individual files are listed instead of the directory as a single entry.
pub(crate) fn get_working_changes_recurse(repo: &Repository) -> Result<Vec<FileChange>> {
    get_working_changes_opts(repo, true)
}

fn get_working_changes_opts(repo: &Repository, recurse_untracked: bool) -> Result<Vec<FileChange>> {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(recurse_untracked);

    let statuses = repo.statuses(Some(&mut opts))?;
    let mut changes = Vec::new();

    for entry in statuses.iter() {
        let path = match entry.path() {
            Ok(p) => p.to_string(),
            Err(_) => String::from_utf8_lossy(entry.path_bytes()).into_owned(),
        };
        let status = entry.status();

        let index = if status.is_conflicted() {
            '!'
        } else if status.is_index_new() {
            'A'
        } else if status.is_index_modified() || status.is_index_typechange() {
            'M'
        } else if status.is_index_deleted() {
            'D'
        } else if status.is_index_renamed() {
            'R'
        } else if status.is_wt_new() {
            '?'
        } else {
            ' '
        };

        let worktree = if status.is_wt_new() {
            '?'
        } else if status.is_conflicted() {
            '!'
        } else if status.is_wt_modified() || status.is_wt_typechange() {
            'M'
        } else if status.is_wt_deleted() {
            'D'
        } else if status.is_wt_renamed() {
            'R'
        } else {
            ' '
        };

        changes.push(FileChange {
            path,
            index,
            worktree,
        });
    }

    Ok(changes)
}

#[cfg(test)]
#[path = "repo_test.rs"]
mod tests;
