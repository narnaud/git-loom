use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use git2::{BranchType, Oid, Repository};
use serde::{Deserialize, Serialize};

use crate::core::remote;
use crate::core::repo;

use crate::core::agent_mode;
use crate::core::foreign;
use crate::core::foreign::boundary::{
    Boundary, ForeignRef, ForeignRefs, Integration, Pin, Refusal, Tracking,
};
use crate::core::gerrit;
use crate::core::msg;
use crate::core::transaction::{self, LoomState, Resumable, Rollback};
use crate::core::weave::{self, Command, CommitEntry, Weave};
use crate::git::{self, RebaseOutcome};

#[derive(Serialize, Deserialize)]
struct UpdateContext {
    branch_name: String,
    upstream_name: String,
    skip_confirm: bool,
    /// Branches whose every commit was already upstream before the rebase.
    #[serde(default)]
    merged_branches: Vec<String>,
    /// The branch the rebase replaces with its remote version (Spec 010).
    #[serde(default)]
    updated_branch: Option<UpdatedBranch>,
    /// Foreign branch refs to move to their remote heads once the rebase is
    /// done (Spec 025).
    #[serde(default)]
    foreign_moves: Vec<ForeignMove>,
    /// The foreign branches woven here before the update: the only ones it
    /// may offer for removal (Spec 025).
    #[serde(default)]
    woven_foreign: Vec<String>,
    /// HEAD's reflog length when the state was saved, where this update's
    /// rebase starts its entries; `None` in a state saved by an older loom.
    #[serde(default)]
    head_log_len: Option<usize>,
}

/// A foreign branch ref to move from `old` to `new`, its remote head.
#[derive(Serialize, Deserialize, Clone)]
struct ForeignMove {
    name: String,
    old: String,
    new: String,
}

/// A woven branch taking its remote version, as the report names it.
#[derive(Serialize, Deserialize, Clone)]
struct UpdatedBranch {
    name: String,
    /// The remote branch, as `origin/feature`.
    remote: String,
    /// Its tip, which the report names: the rebase gives the branch a new one.
    tip: String,
    /// The branch's own tip before, the way back the report names.
    old_tip: String,
}

/// The branch `loom update <branch>` names, resolved before the fetch.
struct Target {
    name: String,
    /// The remote branch, as `origin/feature`, and its full ref name.
    remote: String,
    remote_ref: String,
    /// Where it is fetched from: the remote, and the branch there, as
    /// `refs/heads/feature`.
    remote_name: String,
    merge_ref: String,
}

/// What taking the remote version did to the graph.
enum Taken {
    Replaced(UpdatedBranch),
    /// The remote is at the local tip already.
    Unchanged,
    /// The new upstream has every remote commit: the section is gone and the
    /// branch is fully merged.
    AllUpstream,
}

