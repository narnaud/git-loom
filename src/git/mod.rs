pub mod git_apply;
pub mod git_branch;
pub mod git_commit;
pub mod git_diff;
pub mod git_merge;
pub mod git_mtime;
pub mod git_rebase;
pub mod git_worktree;
pub mod raw_text;

pub use git_apply::{
    Replay, apply_cached_patch, apply_cached_patch_reverse, apply_patch, apply_patch_reverse,
    apply_patch_to_worktree, apply_patch_with_index, apply_patch_with_index_reverse,
    find_saved_patch, patch_is_applied, replay_patch_three_way, restore_loom_unstaged,
    restore_or_park_after_abort, restore_staged_after_rebase, restore_staged_patch, save_or_warn,
    save_patch_aside,
};
pub use git_branch::{
    branch_create, branch_delete, branch_force_create, branch_rename, branch_switch,
    branch_switch_create_tracking, branch_switch_detach, branch_validate_name,
};
pub use git_commit::{
    commit_amend, commit_amend_message_unverified, commit_amend_no_edit, commit_captured,
    commit_empty_copy_of, commit_opts, commit_opts_retrying, reset_hard, reset_mixed, reset_soft,
    retry_after_hook_fixes, stage_all, stage_all_opts, stage_files, stage_files_opts, stage_from,
    stage_path,
};
pub use git_diff::{
    FileDiffs, diff_by_file, diff_cached, diff_cached_by_file, diff_cached_display,
    diff_cached_files, diff_cached_without_submodules, diff_commit, diff_commit_by_file,
    diff_commit_file, diff_commit_name_status, diff_head, diff_head_display, diff_head_file,
    diff_head_file_display, diff_head_file_is_binary, diff_head_files, diff_head_files_display,
    diff_head_name_only, diff_head_without_submodules, diff_range, diff_range_file, diff_trees,
    show_commit_file, show_commit_patch,
};
pub use git_merge::{MergeOutcome, continue_merge, merge_abort, merge_is_in_progress, merge_no_ff};
pub use git_mtime::{discard_mtimes, restore_mtimes, snapshot_mtimes};
#[cfg(test)]
pub use git_rebase::rebase_onto;
pub use git_rebase::{
    AfterStop, EmptiedStop, Protected, REPLAYS_EMPTY, RebaseOutcome, StopId, abort_after_failure,
    auto_merge_id, before_rebase_starts, carry_past_known_stops, continue_rebase,
    continue_rebase_expecting_edit, continue_rerere_stops, emptied_stop, finished_without_stopping,
    has_unmerged_paths, rebase, rebase_abort, rebase_abort_then_cleanup, rebase_is_in_progress,
    rebase_is_over, rebase_never_started, rebase_outcome, rebase_progress, replayed_empty_hash,
    shas_match, stop_id, unmerged_paths, verify_paused_at,
};
pub use git_worktree::{Worktree, ensure_not_checked_out_elsewhere, list_worktrees};

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::time::Instant;

use anyhow::{Context, Result, bail};

use crate::core::{process, trace_log};

