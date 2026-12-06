use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Result, bail};
use git2::{Oid, Repository};
use serde::{Deserialize, Serialize};

use crate::core::diff::{DiffHunk, build_hunk_patch, parse_hunks};
use crate::core::msg;
use crate::core::repo::{self, CommitInfo, RepoInfo};
use crate::core::staging::{self, WorktreeSnapshot};
use crate::core::transaction::{self, LoomState, Resumable, Rollback};
use crate::core::ui;
use crate::core::weave::{self, RebaseOutcome, Weave};
use crate::git;

struct PreRebaseState<'a> {
    saved_head: &'a str,
    saved_refs: &'a HashMap<String, git2::Oid>,
    snapshot: &'a WorktreeSnapshot,
}

impl PreRebaseState<'_> {
    /// Roll back a failure during fixup creation, before any rebase started —
    /// unlike `Rollback::apply_abort()`, which trusts `git rebase --abort
    /// --update-refs` to restore branch refs.
    fn roll_back(&self, workdir: &Path) {
        staging::rollback_to_snapshot(
            workdir,
            self.saved_head,
            Some(self.saved_refs),
            self.snapshot,
        );
    }
}

#[derive(Serialize, Deserialize)]
struct AbsorbContext {
    skipped_patch: Option<String>,
    num_hunks: usize,
    num_files: usize,
    num_commits: usize,
    /// Each fixup's full hash and its target's, so `loom continue` counts the
    /// commits that took nothing; empty in a state saved before it existed.
    #[serde(default)]
    fixup_targets: Vec<(String, String)>,
}

enum HunkAnalysis {
    /// Assigned to a specific in-scope commit.
    Assigned { commit_oid: Oid },
    /// Not absorbable; `reason` says why.
    Skipped { reason: String },
}

enum FileAnalysis {
    /// All hunks assigned to the same commit (whole-file absorb).
    Assigned { commit_oid: Oid },
    /// Hunks split across multiple targets, or some skipped.
    Split {
        hunks: Vec<(DiffHunk, HunkAnalysis)>,
    },
    /// Not absorbable; `reason` says why.
    Skipped { reason: String },
}

/// Planned absorb: which files/hunks go to which commits.
struct AbsorbPlan {
    /// Whole-file assignments: (file_path, target_commit_oid).
    whole_file_assigned: Vec<(String, Oid)>,
    /// Hunk-level assignments: (file_path, target_commit_oid, hunks).
    hunk_assigned: Vec<(String, Oid, Vec<DiffHunk>)>,
    /// Files that could not be absorbed (saved and re-applied after rebase).
    skipped_files: Vec<String>,
    /// One line per file or hunk, assigned or skipped: what dry-run prints.
    lines: Vec<String>,
    num_hunks: usize,
    num_files: usize,
    num_commits: usize,
}

/// Absorb working tree changes into the commits that last touched the affected
/// lines. `git_args` reach the `git commit` of every `fixup!` commit (Spec 021).
pub fn run(dry_run: bool, user_files: Vec<String>, git_args: Vec<String>) -> Result<()> {
    let git_opts: Vec<&str> = git_args.iter().map(String::as_str).collect();
    let repo = repo::open_repo()?;
    let workdir = repo::require_workdir(&repo, "absorb")?;
    let git_dir = repo.path().to_path_buf();
    let info = repo::gather_commit_graph(&repo)?;

    if info.commits.is_empty() {
        bail!("No commits in scope — nothing to absorb into");
    }

    let changed_files = get_changed_files(&repo, workdir, &user_files)?;
    if changed_files.is_empty() {
        bail!("Nothing to absorb — make some changes to tracked files first");
    }

    let weave_graph = Weave::from_repo_with_info(&repo, &info)?;
    let plan = build_plan(&repo, workdir, &info, &changed_files, &weave_graph)?;

    // The TUI has no stdout to print the plan on: it becomes the detail of a
    // confirmation, asked before anything is touched (Spec 020).
    if ui::active() {
        if plan.num_hunks == 0 {
            bail!(
                "No files could be absorbed
{}",
                plan.lines.join(
                    "
"
                )
            );
        }
        let question = format!(
            "Absorb changes from {} file(s) into {} commit(s)?
{}",
            plan.num_files,
            plan.num_commits,
            plan.lines.join(
                "
"
            )
        );
        if !msg::confirm(&question, "")? {
            return Err(msg::cancelled());
        }
        return apply_plan(&repo, workdir, &git_dir, &weave_graph, plan, &git_opts);
    }

    for line in &plan.lines {
        println!("  {}", line);
    }
    if plan.num_hunks == 0 {
        bail!("No files could be absorbed");
    }

    if dry_run {
        println!(
            "\nDry run: would absorb {} hunk(s) from {} file(s) into {} commit(s)",
            plan.num_hunks, plan.num_files, plan.num_commits
        );
        return Ok(());
    }

    apply_plan(&repo, workdir, &git_dir, &weave_graph, plan, &git_opts)
}