/// Update the integration branch by fetching and rebasing from upstream.
pub fn run(branch: Option<String>, skip_confirm: bool) -> Result<()> {
    let repo = repo::open_repo()?;
    let workdir = repo::require_workdir(&repo, "update")?.to_path_buf();
    let git_dir = repo.path().to_path_buf();

    let head = repo.head().context("Failed to get HEAD reference")?;
    if !head.is_branch() {
        bail!("HEAD is detached\nSwitch to an integration branch");
    }
    foreign::refuse_head(&repo)?;

    let branch_name = head
        .shorthand()
        .context("Could not determine current branch name")?
        .to_string();

    let local_branch = repo.find_branch(&branch_name, BranchType::Local)?;
    let upstream = local_branch.upstream().with_context(|| {
        format!(
            "Branch `{}` has no upstream tracking branch\n\
             Run `loom init` to set up an integration branch",
            branch_name
        )
    })?;
    let upstream_name = upstream
        .name()?
        .context("Upstream branch name is not valid UTF-8")?
        .to_string();

    let head_refname = head.name().context("HEAD ref name is not valid UTF-8")?;
    let (upstream_remote, upstream_branch) = repo::upstream_remote_and_branch(&repo, head_refname)?;

    // Resolved before the fetch, so a wrong name costs nothing.
    let target = branch
        .as_deref()
        .map(|arg| resolve_target(&repo, arg))
        .transpose()?;
    // The partition the user wove, before a fetch moves any remote-tracking
    // tip (Spec 025).
    let before = ForeignRefs::read(&repo)?;

    // Fetch with tags, force-update, and prune deleted remote branches. The
    // remote is named explicitly so `--tags` makes the tag refspec explicit and
    // `--prune` only drops tags missing from *this* remote: under
    // `fetch.all = true` a plain `git fetch` would also hit other (typically
    // tagless) remotes and wipe every tag on each run. The spinner covers a slow
    // fetch; git's own summary is printed afterwards so the user can see whether
    // anything was pulled, with `--no-progress` keeping out the transfer noise.
    let spinner = msg::spinner();
    spinner.start("Fetching latest changes...");

    let result = git::run_git_combined(
        &workdir,
        &[
            "fetch",
            "--no-progress",
            "--tags",
            "--force",
            "--prune",
            &upstream_remote,
        ],
    );

    match result {
        Ok(summary) => {
            spinner.stop("Fetched latest changes");
            if !summary.is_empty() {
                msg::human_line(&summary);
            }
        }
        Err(e) => {
            spinner.error("Fetch failed");
            // Under the TUI git may not prompt (Spec 020), so missing
            // credentials are the failure to point at.
            if crate::core::ui::active() {
                return Err(e.context(
                    "Fetch failed\n\
                     If the remote needs credentials, run `loom update` in a terminal, \
                     or set up a credential helper or ssh-agent",
                ));
            }
            return Err(e);
        }
    }

    let push_remote = fetch_push_remote(&repo, &workdir, &upstream_remote);
    if let Some(target) = &target
        && target.remote_name != upstream_remote
        && push_remote.as_ref() != Some(&target.remote_name)
    {
        fetch_target(&workdir, target)?;
    }
    // A foreign section is refreshed from its remote-tracking ref (Spec 025).
    let fetched: Vec<&str> = std::iter::once(upstream_remote.as_str())
        .chain(push_remote.as_deref())
        .collect();
    for remote in foreign_remotes(&repo, &fetched) {
        fetch_branches(&workdir, &remote);
    }

    let repo = git2::Repository::discover(&workdir)?;

    // Rebase onto upstream using the weave model. Plain
    // `git rebase --rebase-merges` preserves merge topology literally, which can
    // place new upstream commits inside a feature branch instead of on the base
    // line; the weave's todo `reset onto` for every branch section, so branches
    // land on the new upstream tip.
    let built = repo::gather_commit_graph(&repo).and_then(|info| {
        let integration = Integration::of_info(&repo, &info)?;
        Weave::from_boundary(&repo, &info, Boundary::compute(&repo, integration, before)?)
    });
    let (todo, merged_branches, updated_branch, foreign_moves, woven_foreign) = match built {
        Ok(mut graph) => {
            let woven_foreign: Vec<String> =
                graph.foreign.refs.iter().map(|r| r.name.clone()).collect();
            let new_upstream_oid = repo
                .revparse_single(&upstream_name)
                .context("Failed to resolve upstream ref")?
                .id();

            let mut foreign_moves = refresh_foreign(&repo, &mut graph, new_upstream_oid)?;

            // The named branch takes its remote version on the refreshed
            // foreign tips, so it goes through the filtering and the rebase
            // like its own.
            let mut updated = None;
            let mut taken_merged = Vec::new();
            if let Some(target) = &target {
                match take_remote_version(&repo, &mut graph, target, new_upstream_oid)? {
                    Taken::Replaced(info) => updated = Some(info),
                    Taken::Unchanged => msg::success(&format!(
                        "Branch `{}` is up to date with `{}`",
                        target.name, target.remote
                    )),
                    Taken::AllUpstream => taken_merged.push(target.name.clone()),
                }
            }

            // Drop branch-section commits already in the new upstream, so their
            // content is not replayed onto a base that already has it.
            let filtered_out = graph.filter_upstream_commits(&repo, &workdir, new_upstream_oid)?;
            // A foreign branch that landed keeps its ref where it was.
            foreign_moves.retain(|m| !filtered_out.contains(&m.name));
            // A remote version the upstream already has in full empties the
            // section: the ref stays where it was, and the branch is merged.
            if updated
                .as_ref()
                .is_some_and(|b| filtered_out.contains(&b.name))
            {
                updated = None;
            }

            // Fully merged branches: every commit was filtered out (merged
            // or cherry-picked), or the tip sits below the merge base with
            // the upstream. The weave only knows tips above the merge base,
            // so ancestry has to find the latter.
            let mut merged = find_branches_merged_upstream(
                &repo,
                &branch_name,
                repo::head_oid(&repo)?,
                graph.base_oid,
                new_upstream_oid,
            )?;
            // The updated branch's old tip may be upstream; its new commits are not.
            merged.retain(|name| updated.as_ref().is_none_or(|b| b.name != *name));
            merged.extend(filtered_out);
            merged.extend(taken_merged);
            // A woven branch started from a local `main` holds its tip, so both
            // tests can find it; it stays loom's to keep (Spec 010).
            merged.retain(|name| *name != upstream_branch);
            merged.sort();
            merged.dedup();
            (
                Some(graph.to_todo()),
                merged,
                updated,
                foreign_moves,
                woven_foreign,
            )
        }
        // A topology Spec 025 refuses: git's rebase is no way out of it.
        Err(e) if e.downcast_ref::<Refusal>().is_some() => return Err(e),
        // Git's own rebase still updates (an octopus merge, Spec 010). The
        // cause line only: the rest is the builder's remedy.
        Err(e) => {
            let cause = e.to_string();
            let cause = cause.lines().next().unwrap_or_default();
            if let Some(target) = &target {
                bail!("Cannot update `{}`: {cause}", target.name);
            }
            // Git's rebase would replay foreign branches like any other.
            if !foreign::foreign_branches(&repo).is_empty() {
                bail!("Cannot update: {cause}\nGit's own rebase would rewrite foreign branches");
            }
            msg::warn(&format!(
                "{cause}\nUpdating with git's own rebase instead: branches already \
                 merged upstream are not offered for removal"
            ));
            (None, Vec::new(), None, Vec::new(), Vec::new())
        }
    };

    // Save rollback state before the rebase
    let ctx = UpdateContext {
        branch_name: branch_name.clone(),
        upstream_name: upstream_name.clone(),
        skip_confirm,
        merged_branches,
        updated_branch,
        foreign_moves,
        woven_foreign,
        head_log_len: Some(repo.reflog("HEAD")?.len()),
    };
    let state = LoomState {
        command: Resumable::Update,
        rollback: Rollback {
            // Restored whichever way the rebase ends (Spec 014).
            saved_staged_patch: git::diff_cached(&workdir)?,
            ..Default::default()
        },
        context: serde_json::to_value(&ctx)?,
        protect: Vec::new(),
        targets: Vec::new(),
        skipped_fixups: Vec::new(),
    };
    transaction::save(&git_dir, &state)?;

    let spinner = msg::spinner();
    spinner.start("Rebasing onto upstream...");

    let outcome = match &todo {
        Some(todo) => crate::core::weave::run_rebase(&workdir, Some(&upstream_name), todo),
        None => git::rebase(&git_dir, &workdir, &upstream_name),
    };

    match outcome {
        Ok(RebaseOutcome::Completed) => {
            spinner.stop("Rebased onto upstream");
            git::restore_staged_after_rebase(&workdir, &state.rollback.saved_staged_patch);
            let repo2 = git2::Repository::discover(&workdir)?;
            // Before the state goes: a `loom continue` after a crash still moves them.
            move_foreign_refs(&workdir, &repo2, &ctx.foreign_moves)?;
            transaction::delete(&git_dir)?;
            post_update(&workdir, &repo2, &ctx)?;
        }
        Ok(RebaseOutcome::Stopped) => {
            spinner.error("Rebase paused");
            transaction::warn_paused(&workdir, Resumable::Update);
        }
        Ok(RebaseOutcome::Paused) => {
            spinner.error("Rebase paused");
            transaction::warn_paused_at_edit(Some(Resumable::Update));
        }
        Err(e) => {
            spinner.error("Rebase failed");
            return Err(transaction::discard_state_after(
                &workdir,
                &git_dir,
                &state.rollback.saved_staged_patch,
                e,
            ));
        }
    }

    Ok(())
}