/// Config forced on every git command loom drives itself and reads back or
/// feeds patches to: [`run_git`] and friends, `git apply`, and the rebases.
///
/// A user's gitconfig shapes git's behavior and output, and loom parses that
/// output, replays it as patches, and hands git todo lists to execute. Each key
/// here is one a real gitconfig sets and loom cannot let vary:
///
/// - `commit.verbose` appends the diff to `COMMIT_EDITMSG`, and no editor opens
///   here to strip it, so a `commit-msg` hook reads the diff as the message.
/// - the four `diff.*` prefix keys drop or rename the `a/`…`b/` prefixes, after
///   which `git apply` cannot strip a leading component from a saved patch.
/// - `apply.whitespace=error` makes `git apply` reject a saved patch that adds
///   trailing whitespace; `apply.ignoreWhitespace=change` applies it elsewhere.
/// - `rebase.missingCommitsCheck` refuses (`error`) or complains (`warn`) about
///   the todo lists loom builds that leave commits out on purpose.
///
/// Left alone on purpose: `run_git_interactive` and `run_git_paged` (what the
/// user reads is theirs to configure), `git push` and `git check-ref-format`
/// (no parsed output).
/// Color is not here either: `color.ui` is only a default an explicit
/// `color.diff=always` beats, so the diff helpers pass `--no-color`.
pub const FORCED_CONFIG: &[&str] = &[
    "-c",
    "commit.verbose=false",
    "-c",
    "diff.noprefix=false",
    "-c",
    "diff.mnemonicPrefix=false",
    "-c",
    "diff.srcPrefix=a/",
    "-c",
    "diff.dstPrefix=b/",
    "-c",
    "apply.whitespace=nowarn",
    "-c",
    "apply.ignoreWhitespace=no",
    "-c",
    "rebase.missingCommitsCheck=ignore",
];

/// The usual reason an abort fails, wherever that is reported — rebase or merge.
pub const ABORT_FAILED_CAUSE: &str =
    "a stale `.git/index.lock` or a concurrent git process is the usual cause";

/// Minimum Git version: Ubuntu 24.04's, the oldest CI runs the suite on. Loom
/// itself needs 2.40, for the `merge-tree --merge-base` that decides whether a
/// commit replays empty.
const MIN_GIT_VERSION: (u32, u32) = (2, 43);

/// An argument as it must come back on the replay command line (Spec 019).
///
/// POSIX quoting everywhere, like the sequence editor `weave` builds: an agent
/// replays this through a bash-like shell on Windows too. `shell_escape`'s
/// windows form targets cmd.exe and quotes only around `"`, tab, newline and
/// space, so a `;` or `&` in a path would reach the shell bare.
pub fn shell_quote(arg: &str) -> String {
    shell_escape::unix::escape(arg.into()).into_owned()
}

/// Absolute path of the git dir for `workdir`.
///
/// Always asks git: a linked worktree has a `.git` file pointing into the main
/// repository rather than a directory, and `GIT_DIR` in the environment
/// overrides both. Guessing `workdir/.git` would disagree with git in either
/// case, and loom does run under a git-set environment as the sequence editor.
pub fn absolute_git_dir(workdir: &Path) -> Result<PathBuf> {
    let out = run_git_stdout(workdir, &["rev-parse", "--absolute-git-dir"])?;
    Ok(PathBuf::from(out.trim()))
}

/// Whether `rev` is HEAD or one of its ancestors — whether a command that
/// walks back from HEAD, `loom drop` among them, can still find it.
///
/// A commit a rollback has just orphaned still resolves; it is simply no longer
/// reachable. A revision git cannot resolve at all reports the same.
pub fn reaches_from_head(workdir: &Path, rev: &str) -> bool {
    run_git(workdir, &["merge-base", "--is-ancestor", rev, "HEAD"]).is_ok()
}

/// The git command [`run_git_captured`] runs, whose output it captures.
///
/// An editor could never work here: `GIT_EDITOR=true` keeps commands like
/// `merge --continue` (which has no `--no-edit`) from opening one and hanging.
/// `GIT_SEQUENCE_EDITOR` falls back to it, so a captured `rebase -i` must set
/// its own sequence editor (`weave` runs its own `Command` and sets both).
pub(crate) fn captured_command(workdir: &Path, args: &[&str]) -> Command {
    let mut command = process::command("git");
    command
        .current_dir(workdir)
        .args(FORCED_CONFIG)
        .args(args)
        .env("GIT_EDITOR", "true");
    no_terminal_prompt_under_tui(&mut command);
    command
}

/// Set `GIT_TERMINAL_PROMPT=0` under `loom tui`: git would prompt for
/// credentials on the raw-mode terminal the TUI is drawing, and failing is the
/// lesser evil (Spec 020).
pub fn no_terminal_prompt_under_tui(command: &mut Command) {
    if crate::core::ui::active() {
        command.env("GIT_TERMINAL_PROMPT", "0");
    }
}