/// Analyze changed files and build an absorb plan; one with no hunk is the
/// caller's error, reported after its lines.
fn build_plan(
    repo: &Repository,
    workdir: &Path,
    info: &RepoInfo,
    changed_files: &[String],
    weave_graph: &Weave,
) -> Result<AbsorbPlan> {
    // Foreign commits are never rewritten, so nothing absorbs into them (Spec 025).
    let pinned = weave_graph.pinned_commits();
    let in_scope: HashMap<Oid, &CommitInfo> = info
        .commits
        .iter()
        .filter(|c| !pinned.contains(&c.oid))
        .map(|c| (c.oid, c))
        .collect();
    let commit_to_branch: HashMap<Oid, String> = weave_graph
        .branch_sections
        .iter()
        .flat_map(|s| {
            let name = weave::display_label(&s.label);
            s.commits.iter().map(move |c| (c.oid, name.clone()))
        })
        .collect();

    let mut whole_file_assigned: Vec<(String, Oid)> = Vec::new();
    let mut hunk_assigned: Vec<(String, Oid, Vec<DiffHunk>)> = Vec::new();
    let mut skipped_files: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();

    for file in changed_files {
        match analyze_file(repo, workdir, file, &in_scope)? {
            FileAnalysis::Assigned { commit_oid } => {
                lines.push(format!(
                    "{} -> {}",
                    file,
                    commit_label(commit_oid, &in_scope, &commit_to_branch)
                ));
                whole_file_assigned.push((file.clone(), commit_oid));
            }
            FileAnalysis::Split { hunks } => {
                let total = hunks.len();
                let mut per_commit: HashMap<Oid, Vec<DiffHunk>> = HashMap::new();
                let mut has_skipped = false;

                for (i, (hunk, analysis)) in hunks.into_iter().enumerate() {
                    match analysis {
                        HunkAnalysis::Assigned { commit_oid } => {
                            lines.push(format!(
                                "{} [hunk {}/{}] -> {}",
                                file,
                                i + 1,
                                total,
                                commit_label(commit_oid, &in_scope, &commit_to_branch)
                            ));
                            per_commit.entry(commit_oid).or_default().push(hunk);
                        }
                        HunkAnalysis::Skipped { reason } => {
                            lines.push(format!(
                                "{} [hunk {}/{}] -- skipped ({})",
                                file,
                                i + 1,
                                total,
                                reason
                            ));
                            has_skipped = true;
                        }
                    }
                }

                if has_skipped {
                    skipped_files.push(file.clone());
                }

                for (oid, hunks_for_commit) in per_commit {
                    hunk_assigned.push((file.clone(), oid, hunks_for_commit));
                }
            }
            FileAnalysis::Skipped { reason } => {
                lines.push(format!("{} -- skipped ({})", file, reason));
                skipped_files.push(file.clone());
            }
        }
    }

    let num_hunks: usize = whole_file_assigned.len()
        + hunk_assigned
            .iter()
            .map(|(_, _, hunks)| hunks.len())
            .sum::<usize>();
    let num_commits = whole_file_assigned
        .iter()
        .map(|(_, oid)| *oid)
        .chain(hunk_assigned.iter().map(|(_, oid, _)| *oid))
        .collect::<HashSet<Oid>>()
        .len();
    let num_files = whole_file_assigned
        .iter()
        .map(|(f, _)| f.as_str())
        .chain(hunk_assigned.iter().map(|(f, _, _)| f.as_str()))
        .collect::<HashSet<&str>>()
        .len();

    Ok(AbsorbPlan {
        whole_file_assigned,
        hunk_assigned,
        skipped_files,
        lines,
        num_hunks,
        num_files,
        num_commits,
    })
}