/// Fetch and prune the push remote when it differs from the integration
/// branch's remote; returns it once fetched.
///
/// In a fork workflow feature branches live on the push remote, which the
/// fetch above never touches: its remote-tracking refs would stay stale and
/// branches deleted on the fork would never show up as gone.
fn fetch_push_remote(
    repo: &git2::Repository,
    workdir: &Path,
    upstream_remote: &str,
) -> Option<String> {
    let remote = remote::fork_push_remote(repo, upstream_remote)?;
    fetch_branches(workdir, &remote).then_some(remote)
}

/// Fetch and prune `remote`'s branches; whether it was fetched. A failure only
/// warns: the integration branch can still be rebased onto its own upstream.
///
/// Only branches are pruned: tags come from the integration remote, which is
/// the authoritative one. `--no-prune-tags` says so explicitly — a user-level
/// `fetch.pruneTags = true` would delete every tag missing from the fork, and
/// the next update's `--tags` fetch would re-add them all.
fn fetch_branches(workdir: &Path, remote: &str) -> bool {
    let spinner = msg::spinner();
    spinner.start(&format!("Fetching `{}`...", remote));

    match git::run_git_combined(
        workdir,
        &[
            "fetch",
            "--no-progress",
            "--prune",
            "--no-prune-tags",
            remote,
        ],
    ) {
        Ok(summary) => {
            spinner.stop(&format!("Fetched `{}`", remote));
            if !summary.is_empty() {
                msg::human_line(&summary);
            }
            true
        }
        Err(_) => {
            spinner.error(&format!(
                "Could not fetch `{}` — branches deleted there are not detected",
                remote
            ));
            false
        }
    }
}

/// The remotes foreign branches track (`branch.<name>.remote`), each once,
/// leaving out `fetched` and the local `.` (Spec 025).
fn foreign_remotes(repo: &Repository, fetched: &[&str]) -> Vec<String> {
    let mut remotes: Vec<String> = foreign::foreign_branches(repo)
        .iter()
        .filter_map(|name| {
            repo::upstream_remote_and_branch(repo, &format!("refs/heads/{name}")).ok()
        })
        .map(|(remote, _)| remote)
        .filter(|remote| remote != "." && !fetched.contains(&remote.as_str()))
        .collect();
    remotes.sort();
    remotes.dedup();
    remotes
}

/// Fetch `target`'s remote branch when no fetch before covered its remote (a
/// third one, or a push remote whose fetch failed): its tracking ref may be
/// stale, and taking it would bring back an old version. Tags come from the
/// integration remote only.
fn fetch_target(workdir: &Path, target: &Target) -> Result<()> {
    let spinner = msg::spinner();
    spinner.start(&format!("Fetching `{}`...", target.remote));
    // Forced: the remote branch may have been rewritten, the case naming it is for.
    let refspec = format!("+{}:{}", target.merge_ref, target.remote_ref);
    match git::run_git_combined(
        workdir,
        &[
            "fetch",
            "--no-progress",
            "--no-tags",
            &target.remote_name,
            &refspec,
        ],
    ) {
        Ok(summary) => {
            spinner.stop(&format!("Fetched `{}`", target.remote));
            if !summary.is_empty() {
                msg::human_line(&summary);
            }
            Ok(())
        }
        Err(e) => {
            spinner.error("Fetch failed");
            Err(e.context(format!("Could not fetch `{}`", target.remote)))
        }
    }
}

/// Resume an `update` operation after a conflict has been resolved.
pub fn after_continue(
    workdir: &Path,
    rollback: &Rollback,
    context: &serde_json::Value,
) -> Result<()> {
    let ctx: UpdateContext = transaction::resume_context(context, Resumable::Update)?;
    // Finishing an update that never rebased would move foreign refs off
    // the own branches stacked on them (Spec 014).
    if landed(workdir, &ctx)? == Some(false) {
        bail!("The update has not landed\nRun `loom abort`, then `loom update` again");
    }
    git::restore_staged_after_rebase(workdir, &rollback.saved_staged_patch);
    let repo = git2::Repository::discover(workdir)?;
    move_foreign_refs(workdir, &repo, &ctx.foreign_moves)?;
    post_update(workdir, &repo, &ctx)
}

/// Refuse `loom abort` of an update whose rebase landed with no rebase left
/// in progress: there is nothing to restore it from (Spec 014).
pub fn refuse_landed_abort(workdir: &Path, context: &serde_json::Value) -> Result<()> {
    let ctx: UpdateContext = transaction::resume_context(context, Resumable::Update)?;
    if landed(workdir, &ctx)? == Some(true) {
        bail!("The update has already landed\nRun `loom continue` to finish it");
    }
    Ok(())
}

/// Whether this update's rebase finished: the first rebase HEAD's reflog
/// records after the state was saved ended returning to the integration
/// branch, not aborted or left for another rebase. The integration tip is no
/// evidence either way: a rebase may finish where it started, and a commit
/// after an abort moves it. `None` when the reflog cannot tell: a state
/// saved by an older loom, or a reflog not kept or cut back since.
fn landed(workdir: &Path, ctx: &UpdateContext) -> Result<Option<bool>> {
    let Some(saved) = ctx.head_log_len else {
        return Ok(None);
    };
    let repo = git2::Repository::discover(workdir)?;
    let reflog = repo.reflog("HEAD")?;
    let Some(added) = reflog
        .len()
        .checked_sub(saved)
        .filter(|_| !reflog.is_empty())
    else {
        return Ok(None);
    };
    // Matched past the `rebase` prefix, which `GIT_REFLOG_ACTION` replaces.
    let finished = format!("(finish): returning to refs/heads/{}", ctx.branch_name);
    let mut started = false;
    // Index 0 is the newest entry: oldest first, from the save on.
    for i in (0..added).rev() {
        let Some(entry) = reflog.get(i) else {
            continue;
        };
        let Ok(Some(message)) = entry.message() else {
            continue;
        };
        if message.contains("(start): ") {
            if started {
                return Ok(Some(false));
            }
            started = true;
        } else if started && message.contains("(abort): ") {
            return Ok(Some(false));
        } else if started && message.ends_with(&finished) {
            return Ok(Some(true));
        }
    }
    Ok(Some(false))
}