/// Run a git command, capture output, trace-log it, and bail on failure.
fn run_git_captured(workdir: &Path, args: &[&str]) -> Result<std::process::Output> {
    let start = Instant::now();
    let output = captured_command(workdir, args).output()?;

    let duration_ms = start.elapsed().as_millis();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let cmd = args.join(" ");
    trace_log::log_command("git", &cmd, duration_ms, output.status.success(), &stderr);

    if !output.status.success() {
        bail!("git {} failed", subcommand(args));
    }

    Ok(output)
}

/// The subcommand `args` run, past the `-c <name>=<value>` pairs before it.
fn subcommand<'a>(mut args: &[&'a str]) -> &'a str {
    while let ["-c", _, rest @ ..] = args {
        args = rest;
    }
    args.first().copied().unwrap_or_default()
}

/// Run a git command in the given working directory.
pub fn run_git(workdir: &Path, args: &[&str]) -> Result<()> {
    run_git_captured(workdir, args).map(|_| ())
}

/// Run a git command and return its stdout as a string.
pub fn run_git_stdout(workdir: &Path, args: &[&str]) -> Result<String> {
    let output = run_git_captured(workdir, args)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// [`run_git_stdout`] for output handed back to git byte for byte, a patch:
/// decoded with [`raw_text::decode`], so what is not UTF-8 survives.
pub fn run_git_stdout_raw(workdir: &Path, args: &[&str]) -> Result<String> {
    let output = run_git_captured(workdir, args)?;
    Ok(raw_text::decode(&output.stdout))
}

/// Run a git command and return its combined stdout+stderr, trimmed. For
/// commands like `fetch` that print their summary to stderr, so a caller can
/// show git's output after a spinner instead of streaming it live.
pub fn run_git_combined(workdir: &Path, args: &[&str]) -> Result<String> {
    let output = run_git_captured(workdir, args)?;
    let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
    combined.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(combined.trim().to_string())
}

/// Check that the installed Git version meets the minimum requirement.
pub fn check_git_version() -> Result<()> {
    let version_str = git_version_output();
    if version_str.is_empty() {
        bail!("Could not run git — is it installed and on PATH?");
    }

    // Parse "git version X.Y.Z..." → (X, Y)
    let (major, minor) = parse_git_version(&version_str)
        .with_context(|| format!("Could not parse Git version from: {}", version_str.trim()))?;

    if (major, minor) < MIN_GIT_VERSION {
        bail!(
            "Git {}.{} is too old, git-loom requires Git {}.{} or later\n\
             Current version: {}",
            major,
            minor,
            MIN_GIT_VERSION.0,
            MIN_GIT_VERSION.1,
            version_str.trim()
        );
    }

    Ok(())
}

/// git's `--empty` value that halts on a commit whose replay came out empty.
///
/// Spelled `ask` before Git 2.45, which renamed it `stop` and kept the old
/// spelling working with a deprecation warning.
pub fn empty_stop_value() -> &'static str {
    static VALUE: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    VALUE.get_or_init(|| empty_stop_for(parse_git_version(&git_version_output())))
}

/// `git --version`, asked once per run.
fn git_version_output() -> String {
    static OUTPUT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    OUTPUT
        .get_or_init(|| {
            process::command("git")
                .arg("--version")
                .output()
                .ok()
                .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
                .unwrap_or_default()
        })
        .clone()
}

/// `ask` is the spelling both understand, so an unreadable version falls back
/// to it rather than to one an older git rejects outright.
fn empty_stop_for(version: Option<(u32, u32)>) -> &'static str {
    match version {
        Some(version) if version >= (2, 45) => "stop",
        _ => "ask",
    }
}