/// Apply an absorb plan: create fixup commits and run the rebase.
/// `pre_graph` is the weave before any fixup commit exists.
fn apply_plan(
    repo: &Repository,
    workdir: &Path,
    git_dir: &Path,
    pre_graph: &Weave,
    plan: AbsorbPlan,
    git_opts: &[&str],
) -> Result<()> {
    // The rollback's reset would overwrite it, with its content in no patch.
    git::refuse_staged_deletions_on_disk(workdir)?;
    let saved_head = repo::head_oid(repo)?.to_string();
    let saved_refs = repo::snapshot_branch_refs(repo)?;

    let mut groups: HashMap<Oid, Vec<String>> = HashMap::new();
    for (file, oid) in &plan.whole_file_assigned {
        groups.entry(*oid).or_default().push(file.clone());
    }
    let mut hunk_groups: HashMap<Oid, Vec<(String, Vec<DiffHunk>)>> = HashMap::new();
    for (path, oid, hunks) in plan.hunk_assigned {
        hunk_groups.entry(oid).or_default().push((path, hunks));
    }

    // Keep non-absorbed staged changes from leaking into fixup commits.
    let absorbed_files: HashSet<&str> = groups
        .values()
        .flatten()
        .map(|s| s.as_str())
        .chain(hunk_groups.values().flatten().map(|(p, _)| p.as_str()))
        .collect();
    let pre_staged = repo::get_staged_files(repo)?;
    let non_absorbed_staged: Vec<&str> = pre_staged
        .iter()
        .filter(|f| !absorbed_files.contains(f.as_str()))
        .map(|s| s.as_str())
        .collect();
    let saved_staged = if non_absorbed_staged.is_empty() {
        String::new()
    } else {
        let patch = git::diff_cached_files(workdir, &non_absorbed_staged)?;
        git::unstage_files(workdir, &non_absorbed_staged)?;
        patch
    };

    // Not `WorktreeSnapshot::take`: the absorbed files are meant to leave
    // the index, so only the non-absorbed part of it is kept.
    let snapshot = WorktreeSnapshot {
        worktree: git::diff_head(workdir)?,
        staged: saved_staged,
    };

    // Refuse an unrewritable target before committing anything: the graph is
    // rebuilt after the fixup commits exist, and bailing there would strand
    // them along with the saved patches.
    for target in groups.keys().chain(hunk_groups.keys()) {
        pre_graph.require_commit(*target)?;
    }

    // Create fixup commits; rolls back to pre-mutation state on any failure.
    let fixup_pairs = create_fixup_commits(
        repo,
        workdir,
        &groups,
        &hunk_groups,
        &PreRebaseState {
            saved_head: &saved_head,
            saved_refs: &saved_refs,
            snapshot: &snapshot,
        },
        git_opts,
    )?;

    // Save diffs for skipped files and restore their working-tree state before the rebase.
    let skipped_patch = save_skipped_patch(workdir, &plan.skipped_files)?;

    let repo2 = Repository::discover(workdir)?;
    let mut graph = Weave::from_repo(&repo2)?;
    for (fixup_oid, target_oid) in &fixup_pairs {
        graph.fixup_commit(*fixup_oid, *target_oid)?;
    }

    // A target dropped as empty takes its `pick` with it and leaves the
    // `fixup` below it to land on whatever git picked before — an upstream
    // commit, in the worst case — while the count below still claims success.
    // One entry per target, not per fixup: several can land on the same commit.
    let targets: Vec<String> = fixup_pairs
        .iter()
        .map(|(_, target)| target.to_string())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();

    let ctx = AbsorbContext {
        skipped_patch: skipped_patch.clone(),
        num_hunks: plan.num_hunks,
        num_files: plan.num_files,
        num_commits: plan.num_commits,
        fixup_targets: fixup_pairs
            .iter()
            .map(|(fixup, target)| (fixup.to_string(), target.to_string()))
            .collect(),
    };
    let state = LoomState {
        command: Resumable::Absorb,
        rollback: Rollback {
            // `git rebase --abort` restores HEAD to after the fixup commits, so
            // reset_hard_to has to go further back to undo them.
            reset_hard_to: saved_head.to_string(),
            saved_staged_patch: snapshot.staged.clone(),
            saved_worktree_patch: snapshot.worktree.clone(),
            ..Default::default()
        },
        context: serde_json::to_value(&ctx)?,
        protect: Vec::new(),
        targets,
        skipped_fixups: Vec::new(),
    };
    transaction::save(git_dir, &state)?;

    let todo = graph.to_todo();
    let base = graph.base_oid.to_string();
    let outcome = weave::run_rebase_protecting(workdir, Some(&base), &todo, state.protected())
        .map_err(|e| transaction::roll_back_failed_rebase(workdir, git_dir, &state, e))?;
    match outcome {
        RebaseOutcome::Completed => {
            git::restore_staged_after_rebase(workdir, &snapshot.staged);
            transaction::delete(git_dir)?;
            post_absorb(
                workdir,
                skipped_patch.as_deref(),
                plan.num_hunks,
                plan.num_files,
                plan.num_commits,
                0,
                0,
            )?;
        }
        RebaseOutcome::Stopped => {
            transaction::warn_paused(workdir, Resumable::Absorb);
        }
        RebaseOutcome::Paused => {
            transaction::warn_paused_at_edit(Some(Resumable::Absorb));
        }
    }

    Ok(())
}