/// Post-rebase work: submodule update, upstream reporting, Gerrit state
/// refresh, gone-branch cleanup.
fn post_update(workdir: &Path, repo: &git2::Repository, ctx: &UpdateContext) -> Result<()> {
    if workdir.join(".gitmodules").exists() {
        let spinner = msg::spinner();
        spinner.start("Updating submodules...");

        let result = git::run_git(workdir, &["submodule", "update", "--init", "--recursive"]);

        match result {
            Ok(()) => {
                spinner.stop("Updated submodules");
            }
            Err(e) => {
                spinner.error("Submodule update failed");
                return Err(e);
            }
        }
    }

    msg::success(&format!(
        "Updated branch `{}` with `{}`{}",
        ctx.branch_name,
        ctx.upstream_name,
        commit_blurb(repo, &ctx.upstream_name, None)
    ));
    if let Some(branch) = &ctx.updated_branch {
        msg::success(&format!(
            "Updated branch `{}` with `{}`{}",
            branch.name,
            branch.remote,
            commit_blurb(repo, &branch.tip, Some(&branch.old_tip))
        ));
    }

    refresh_gerrit(workdir, repo);

    // Propose removing local branches that are fully merged upstream or
    // whose remote tracking branch was pruned
    // A gone foreign ref checked out in another worktree stays, as it stays
    // woven here (Spec 025). When the checkouts cannot be listed, the
    // deletion refuses a checked-out one.
    let checked_out: Vec<String> = git::git_worktree::worktree_checkouts(workdir)
        .unwrap_or_default()
        .into_iter()
        .map(|c| c.branch)
        .collect();
    // Each branch is vetted at the tip it has now, and only deleted while
    // still there: one moved while the question was open may hold new work.
    let tips: HashMap<String, Oid> = repo
        .branches(Some(BranchType::Local))?
        .filter_map(|b| b.ok())
        .filter_map(|(b, _)| Some((b.name().ok()??.to_string(), b.get().target()?)))
        .collect();
    // A foreign ref holding commits nothing else holds stays (Spec 025).
    let head = repo::head_oid(repo)?;
    let unpublished = |name: &String| {
        let Some(tip) = tips.get(name) else {
            return true;
        };
        match foreign::refuse_unpublished_at(repo, name, *tip, &[head]) {
            Ok(()) => false,
            Err(e) => {
                msg::warn(&e.to_string());
                true
            }
        }
    };
    // So does one whose merge the update kept, as nothing else held its tip.
    let upstream = repo.revparse_single(&ctx.upstream_name).map(|o| o.id());
    let still_woven = |name: &String| match (&upstream, tips.get(name)) {
        (Ok(upstream), Some(tip)) => {
            repo::contains(repo, head, *tip).unwrap_or(false)
                && !repo::contains(repo, *upstream, *tip).unwrap_or(true)
        }
        _ => false,
    };
    // A foreign branch woven into another integration branch is that one's
    // to offer (Spec 025).
    let elsewhere =
        |name: &String| foreign::is_foreign(repo, name) && !ctx.woven_foreign.contains(name);
    let gone: Vec<String> = find_branches_with_gone_upstream(repo, &ctx.branch_name)?
        .into_iter()
        .filter(|name| !elsewhere(name))
        .filter(|name| {
            !(foreign::is_foreign(repo, name) && (checked_out.contains(name) || still_woven(name)))
        })
        .filter(|name| !unpublished(name))
        .collect();
    // The merged list predates the rebase; a branch may be gone by now
    // (deleted by hand during a conflict pause)
    let merged: Vec<String> = ctx
        .merged_branches
        .iter()
        .filter(|name| !gone.contains(name) && tips.contains_key(*name) && !elsewhere(name))
        .filter(|name| !foreign::is_foreign(repo, name) || local_tip_landed(repo, ctx, name))
        .filter(|name| !unpublished(name))
        .cloned()
        .collect();
    let to_remove: Vec<(&String, Oid)> = merged
        .iter()
        .chain(gone.iter())
        .filter_map(|name| Some((name, *tips.get(name)?)))
        .collect();
    if !to_remove.is_empty() {
        let auto = ctx.skip_confirm || repo::prune_gone_branches(repo);
        // Post-mutation prompt: the pull-rebase already succeeded, so agent
        // mode must not answer `needs_input` (that would imply nothing
        // happened) — skip the optional pruning instead and say how to redo it.
        let ask = !auto && !agent_mode::enabled();
        // The question names the branches itself; listing them again first
        // would print them twice.
        if !ask {
            warn_branch_list(&merged, "fully merged upstream");
            warn_branch_list(&gone, "with a gone upstream");
        }
        let confirmed = if ask {
            // Dismissing the TUI menu is a no: the update itself has landed,
            // and a `Cancelled` would tell the TUI nothing changed.
            match msg::confirm(
                &removal_prompt(&merged, &gone),
                "re-run with: loom update -y",
            ) {
                Err(e) if e.is::<crate::core::ui::Cancelled>() => false,
                answer => answer?,
            }
        } else if !auto {
            msg::warn(
                "Skipped removing branches (agent mode)\n\
                 Re-run with `loom update -y` to remove them",
            );
            false
        } else {
            true
        };
        if confirmed {
            remove_branches(workdir, repo, &to_remove);
        }
    }

    Ok(())
}

/// Delete each branch while it is still at the tip it was vetted at; one
/// that moved since is skipped and reported.
fn remove_branches(workdir: &Path, repo: &Repository, vetted: &[(&String, Oid)]) {
    for (name, tip) in vetted {
        // The tip, so users can revive the branch.
        let short_id = git::short_hash(&tip.to_string()).to_string();
        let now = || repo.refname_to_id(&format!("refs/heads/{name}")).ok();
        match git::branch_delete_at(workdir, name, &tip.to_string()) {
            Ok(()) => msg::success(&format!("Removed branch `{}` (was {})", name, short_id)),
            Err(_) if now().is_some_and(|at| at != *tip) => msg::warn(&format!(
                "Skipped branch `{}` — it moved after it was checked (was {})",
                name, short_id
            )),
            Err(_) => msg::warn(&format!(
                "Skipped branch `{}` — could not delete it (run `loom trace` for the git error)",
                name
            )),
        }
    }
}