/// Parse "git version X.Y.Z..." into (major, minor).
fn parse_git_version(version_str: &str) -> Option<(u32, u32)> {
    let version_part = version_str.trim().strip_prefix("git version ")?;
    let mut parts = version_part.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// Run a git command with inherited stdio (for interactive commands).
/// stderr is not captured, so the trace log records it empty for these calls.
/// In TUI mode the terminal is handed back to the user for the duration.
pub fn run_git_interactive(workdir: &Path, args: &[&str]) -> Result<()> {
    run_interactive(workdir, args, |status| status.success())
}

/// `run_git_interactive` for output read in a pager (`show`, `diff`).
pub fn run_git_paged(workdir: &Path, args: &[&str]) -> Result<()> {
    run_interactive(workdir, args, |status| {
        status.success() || pager_quit_early(status)
    })
}

/// Git dies from SIGPIPE when the pager quits before reading all output, or
/// exits 141 where it cannot raise that signal (Windows, a wrapper shell).
fn pager_quit_early(status: ExitStatus) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        const SIGPIPE: i32 = 13;
        if status.signal() == Some(SIGPIPE) {
            return true;
        }
    }
    status.code() == Some(141)
}

fn run_interactive(workdir: &Path, args: &[&str], ok: fn(ExitStatus) -> bool) -> Result<()> {
    // A pty-hosted agent must never hang inside `less` — disable the pager.
    let mut full_args: Vec<&str> = Vec::new();
    if crate::core::agent_mode::enabled() {
        full_args.extend(["-c", "core.pager=cat"]);
    }
    full_args.extend(args);

    let start = Instant::now();
    let terminal = crate::core::ui::suspend()?;
    #[expect(
        clippy::disallowed_methods,
        reason = "an editor needs the console it is given"
    )]
    let mut command = Command::new("git");
    command.current_dir(workdir).args(&full_args);
    // The test binary's fake editor is repository config, which an inherited
    // `GIT_EDITOR` outranks. Dropped from this command alone: a test must not
    // mutate the environment the whole process shares.
    #[cfg(test)]
    command.env_remove("GIT_EDITOR");
    let status = command.status()?;
    drop(terminal);

    let duration_ms = start.elapsed().as_millis();
    let cmd = args.join(" ");
    trace_log::log_command("git", &cmd, duration_ms, ok(status), "");

    if !ok(status) {
        bail!("git {} failed", args[0]);
    }

    Ok(())
}

/// Unstage specific files (`git reset HEAD -- <files>`), leaving the working
/// tree alone.
pub fn unstage_files(workdir: &Path, files: &[&str]) -> Result<()> {
    let literal = literal_pathspecs(files);
    let mut args = vec!["reset", "HEAD", "--"];
    args.extend(literal.iter().map(String::as_str));
    run_git(workdir, &args)
}

/// Staged deletions whose path is still on disk (`git rm --cached`), submodules
/// left out. No patch loom saves holds that file's content: the staged one
/// records the deletion and `git diff HEAD` lists the path as deleted. A hard
/// reset overwrites the file, and the autostash's internal reset refuses it
/// and leaves `rebase-merge/autostash` behind (Spec 004).
pub fn staged_deletions_on_disk(workdir: &Path) -> Result<Vec<String>> {
    // `--raw` for the mode: a submodule's checkout is a directory on disk, and
    // nothing here sets its gitlink aside. `--no-renames` so the deleted half
    // of a rename is listed as the deletion it is in the index.
    // Raw, not lossy: a path that is not UTF-8 would otherwise be looked
    // for under a name holding U+FFFD, found absent, and left out — the
    // one answer this check must never give by mistake.
    let out = run_git_stdout_raw(
        workdir,
        &[
            "diff",
            "--cached",
            "--raw",
            "-z",
            "--no-renames",
            "--diff-filter=D",
        ],
    )?;
    let mut paths = Vec::new();
    // Records are `:<srcmode> <dstmode> <srcsha> <dstsha> D` then the path.
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    while let Some(field) = fields.next() {
        let Some(meta) = field.strip_prefix(':') else {
            continue;
        };
        let Some(path) = fields.next() else { break };
        if meta.starts_with("160000 ") {
            continue;
        }
        if is_on_disk(workdir, &raw_text::encode(path)) {
            // Named for a person: the only use the callers make of it.
            paths.push(raw_text::for_display(path).into_owned());
        }
    }
    Ok(paths)
}