/// Create fixup commits for each whole-file and hunk-level assignment, rolling
/// back to the pre-mutation state on any failure.
/// before returning the error.
fn create_fixup_commits(
    repo: &Repository,
    workdir: &Path,
    groups: &HashMap<Oid, Vec<String>>,
    hunk_groups: &HashMap<Oid, Vec<(String, Vec<DiffHunk>)>>,
    pre_rebase: &PreRebaseState<'_>,
    git_opts: &[&str],
) -> Result<Vec<(Oid, Oid)>> {
    let mut fixup_pairs: Vec<(Oid, Oid)> = Vec::new();

    for (target_oid, files) in groups {
        let file_refs: Vec<&str> = files.iter().map(|s| s.as_str()).collect();
        if let Err(e) = git::stage_files(workdir, &file_refs) {
            pre_rebase.roll_back(workdir);
            return Err(e);
        }
        commit_fixup(
            repo,
            workdir,
            target_oid,
            pre_rebase,
            git_opts,
            &mut fixup_pairs,
        )?;
    }

    for (target_oid, file_hunks) in hunk_groups {
        let mut combined_patch = String::new();
        for (path, hunks) in file_hunks {
            combined_patch.push_str(&build_hunk_patch(path, hunks));
        }
        if let Err(e) = git::apply_cached_patch(workdir, &combined_patch) {
            pre_rebase.roll_back(workdir);
            return Err(e);
        }
        commit_fixup(
            repo,
            workdir,
            target_oid,
            pre_rebase,
            git_opts,
            &mut fixup_pairs,
        )?;
    }

    Ok(fixup_pairs)
}

/// Commit a fixup for `target_oid` (staging already done by the caller) and record the pair.
fn commit_fixup(
    repo: &Repository,
    workdir: &Path,
    target_oid: &Oid,
    pre_rebase: &PreRebaseState<'_>,
    git_opts: &[&str],
    fixup_pairs: &mut Vec<(Oid, Oid)>,
) -> Result<()> {
    let subject = repo
        .find_commit(*target_oid)
        .ok()
        .map(|c| repo::commit_subject(&c))
        .unwrap_or_else(|| target_oid.to_string());
    let msg = format!("fixup! {}", subject);
    if let Err(e) = git::commit_captured(workdir, &msg, git_opts) {
        pre_rebase.roll_back(workdir);
        return Err(e);
    }
    let fixup_hash = git::rev_parse(workdir, "HEAD")?;
    let fixup_oid = git2::Oid::from_str(&fixup_hash)?;
    fixup_pairs.push((fixup_oid, *target_oid));
    Ok(())
}