/// Whether the upstream holds foreign branch `name`'s local tip. Its section
/// went once its remote tip landed, but the ref may hold more (Spec 025).
fn local_tip_landed(repo: &Repository, ctx: &UpdateContext, name: &str) -> bool {
    let tip = |spec: &str| repo.revparse_single(spec).map(|o| o.id()).ok();
    match (tip(&ctx.upstream_name), tip(&format!("refs/heads/{name}"))) {
        (Some(upstream), Some(local)) => repo::contains(repo, upstream, local).unwrap_or(false),
        _ => false,
    }
}

/// On a Gerrit remote, ask the server what it holds for each feature branch,
/// for the status remote indicator. A failure only warns: the update landed.
fn refresh_gerrit(workdir: &Path, repo: &Repository) {
    // The server and target branch, when the integration remote is Gerrit
    // and loom pushes to it over ssh: no other is queried.
    let gerrit_server = || -> Option<(gerrit::SshServer, String)> {
        let head = repo.head().ok()?;
        let (remote, target_branch) =
            repo::upstream_remote_and_branch(repo, head.name().ok()?).ok()?;
        let integration = remote::integration_remote(repo, &remote).ok()?;
        let remote_type = remote::detect_remote_type(repo, &integration);
        if remote_type != remote::RemoteType::Gerrit {
            return None;
        }
        let push = remote::resolve_push_remote(repo, &integration, &remote_type);
        Some((gerrit::ssh_server(repo, &push)?, target_branch))
    };
    let Some((server, target_branch)) = gerrit_server() else {
        return;
    };
    let spinner = msg::spinner();
    // Nothing to ask when no branch has a Change-Id; saving still forgets
    // what the branches had.
    let result = repo::gather_commit_graph(repo).and_then(|info| {
        let branches = gerrit::branch_change_ids(&info);
        let asked = branches.iter().any(|b| !b.ids.is_empty());
        let changes = if asked {
            spinner.start("Asking Gerrit about the feature branches...");
            gerrit::ask(repo, &server, &target_branch, &branches)?
        } else {
            HashMap::new()
        };
        gerrit::save_all(repo, workdir, &branches, &changes)?;
        Ok(asked)
    });
    match result {
        Ok(true) => spinner.stop("Asked Gerrit about the feature branches"),
        Ok(false) => {}
        Err(e) => {
            spinner.error("Could not ask Gerrit about the feature branches");
            msg::warn(&format!(
                "{e:#}\nThe branches' remote indicators may be out of date"
            ));
        }
    }
}

/// ` (abc1234 subject[, was def5678])` for `spec` and the tip it replaced;
/// empty when `spec` does not resolve, since the message prints either way.
fn commit_blurb(repo: &Repository, spec: &str, was: Option<&str>) -> String {
    repo.revparse_single(spec)
        .ok()
        .and_then(|obj| obj.peel_to_commit().ok())
        .map(|commit| {
            let short_id = git::short_hash(&commit.id().to_string()).to_string();
            let was = was.map_or(String::new(), |old| {
                format!(", was {}", git::short_hash(old))
            });
            format!(" ({} {}{})", short_id, repo::commit_subject(&commit), was)
        })
        .unwrap_or_default()
}

/// `arg`, a branch name or short ID, with its remote branch: refused without
/// an upstream, or with a local one (remote `.`), which no fetch updates.
fn resolve_target(repo: &Repository, arg: &str) -> Result<Target> {
    let name = repo::resolve_arg(repo, arg, &[repo::TargetKind::Branch])?.expect_branch()?;
    if foreign::is_foreign(repo, &name) {
        bail!("Branch `{name}` is foreign: `loom update` follows its remote branch by itself");
    }
    let refname = format!("refs/heads/{name}");
    let text = |buf: Result<git2::Buf, git2::Error>| {
        buf.ok()
            .and_then(|buf| buf.as_str().ok().map(str::to_string))
    };
    let remote_name = text(repo.branch_upstream_remote(&refname));
    if remote_name.as_deref() == Some(".") {
        bail!("Branch `{name}` tracks a local branch, which no fetch updates");
    }
    let (Some(remote_name), Some(merge_ref), Some(remote_ref)) = (
        remote_name,
        text(repo.branch_upstream_merge(&refname)),
        text(repo.branch_upstream_name(&refname)),
    ) else {
        bail!(
            "Branch `{name}` has no upstream branch\n\
             Set one with `git branch --set-upstream-to=<remote>/<branch> {name}`"
        );
    };
    let remote = remote_ref
        .strip_prefix("refs/remotes/")
        .unwrap_or(&remote_ref)
        .to_string();
    Ok(Target {
        name,
        remote,
        remote_ref,
        remote_name,
        merge_ref,
    })
}