/// Whether the path git printed as `bytes` is on disk, checked byte for byte
/// where the platform names files in bytes. Where it does not (Windows) git
/// prints UTF-8, so bytes that are not UTF-8 cannot name a file there; they
/// are taken as on disk rather than as absent, the answer that costs nothing
/// but a refusal. `symlink_metadata`: a broken symlink is on disk too.
fn is_on_disk(workdir: &Path, bytes: &[u8]) -> bool {
    #[cfg(unix)]
    let name = {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::OsStr::from_bytes(bytes).to_owned()
    };
    #[cfg(not(unix))]
    let name = match std::str::from_utf8(bytes) {
        Ok(path) => std::ffi::OsString::from(path),
        Err(_) => return true,
    };
    workdir.join(name).symlink_metadata().is_ok()
}

/// Refuse while [`staged_deletions_on_disk`] finds any, naming them. Like a
/// staged submodule pointer, it is a change nothing could bring back, so every
/// caller that resets or stashes refuses it before touching anything.
pub fn refuse_staged_deletions_on_disk(workdir: &Path) -> Result<()> {
    let paths = staged_deletions_on_disk(workdir)?;
    if paths.is_empty() {
        return Ok(());
    }
    let list = paths
        .iter()
        .map(|p| format!("`{p}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let (verb, it) = if paths.len() == 1 {
        ("is", "it")
    } else {
        ("are", "them")
    };
    bail!(
        "{list} {verb} removed from the index but still on disk, which a reset would overwrite\n\
         Commit the removal, or move {it} out of the repository, then retry and move {it} back after"
    )
}

/// Restore tracked files in the working tree to their HEAD state
/// (`git checkout HEAD -- <files>`).
pub fn restore_files_to_head(workdir: &Path, files: &[&str]) -> Result<()> {
    let literal = literal_pathspecs(files);
    let mut args = vec!["checkout", "HEAD", "--"];
    args.extend(literal.iter().map(String::as_str));
    run_git(workdir, &args)
}

/// Restore tracked files in the working tree to their index state
/// (`git checkout-index -f --`).
pub fn checkout_index_force(workdir: &Path, files: &[&str]) -> Result<()> {
    let mut args = vec!["checkout-index", "-f", "--"];
    args.extend(files);
    run_git(workdir, &args)
}

/// `path` as a `:(literal)` pathspec, for the reason [`ls_files`] gives.
pub(crate) fn literal_pathspec(path: &str) -> String {
    format!(":(literal){path}")
}

pub(crate) fn literal_pathspecs(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| literal_pathspec(p)).collect()
}

/// The subset of `files` that the index knows about; empty for an empty list.
///
/// Wraps `git ls-files -z -- <files>`. The paths go in as `:(literal)`
/// pathspecs: a real file named `a[12].txt` would otherwise match `a1.txt` as
/// a glob, and the caller would act on a file it never asked about. `-z`
/// because the default `core.quotePath` would otherwise escape and quote a
/// non-ASCII path into something no other git command takes.
pub fn ls_files(workdir: &Path, files: &[&str]) -> Result<Vec<String>> {
    // No pathspec means "every path in the index" to git, which is never what a
    // caller asking about a list of files wants when that list came up empty.
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let literal = literal_pathspecs(files);
    let mut args = vec!["ls-files", "-z", "--"];
    args.extend(literal.iter().map(|f| f.as_str()));
    Ok(run_git_stdout(workdir, &args)?
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(|p| p.to_string())
        .collect())
}