/// Save diffs for skipped files and restore their working-tree state before the rebase.
fn save_skipped_patch(workdir: &Path, skipped_files: &[String]) -> Result<Option<String>> {
    if skipped_files.is_empty() {
        return Ok(None);
    }
    let refs: Vec<&str> = skipped_files.iter().map(|f| f.as_str()).collect();
    let patch = git::diff_head_files(workdir, &refs)?;
    if patch.trim().is_empty() {
        return Ok(None);
    }
    let _ = git::restore_files_to_head(workdir, &refs);
    Ok(Some(patch))
}

/// Resume an `absorb` operation after a conflict has been resolved.
pub fn after_continue(
    workdir: &Path,
    rollback: &Rollback,
    context: &serde_json::Value,
    skipped_fixups: &[String],
) -> Result<()> {
    let ctx: AbsorbContext = transaction::resume_context(context, Resumable::Absorb)?;
    git::restore_staged_after_rebase(workdir, &rollback.saved_staged_patch);
    let left_out = if ctx.fixup_targets.is_empty() {
        skipped_fixups.len()
    } else {
        commits_left_out(&ctx.fixup_targets, skipped_fixups)
    };
    post_absorb(
        workdir,
        ctx.skipped_patch.as_deref(),
        ctx.num_hunks,
        ctx.num_files,
        ctx.num_commits,
        skipped_fixups.len(),
        left_out,
    )
}

/// Targets every fixup of which was skipped: a commit with a whole-file and a
/// hunk fixup took a change if either landed.
fn commits_left_out(fixup_targets: &[(String, String)], skipped_fixups: &[String]) -> usize {
    let mut landed: HashMap<&str, bool> = HashMap::new();
    for (fixup, target) in fixup_targets {
        let skipped = skipped_fixups.iter().any(|s| git::shas_match(s, fixup));
        *landed.entry(target).or_default() |= !skipped;
    }
    landed.values().filter(|landed| !**landed).count()
}

/// Post-rebase work: re-apply the skipped patch and print the success message.
/// The staged patch goes back before the state file does, so both callers
/// restore it themselves. `kept_out` fixups were skipped by the user's
/// resolution (Spec 014), leaving `left_out` of the commits with nothing, so
/// the count line would overstate what landed.
fn post_absorb(
    workdir: &Path,
    skipped_patch: Option<&str>,
    num_hunks: usize,
    num_files: usize,
    num_commits: usize,
    kept_out: usize,
    left_out: usize,
) -> Result<()> {
    if let Some(patch) = skipped_patch
        && let Err(e) = git::apply_patch(workdir, patch)
    {
        msg::warn(&format!("could not re-apply skipped changes: {e}"));
    }

    if kept_out == 0 {
        msg::success(&format!(
            "Absorbed {} hunk(s) from {} file(s) into {} commit(s)",
            num_hunks, num_files, num_commits
        ));
    } else {
        let absorbed = num_commits.saturating_sub(left_out);
        msg::warn(&if absorbed == 0 {
            format!("Absorbed nothing — your resolution kept {kept_out} change(s) out")
        } else {
            format!(
                "Absorbed into {absorbed} of {num_commits} commit(s) — your resolution kept \
                 {kept_out} change(s) out"
            )
        });
    }

    Ok(())
}

/// Format a commit target label: `abc1234 "message" (branch)`.
fn commit_label(
    commit_oid: Oid,
    in_scope: &HashMap<Oid, &CommitInfo>,
    commit_to_branch: &HashMap<Oid, String>,
) -> String {
    let info = in_scope.get(&commit_oid);
    let short = info
        .map(|c| c.short_id.as_str())
        .unwrap_or_else(|| "???????");
    let message = info.map(|c| c.message.as_str()).unwrap_or("");
    let branch_info = commit_to_branch
        .get(&commit_oid)
        .map(|b| format!(" ({})", b))
        .unwrap_or_default();
    format!("{} \"{}\"{}", short, message, branch_info)
}

/// Determine the list of changed files to analyze.
///
/// When `user_files` is non-empty, each entry may be a file path or a short ID
/// (as shown by `git-loom status`). Short IDs are resolved via `resolve_target`.
fn get_changed_files(
    repo: &Repository,
    workdir: &Path,
    user_files: &[String],
) -> Result<Vec<String>> {
    if user_files.is_empty() {
        let output = git::diff_head_name_only(workdir)?;
        Ok(output
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect())
    } else {
        let mut result = Vec::new();
        for arg in user_files {
            let path = repo::resolve_file_arg(repo, arg)?;
            result.push(path);
        }
        Ok(result)
    }
}