/// Replace `target`'s section with its remote branch's commits, those the new
/// upstream lacks, oldest first (Spec 010). Refused, before anything is
/// rewritten, for a branch the remote's commits could not stand in for.
fn take_remote_version(
    repo: &Repository,
    graph: &mut Weave,
    target: &Target,
    upstream_oid: Oid,
) -> Result<Taken> {
    let name = target.name.as_str();
    let local_tip = repo
        .find_branch(name, BranchType::Local)?
        .get()
        .target()
        .with_context(|| format!("Branch `{name}` has no commit"))?;
    let remote_tip = match repo.find_reference(&target.remote_ref) {
        Ok(reference) => reference
            .target()
            .with_context(|| format!("`{}` is not a branch", target.remote))?,
        Err(e) if e.code() == git2::ErrorCode::NotFound => {
            bail!("`{}` is gone: the remote no longer has it", target.remote)
        }
        Err(e) => return Err(e.into()),
    };
    if graph.is_inner_branch(name) {
        let why = match graph.inner_branch_keeper(name) {
            Some(keeper) => format!("branch `{keeper}` is stacked on it"),
            None => "commits of a branch deleted locally sit on it".to_string(),
        };
        bail!("Cannot update `{name}`: {why}");
    }
    // An own ref at a foreign tip shares the pin, not commits: it is stacked
    // on it (Spec 025).
    let at_pin = graph.pin_holding_own(name).is_some();
    if !at_pin {
        let others = graph.other_refs_in_section(name).with_context(|| {
            format!(
                "Branch `{name}` is not woven into the integration branch\n\
                 Update it with git: `git branch -f {name} {}`",
                target.remote
            )
        })?;
        if !others.is_empty() {
            bail!(
                "Cannot update `{name}`: it shares commits with {}",
                weave::describe_branches(&others)
            );
        }
    }
    // Checked before the tips are compared: a remote at the local tip still
    // lacks a foreign tip the refresh moved the branch onto.
    let floor = foreign_floor(repo, graph, target, remote_tip)?;
    if remote_tip == local_tip {
        return Ok(Taken::Unchanged);
    }
    let hide: Vec<Oid> = floor.into_iter().chain([upstream_oid]).collect();
    let (commits, has_merge) = commits_not_in(repo, remote_tip, &hide)?;
    if has_merge {
        bail!(
            "Cannot update `{name}`: `{}` carries a merge commit",
            target.remote
        );
    }
    if at_pin {
        // Nothing of its own above the tip: the ref stays with it.
        if commits.is_empty() || !graph.stack_on_pin(name, commits) {
            return Ok(Taken::Unchanged);
        }
    } else if commits.is_empty() {
        if !graph.drop_branch(name) {
            bail!("Branch `{name}` is not woven into the integration branch");
        }
        return Ok(Taken::AllUpstream);
    } else if !graph.replace_branch_commits(name, commits) {
        bail!("Cannot update `{name}`: its section carries another ref");
    }
    Ok(Taken::Replaced(UpdatedBranch {
        name: name.to_string(),
        remote: target.remote.clone(),
        tip: remote_tip.to_string(),
        old_tip: local_tip.to_string(),
    }))
}

/// The refreshed foreign tip `target`'s section is stacked on, which its
/// remote branch must be stacked on too; refused otherwise, and for an
/// unstacked section whose remote holds foreign commits (Spec 025).
fn foreign_floor(
    repo: &Repository,
    graph: &Weave,
    target: &Target,
    remote_tip: Oid,
) -> Result<Option<Oid>> {
    let name = target.name.as_str();
    let floor = match graph.pin_holding_own(name) {
        Some(idx) => Some(&graph.branch_sections[idx]),
        None => graph
            .branch_sections
            .iter()
            .find(|s| s.branch_names.iter().any(|n| n == name))
            .and_then(|s| match &s.reset_target {
                weave::ResetTarget::Section(label) => {
                    graph.branch_sections.iter().find(|p| p.label == *label)
                }
                weave::ResetTarget::Onto => None,
            }),
    }
    .and_then(|p| Some((p.pinned_tip?, p.label.as_str())));
    let Some((floor, label)) = floor else {
        // The boundary predates the refresh; a repinned section holds the rest.
        let repinned = graph.pinned_commits();
        let mut walk = repo.revwalk()?;
        walk.push(remote_tip)?;
        walk.hide(graph.foreign.integration.base)?;
        walk.hide(graph.foreign.integration.upstream)?;
        for oid in walk {
            let oid = oid?;
            if graph.foreign.is_held(oid) || graph.foreign.is_pinned(oid) || repinned.contains(&oid)
            {
                let owner = graph
                    .foreign
                    .owner_of(repo, oid)
                    .or_else(|| graph.pinned_owner(oid).map(str::to_string))
                    .unwrap_or_default();
                bail!(
                    "Cannot update `{name}`: `{}` holds commits of foreign branch `{owner}`",
                    target.remote
                );
            }
        }
        return Ok(None);
    };
    let mut at = Some(remote_tip);
    while let Some(oid) = at {
        if graph.foreign.is_held(oid) || repo::contains(repo, floor, oid)? {
            break;
        }
        at = repo.find_commit(oid)?.parent_id(0).ok();
    }
    if at != Some(floor) {
        // A repinned tip is new to the boundary; its section's label is its owner.
        let owner = graph
            .foreign
            .pinned_owner(floor)
            .map_or_else(|| weave::display_label(label), str::to_string);
        bail!(
            "Cannot update `{name}`: `{}` is not stacked on foreign branch `{owner}`'s tip",
            target.remote
        );
    }
    Ok(Some(floor))
}

/// What following its remote branch does to one foreign ref at a pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Follow {
    /// Stays at the pin, or catches up with it.
    Stay,
    Gone,
    /// Its remote branch's new tip, which the new upstream holds: the
    /// section goes, the ref stays.
    Landed(Oid),
    /// Moves to its remote branch's new tip.
    To(Oid),
}