/// Every path the index records as a submodule (gitlink, mode 160000).
///
/// Lists the whole index rather than passing the caller's paths as pathspecs:
/// submodules number in the single digits, and a pathspec per changed file
/// would build an argv no platform accepts on a large change set.
pub fn index_gitlinks(workdir: &Path) -> Result<std::collections::HashSet<String>> {
    let out = run_git_stdout(workdir, &["ls-files", "-s", "-z"])?;
    // Entries are `<mode> <object> <stage>\t<path>`.
    Ok(out
        .split('\0')
        .filter_map(|entry| entry.strip_prefix("160000 "))
        .filter_map(|entry| entry.split_once('\t'))
        .map(|(_, path)| path.to_string())
        .collect())
}

/// The submodule entries (gitlink, mode 160000) `oid`'s own diff touches, each
/// mapped to whether the commit removes it.
///
/// Reads the raw modes from `git diff-tree -r -z` rather than the patch text,
/// which `core.quotePath` escapes and quotes for any non-ASCII path, and in one
/// call rather than one per file. Compares against the first parent, like every
/// other `<oid>^..<oid>` reader here, so `oid` must have one.
pub fn commit_gitlinks(
    workdir: &Path,
    oid: &str,
) -> Result<std::collections::HashMap<String, bool>> {
    let parent = format!("{oid}^");
    let out = run_git_stdout(workdir, &["diff-tree", "-r", "-z", &parent, oid])?;
    let mut gitlinks = std::collections::HashMap::new();
    // Records are `:<srcmode> <dstmode> <srcsha> <dstsha> <status>` then the
    // path, exactly one: only `-M`/`-C`, deliberately not passed, make
    // diff-tree print a rename's two paths and desync every later record.
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    while let Some(field) = fields.next() {
        let Some(meta) = field.strip_prefix(':') else {
            continue;
        };
        let Some(path) = fields.next() else { break };
        let mut modes = meta.split(' ');
        let src = modes.next().unwrap_or("");
        let dst = modes.next().unwrap_or("");
        if src == "160000" || dst == "160000" {
            gitlinks.insert(path.to_string(), src == "160000" && dst == "000000");
        }
    }
    Ok(gitlinks)
}

/// Drop `path` from the index, whatever its mode, without touching the working
/// tree (`git update-index --force-remove`).
pub fn remove_from_index(workdir: &Path, path: &str) -> Result<()> {
    run_git(workdir, &["update-index", "--force-remove", "--", path])
}

/// Every path whose working-tree content differs from the index, untracked
/// files included — but not ignored ones.
///
/// Wraps `git status --porcelain -z -uall`, keeping the entries whose
/// worktree column is set. A file that is only *staged* is deliberately left
/// out: its working-tree content still matches the index, so a caller
/// comparing two of these sets sees it the moment something writes to it.
/// `-uall` lists the files inside an untracked directory instead of collapsing
/// them into the directory itself, and `-z` stops the default `core.quotePath`
/// from escaping and quoting a non-ASCII path.
pub fn worktree_dirty_paths(workdir: &Path) -> Result<std::collections::HashSet<String>> {
    let out = run_git_stdout(workdir, &["status", "--porcelain", "-z", "-uall"])?;
    let mut paths = std::collections::HashSet::new();
    // A rename entry is `XY <new>\0<original>\0`: the second path stands alone,
    // and names a file the rename left behind, so it is never worktree-dirty.
    let mut rename_source_next = false;
    for entry in out.split('\0').filter(|e| !e.is_empty()) {
        if rename_source_next {
            rename_source_next = false;
            continue;
        }
        let Some((status, path)) = entry.split_at_checked(3) else {
            continue;
        };
        // Columns are `<index><worktree> `; a rename is recorded in either, and
        // its second path follows whether or not this entry is one we keep.
        rename_source_next = status.starts_with(['R', 'C']) || status[1..].starts_with(['R', 'C']);
        if !status[1..].starts_with(' ') {
            paths.insert(path.to_string());
        }
    }
    Ok(paths)
}

/// The index as a tree object (`git write-tree`).
pub fn write_tree(workdir: &Path) -> Result<String> {
    Ok(run_git_stdout(workdir, &["write-tree"])?.trim().to_string())
}