/// Analyze a single file to determine which commit(s) its hunks should be absorbed into.
fn analyze_file(
    repo: &Repository,
    workdir: &Path,
    path: &str,
    in_scope: &HashMap<Oid, &CommitInfo>,
) -> Result<FileAnalysis> {
    if git::diff_head_file_is_binary(workdir, path)? {
        return Ok(FileAnalysis::Skipped {
            reason: "binary file".to_string(),
        });
    }

    let diff = git::diff_head_file(workdir, path)?;

    if diff.is_empty() {
        return Ok(FileAnalysis::Skipped {
            reason: "no changes".to_string(),
        });
    }

    let hunks = parse_hunks(&diff);

    if hunks.is_empty() {
        return Ok(FileAnalysis::Skipped {
            reason: "no hunks".to_string(),
        });
    }

    // Check if all hunks are pure additions
    if hunks.iter().all(|h| h.modified_lines.is_empty()) {
        return Ok(FileAnalysis::Skipped {
            reason: "pure addition".to_string(),
        });
    }

    let blame = match repo.blame_file(std::path::Path::new(path), None) {
        Ok(b) => b,
        Err(_) => {
            return Ok(FileAnalysis::Skipped {
                reason: "new file".to_string(),
            });
        }
    };

    let analyzed: Vec<(DiffHunk, HunkAnalysis)> = hunks
        .into_iter()
        .map(|h| {
            let analysis = analyze_hunk(&blame, &h, in_scope);
            (h, analysis)
        })
        .collect();

    let assigned_oids: HashSet<Oid> = analyzed
        .iter()
        .filter_map(|(_, a)| match a {
            HunkAnalysis::Assigned { commit_oid } => Some(*commit_oid),
            _ => None,
        })
        .collect();

    if assigned_oids.is_empty() {
        // All hunks skipped — pick the first skip reason
        let reason = analyzed
            .first()
            .map(|(_, a)| match a {
                HunkAnalysis::Skipped { reason } => reason.clone(),
                _ => "unknown".to_string(),
            })
            .unwrap_or_else(|| "unknown".to_string());
        return Ok(FileAnalysis::Skipped { reason });
    }

    if assigned_oids.len() == 1 {
        let has_skipped = analyzed
            .iter()
            .any(|(_, a)| matches!(a, HunkAnalysis::Skipped { .. }));
        if !has_skipped {
            // All hunks go to the same commit — whole-file assignment
            return Ok(FileAnalysis::Assigned {
                commit_oid: *assigned_oids.iter().next().unwrap(),
            });
        }
    }

    // Multiple targets or mix of assigned/skipped — split
    Ok(FileAnalysis::Split { hunks: analyzed })
}

/// Analyze a single diff hunk to determine which commit it should be absorbed into.
fn analyze_hunk(
    blame: &git2::Blame<'_>,
    hunk: &DiffHunk,
    in_scope: &HashMap<Oid, &CommitInfo>,
) -> HunkAnalysis {
    if hunk.modified_lines.is_empty() {
        return HunkAnalysis::Skipped {
            reason: "pure addition".to_string(),
        };
    }

    let mut source_commits: HashSet<Oid> = HashSet::new();
    for &line_no in &hunk.modified_lines {
        if let Some(blame_hunk) = blame.get_line(line_no) {
            source_commits.insert(blame_hunk.final_commit_id());
        }
    }

    if source_commits.len() > 1 {
        return HunkAnalysis::Skipped {
            reason: "lines from multiple commits".to_string(),
        };
    }

    let commit_oid = match source_commits.into_iter().next() {
        Some(oid) => oid,
        None => {
            return HunkAnalysis::Skipped {
                reason: "no blame data".to_string(),
            };
        }
    };

    if !in_scope.contains_key(&commit_oid) {
        return HunkAnalysis::Skipped {
            reason: "out of scope".to_string(),
        };
    }

    HunkAnalysis::Assigned { commit_oid }
}

#[cfg(test)]
#[path = "absorb_test.rs"]
mod tests;