/// Refresh each foreign branch's following pin from the remote branch of
/// every marked ref at it (Spec 025). Returns the ref moves to make once the
/// rebase has landed.
fn refresh_foreign(
    repo: &Repository,
    graph: &mut Weave,
    upstream_oid: Oid,
) -> Result<Vec<ForeignMove>> {
    let after = ForeignRefs::read(repo)?;
    let checked_out: Vec<String> = match repo.workdir() {
        Some(workdir) => git::git_worktree::worktree_checkouts(workdir)?
            .into_iter()
            .map(|c| c.branch)
            .collect(),
        None => Vec::new(),
    };
    let pins: Vec<Pin> = graph
        .foreign
        .pins
        .iter()
        .filter(|p| p.refresh)
        .cloned()
        .collect();
    let mut moves = Vec::new();
    for pin in pins {
        let mut names = vec![pin.owner.clone()];
        names.extend(
            pin.foreign_at_tip
                .iter()
                .filter(|n| **n != pin.owner)
                .cloned(),
        );
        let mut follows = Vec::new();
        for name in names {
            let Some(before) = graph.foreign.refs.get(&name).cloned() else {
                continue;
            };
            let Some(now) = after.get(&name) else {
                continue;
            };
            let follow = follow(repo, graph, &pin, &before, now, &checked_out, upstream_oid)?;
            if follow == Follow::Stay
                && before.local != pin.tip
                && repo::contains(repo, pin.tip, before.local)?
            {
                // A ref the move skipped, or that went back, catches up: a
                // fast forward, which loses nothing.
                moves.push(ForeignMove {
                    name: name.clone(),
                    old: before.local.to_string(),
                    new: pin.tip.to_string(),
                });
            }
            follows.push((name, before.local, follow));
        }
        let Some(remote) = shared_follow(&follows)? else {
            if !follows.is_empty()
                && follows.iter().all(|(_, _, f)| *f == Follow::Gone)
                && leaves_safely(repo, graph, &pin, &[], &[])?
            {
                let dropped = graph.drop_pinned_section(&pin.owner);
                debug_assert!(dropped, "a refresh pin has a section");
            }
            continue;
        };
        // Repinned at a landed tip, the section is filtered out as merged.
        let landed = follows
            .iter()
            .all(|(_, _, f)| matches!(f, Follow::Landed(_)));
        if landed && !leaves_safely(repo, graph, &pin, &[], &[])? {
            continue;
        }
        if !landed {
            // The merged tip may hold more than the refs that follow, which
            // move off it: what their remote branches held before the
            // fetch may go, as for the refs themselves.
            let moving: Vec<String> = follows.iter().map(|(name, _, _)| name.clone()).collect();
            let published: Vec<Oid> = moving
                .iter()
                .filter_map(|name| match graph.foreign.refs.get(name)?.upstream {
                    Tracking::At(tip) => Some(tip),
                    _ => None,
                })
                .collect();
            if !leaves_safely(repo, graph, &pin, &moving, &published)? {
                continue;
            }
            for (name, local, _) in &follows {
                moves.push(ForeignMove {
                    name: name.clone(),
                    old: local.to_string(),
                    new: remote.to_string(),
                });
            }
        }
        let name = pin.owner.as_str();
        let colocated: Vec<String> = graph
            .section_branch_names(name)
            .iter()
            .filter(|n| !graph.foreign.refs.is_foreign(n))
            .cloned()
            .collect();
        let commits = foreign::boundary::pinned_section_commits(repo, remote, &[upstream_oid])?;
        // An own ref co-located with the tip is stacked on it: it follows
        // the tip, as an own section does.
        let repinned = graph.repin_branch(name, remote, commits, colocated);
        debug_assert!(repinned, "a refresh pin has a pinned section");
    }
    Ok(moves)
}

/// What following its remote branch does to foreign ref `before` (`now`
/// after the fetch) at `pin`; warns for a ref that stays though its remote
/// branch moved.
fn follow(
    repo: &Repository,
    graph: &Weave,
    pin: &Pin,
    before: &ForeignRef,
    now: &ForeignRef,
    checked_out: &[String],
    upstream_oid: Oid,
) -> Result<Follow> {
    let name = before.name.as_str();
    let gone = now.upstream == Tracking::Gone;
    let remote = match now.upstream {
        Tracking::At(remote) if !repo::contains(repo, pin.tip, remote)? => Some(remote),
        _ => None,
    };
    if checked_out.iter().any(|c| c == name) {
        if gone || remote.is_some() {
            msg::warn(&format!(
                "Branch `{name}` is checked out in another worktree; \
                 not following its remote branch"
            ));
        }
        return Ok(Follow::Stay);
    }
    if gone {
        return Ok(Follow::Gone);
    }
    let Some(remote) = remote else {
        return Ok(Follow::Stay);
    };
    // The local ref may hold more: it stays where it is (Spec 025).
    if repo::contains(repo, upstream_oid, remote)? {
        return Ok(Follow::Landed(remote));
    }
    graph
        .foreign
        .check_new_tip(repo, name, remote, &[pin.tip, upstream_oid])?;
    // The move would lose what neither its remote branch, before or after
    // the fetch, nor any other remote-tracking ref holds.
    let published_before: Vec<Oid> = match before.upstream {
        Tracking::At(tip) => vec![tip],
        _ => Vec::new(),
    };
    if foreign::unpublished(repo, before.local, &published_before)? > 0 {
        msg::warn(&format!(
            "Branch `{name}` has commits its remote branch lacks; \
             not following its remote branch"
        ));
        return Ok(Follow::Stay);
    }
    Ok(Follow::To(remote))
}

/// Whether `pin` may leave the weave, or give way to a new remote tip: a ref
/// the update leaves alone still reaches its tip once the rebase lands (a
/// remote-tracking ref, `published`, a foreign ref but those `moving` off
/// it, or a local branch HEAD does not weave). Warns when none does: the pin
/// stays rather than lose the colleague's commits (Spec 025).
fn leaves_safely(
    repo: &Repository,
    graph: &Weave,
    pin: &Pin,
    moving: &[String],
    published: &[Oid],
) -> Result<bool> {
    let integration = &graph.foreign.integration;
    let mut walk = repo.revwalk()?;
    walk.push(pin.tip)?;
    walk.hide_glob("refs/remotes")?;
    for tip in published {
        walk.hide(*tip)?;
    }
    for branch in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch?;
        let (Some(name), Some(at)) = (branch.name()?, branch.get().target()) else {
            continue;
        };
        let rewritten = name == integration.branch
            || moving.iter().any(|m| m == name)
            || (!foreign::is_foreign(repo, name)
                && repo::contains(repo, integration.tip, at)?
                && !repo::contains(repo, integration.base, at)?);
        if !rewritten {
            walk.hide(at)?;
        }
    }
    if walk.next().is_none() {
        return Ok(true);
    }
    msg::warn(&format!(
        "Nothing but `{}` holds foreign branch `{}`'s merged tip {}; kept it merged",
        integration.branch,
        pin.owner,
        git::short_hash(&pin.tip.to_string())
    ));
    Ok(false)
}

/// The tip every marked ref at one pin follows its remote branch to, if any
/// does. A shared pin is never split: refused when the refs at it go
/// different ways (Spec 025).
fn shared_follow(follows: &[(String, Oid, Follow)]) -> Result<Option<Oid>> {
    let tip = |f: &Follow| match f {
        Follow::To(remote) | Follow::Landed(remote) => Some(*remote),
        Follow::Stay | Follow::Gone => None,
    };
    let Some((first, remote)) = follows
        .iter()
        .find_map(|(name, _, f)| tip(f).map(|remote| (name, remote)))
    else {
        return Ok(None);
    };
    if let Some((other, _, _)) = follows.iter().find(|(_, _, f)| tip(f) != Some(remote)) {
        bail!(
            "Cannot update: foreign branches `{first}` and `{other}` share a tip, \
             and their remote branches went different ways\n\
             Drop one of them first (`loom drop {other}`)"
        );
    }
    Ok(Some(remote))
}