/// Resolve a path inside the git dir, e.g. `index`.
///
/// Wraps `git rev-parse --git-path <name>`, which knows where a linked
/// worktree's own git dir is and, for `index`, honors `GIT_INDEX_FILE`.
pub fn git_path(workdir: &Path, name: &str) -> Result<PathBuf> {
    let out = run_git_stdout(workdir, &["rev-parse", "--git-path", name])?;
    // Only the trailing newline: a git dir path may legitimately begin or end
    // with a space, and git never pads its own output.
    Ok(workdir.join(out.trim_end_matches('\n')))
}

/// The branch HEAD points at, without the `refs/heads/` prefix.
///
/// Errors when HEAD is detached.
pub fn current_branch(workdir: &Path) -> Result<String> {
    Ok(
        run_git_stdout(workdir, &["symbolic-ref", "--quiet", "--short", "HEAD"])?
            .trim()
            .to_string(),
    )
}

/// Resolve a git ref to its full commit hash (`git rev-parse <ref>`, trimmed).
pub fn rev_parse(workdir: &Path, reference: &str) -> Result<String> {
    let out = run_git_stdout(workdir, &["rev-parse", reference])?;
    Ok(out.trim().to_string())
}

/// A commit's subject line (`git show -s --format=%s <rev>`, trimmed).
pub fn commit_subject(workdir: &Path, rev: &str) -> Result<String> {
    let out = run_git_stdout(workdir, &["show", "-s", "--format=%s", rev])?;
    Ok(out.trim().to_string())
}

/// Truncate a full commit hash to a short display form (7 chars).
pub fn short_hash(hash: &str) -> &str {
    &hash[..7.min(hash.len())]
}

/// Resolve the path to the git-loom binary.
///
/// During `cargo test`, `current_exe()` returns the test harness binary,
/// below `target/<profile>/` (see [`harness_profile_dir`]), while the binary
/// itself sits in `target/<profile>/` — put there by cargo because
/// `tests/bin_is_built.rs` makes the package's binaries part of the test build.
pub fn loom_exe_path() -> Result<PathBuf> {
    resolve_loom_exe(&std::env::current_exe()?)
}

/// Resolve `exe` to the real git-loom binary; see [`loom_exe_path`].
///
/// Erroring beats handing back the harness: the caller gives this to git as the
/// rebase sequence editor, and a harness rejects `--source` with
/// `Unrecognized option` and exit 101, so git aborts with "there was a problem
/// with the editor" and the caller reports nothing but `git rebase failed`.
fn resolve_loom_exe(exe: &Path) -> Result<PathBuf> {
    // A harness directory only means a harness under `cargo test`. An
    // installed binary that happens to sit in one is just a binary, and
    // telling its user to run `cargo build` would be nonsense.
    if !cfg!(test) {
        return Ok(exe.to_path_buf());
    }
    let Some(profile_dir) = harness_profile_dir(exe) else {
        return Ok(exe.to_path_buf());
    };

    let actual = profile_dir.join(format!("git-loom{}", std::env::consts::EXE_SUFFIX));
    if !actual.exists() {
        bail!(
            "'{}' does not exist — run `cargo build` before `cargo test`",
            actual.display()
        );
    }
    Ok(actual)
}

/// The `target/<profile>` directory of a `cargo test` harness at `exe`, which
/// cargo puts in `deps/` or, in its per-unit layout, in
/// `build/<package>/<hash>/out/`; `None` for any other path.
fn harness_profile_dir(exe: &Path) -> Option<&Path> {
    fn name(dir: &Path) -> Option<&str> {
        dir.file_name().and_then(|n| n.to_str())
    }
    let dir = exe.parent()?;
    match name(dir)? {
        "deps" => dir.parent(),
        "out" => {
            let build = dir.parent()?.parent()?.parent()?;
            (name(build) == Some("build")).then(|| build.parent())?
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