/// Move each foreign branch ref to its remote head, unless it left `old`
/// (`update-ref`'s old value) or is checked out elsewhere. One already there
/// (a move done before a crash), or whose head HEAD does not merge (no
/// rebase landed), is left as is. Moves nothing when the checkouts cannot
/// be listed: `update-ref` bypasses git's checked-out guard.
fn move_foreign_refs(workdir: &Path, repo: &Repository, moves: &[ForeignMove]) -> Result<()> {
    if moves.is_empty() {
        return Ok(());
    }
    let checked_out: Vec<String> = git::git_worktree::worktree_checkouts(workdir)?
        .into_iter()
        .map(|c| c.branch)
        .collect();
    let head = repo::head_oid(repo).ok();
    for m in moves {
        let refname = format!("refs/heads/{}", m.name);
        if repo
            .refname_to_id(&refname)
            .is_ok_and(|at| at.to_string() == m.new)
        {
            continue;
        }
        let landed = match (head, Oid::from_str(&m.new)) {
            (Some(head), Ok(new)) => repo::contains(repo, head, new).unwrap_or(false),
            _ => false,
        };
        if !landed {
            continue;
        }
        let at = || {
            repo.revparse_single(&refname)
                .map(|o| git::short_hash(&o.id().to_string()).to_string())
                .unwrap_or_default()
        };
        if checked_out.contains(&m.name) {
            msg::warn(&format!(
                "Branch `{}` is checked out in another worktree; left at {}",
                m.name,
                at()
            ));
        } else if git::run_git(workdir, &["update-ref", &refname, &m.new, &m.old]).is_ok() {
            msg::success(&format!(
                "Updated foreign branch `{}`{}",
                m.name,
                commit_blurb(repo, &m.new, Some(&m.old))
            ));
        } else {
            msg::warn(&format!(
                "Branch `{}` moved during the update; left at {}",
                m.name,
                at()
            ));
        }
    }
    Ok(())
}

/// Non-merge commits of `tip` not in `hide`, oldest first, as a section's
/// picks, and whether a merge was among them.
fn commits_not_in(repo: &Repository, tip: Oid, hide: &[Oid]) -> Result<(Vec<CommitEntry>, bool)> {
    let mut walk = repo.revwalk()?;
    walk.push(tip)?;
    for oid in hide {
        walk.hide(*oid)?;
    }
    walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::REVERSE)?;
    let mut commits = Vec::new();
    let mut has_merge = false;
    for oid in walk {
        let commit = repo.find_commit(oid?)?;
        if commit.parent_count() > 1 {
            has_merge = true;
        } else {
            commits.push(CommitEntry {
                oid: commit.id(),
                message: repo::commit_subject(&commit),
                command: Command::Pick,
                update_refs: Vec::new(),
            });
        }
    }
    Ok((commits, has_merge))
}

/// The cleanup question, naming every branch and why it goes: under the TUI
/// it is a menu, away from the log any warning would land in (Spec 020). One
/// branch per detail line, since the menu's help box does not wrap.
fn removal_prompt(merged: &[String], gone: &[String]) -> String {
    let mut prompt = match merged.len() + gone.len() {
        1 => "Remove local branch?".to_string(),
        count => format!("Remove {} local branches?", count),
    };
    let reasons = merged
        .iter()
        .map(|name| (name, "fully merged upstream"))
        .chain(gone.iter().map(|name| (name, "upstream gone")));
    for (name, why) in reasons {
        prompt.push_str(&format!("\n`{}`: {}", name, why));
    }
    prompt
}

/// Warn with the branch names listed one per line. Silent for an empty list.
fn warn_branch_list(names: &[String], what: &str) {
    if names.is_empty() {
        return;
    }
    let mut warn_msg = format!(
        "{} local {} {}:",
        names.len(),
        if names.len() == 1 {
            "branch"
        } else {
            "branches"
        },
        what
    );
    for name in names {
        warn_msg.push('\n');
        warn_msg.push_str(name);
    }
    msg::warn(&warn_msg);
}

/// Find local branches woven into the integration branch whose tip the new
/// upstream already contains.
///
/// Only branches reachable from `head_oid` and above `base_oid` (the
/// integration base) count. Below that point lies upstream history, where a
/// branch like a local `main` is not loom's to remove.
fn find_branches_merged_upstream(
    repo: &git2::Repository,
    current_branch: &str,
    head_oid: git2::Oid,
    base_oid: git2::Oid,
    upstream_oid: git2::Oid,
) -> Result<Vec<String>> {
    let contains = |tip, oid| repo::contains(repo, tip, oid);

    let mut merged = Vec::new();
    for branch_result in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch_result?;
        let Some(name) = branch.name()? else {
            continue;
        };
        if name == current_branch {
            continue;
        }
        let Some(tip) = branch.get().target() else {
            continue;
        };
        if !contains(base_oid, tip)? && contains(upstream_oid, tip)? && contains(head_oid, tip)? {
            merged.push(name.to_string());
        }
    }
    Ok(merged)
}

/// Find local branches whose upstream a fetch pruned (`repo::resolve_upstream`).
fn find_branches_with_gone_upstream(
    repo: &git2::Repository,
    current_branch: &str,
) -> Result<Vec<String>> {
    let mut gone = Vec::new();
    for branch_result in repo.branches(Some(BranchType::Local))? {
        let (branch, _) = branch_result?;
        let Some(name) = branch.name()? else {
            continue;
        };
        if name != current_branch
            && matches!(
                repo::resolve_upstream(repo, &branch),
                Some(repo::Upstream::Gone)
            )
        {
            gone.push(name.to_string());
        }
    }
    Ok(gone)
}

#[cfg(test)]
#[path = "update_test.rs"]
mod tests;
