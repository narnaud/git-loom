# CLAUDE.md

git-loom is a Rust 2024 CLI that combines independent feature branches on an
integration branch and rewrites/manages them without leaving that branch.

## Code Map

- `src/cli.rs`: clap CLI/dispatch; command modules are `src/<command>.rs`, but
  `gui`'s is `src/gui_launch.rs`, the window being `src/gui/`, and
  `continue`/`abort`'s is `src/resume.rs`.
- `src/lib.rs`: the crate, a library listing the modules and exporting the
  entry points `cli::run` and, with the `gui` feature, `gui::run`; `src/bin/`
  holds the executables calling them, `git-loom` and `git-loom-gui`.
- `src/core/`: graph, short IDs, repository, remotes, transaction, agent mode,
  pane layout (`layout.rs`: `PaneLayout` and the `--layout` option), TUI
  mode (`ui.rs`: `msg` prompts/messages redirected to `loom tui`), weave, child
  processes (`process.rs`: clippy refuses any other `Command::new`).
- `src/git/`: low-level Git operations.
- `src/session/`: an interactive session apart from its front-end: how one
  opens (`mod.rs`), snapshot and previews, row model (`tree.rs`), what each
  command takes of the picked rows (`commands.rs`), hunk picks (`pick.rs`),
  actions (`action.rs`) and the worker running them (`worker.rs`), fold/move
  rules (`targets.rs`), diff text, rows against what is pushed
  (`compare.rs`), paused operation, auto-reload (`watch.rs`, `tree_watch.rs`
  for the working tree).
- `src/tui/`: status tree, shell, hunk selector, widgets, theme.
- `src/gui/` (feature `gui`, Slint): the window. `state.rs` decides what it
  shows and `board.rs` in what order, with no window, `commands.rs` what
  its menus and buttons offer, `forms.rs` what its dialogs ask, `hunks.rs`
  which hunks its picker keeps, `drag.rs` what a drag does where it is let
  go, `paused.rs` what a paused operation leaves to stage, `worktrees.rs`
  which worktree it is on and how it goes to another, and `diff.rs` how a
  diff reads as files, hunks and numbered lines; `window.rs` copies that
  onto the window as `model.rs` words it;
  `ui/*.slint` draws it, and alone gives anything a size or a place: Rust
  lays nothing out, and no `.slint` file sets a `font-size`; `mod.rs`
  starts it.
- `src/agent/`: `agent install`; embedded source is `skills/git-loom/SKILL.md`.
- Tests are sibling `*_test.rs` files; shared fixtures are in
  `src/core/test_helpers.rs`; integration tests are in `tests/integration/`.

## Specs

Specs are compact AI context. Read the relevant spec before changing behavior;
keep it terse and normative, and do not duplicate rules, docs, or examples.

| Spec | Feature |
| --- | --- |
| `specs/001-status.md` | Branch-aware status / commit graph display |
| `specs/002-shortid.md` | Short ID generation and collision resolution; persistent commit identity (`Change-Id`) |
| `specs/003-reword.md` | Commit reword / branch rename via short IDs |
| `specs/004-weave.md` | Weave: structured graph model for topology-aware rebase |
| `specs/005-branch.md` | Branch creation and weaving into integration branches |
| `specs/006-commit.md` | Commit to feature branches from the integration branch |
| `specs/007-fold.md` | Fold: amend files, fixup commits, move commits between branches; hunk-level fold with `-p` |
| `specs/008-drop.md` | Drop commits or branches from history |
| `specs/009-init.md` | Initialize a new integration branch tracking a remote |
| `specs/010-update.md` | Pull-rebase integration branch and update submodules |
| `specs/011-push.md` | Push a feature branch and its stack to remote (plain, GitHub stacked PRs, GitLab, Azure, Gerrit) |
| `specs/012-absorb.md` | Absorb: auto-distribute changes into originating commits |
| `specs/013-split.md` | Split a commit into two commits by file or by hunk (`-p`) |
| `specs/014-continue-abort.md` | Continue or abort a paused loom operation |
| `specs/015-swap.md` | Swap two commits or two branch sections |
| `specs/016-diff.md` | Diff: short-ID–aware wrapper around git diff |
| `specs/017-switch.md` | Switch to any branch for testing without merging |
| `specs/018-add.md` | Stage files using short IDs, paths, or `zz`; hunk-level staging with `-p` |
| `specs/019-agent.md` | Agent integration: `agent install` skill install and `--agent` machine-readable mode |
| `specs/020-tui.md` | Interactive status TUI: tree + diff panes, with actions |
| `specs/021-git-args.md` | Forwarding arguments to git after a `--` separator |
| `specs/022-worktree.md` | Worktrees, each holding its own integration branch |
| `specs/023-mtime.md` | Working-tree mtimes kept across a rebase for files whose bytes are unchanged |
| `specs/024-gui.md` | GUI: the `git-loom-gui` window on the integration branch |
| `specs/025-foreign.md` | Foreign branches: someone else's, woven in and never rewritten or pushed |

## Scope and Effort

Before designing a feature, a fix or a refactor, before acting on a review
finding, and when reviewing, apply `.claude/skills/effort-vs-gain/SKILL.md`:
the work is in scope, its gain is worth its cost, and it has the smallest
size that meets the need.

## Commands

`cargo build`; `cargo run`; `cargo test [name]`; `cargo clippy`; `cargo fmt`;
`cargo check`.

Integration suite: `bash test-integration.sh` builds the binary and runs every
`tests/integration/test_*.sh` concurrently (`LOOM_TEST_JOBS=1` runs them one
at a time with live output). While iterating, run only the affected script:
copy the binary first, because a concurrent build swaps
`target/debug/git-loom(.exe)` mid-run, then
`GL_BIN=<copy> bash tests/integration/test_<cmd>.sh`; run the full suite
before pushing.

`git-loom-gui` and its tests exist only with `--features gui`: a change under
`src/gui/` or `src/session/` is built, linted and tested with it too. `cargo
gui` (`.cargo/config.toml`) builds the window and runs it on the current
directory. GUI tests drive `gui::state::State` and never open a window.

Keep `tests/bin_is_built.rs`: it makes `cargo test` build the binary used as the
sequence editor by rebase tests. Removing it breaks rebase tests in an unbuilt tree.

## Data Safety (Non-Negotiable)

No operation, including continue/abort, may discard staged, unstaged, or
uncommitted data.

Git arguments forwarded after `--` are exempt: they are expert mode (Spec 021),
passed verbatim, never inspected, and what git does with them is never checked.
Do not add guards against them; breakage only they can cause is not a bug.

`loom abort` first uses `git rebase --abort` (restores HEAD, `--update-refs`
branches, and autostash), then `Rollback::apply_abort()` applies populated fields:

| Field | Abort action / users |
| --- | --- |
| `reset_mixed_to` | mixed reset; `commit` |
| `reset_hard_to` | hard reset to pre-fixup HEAD, `absorb`; to pre-merge HEAD, `merge` (never through `roll_back_failed_rebase`) |
| `delete_branches` | remove temp refs; `commit`, fold files/commit/relative, `merge` (remote pick's tracking branch) |
| `saved_staged_patch` | restore index; `absorb`, `commit`, `drop`, `fold`, `merge`, `reword`, `swap`, `update` |
| `saved_worktree_patch` | restore worktree; `absorb`, `merge` |

The index comes back unstaged otherwise: `git rebase --abort` replays its
autostash into the working tree only. `commit` saves the whole pre-commit index
here, because its reset undoes the commit as well; the subset it set aside for
the success path lives in `CommitContext` (Spec 014).

Every new resumable `weave::run_rebase` caller must populate `Rollback` before
saving `LoomState`, under its own `transaction::Resumable`, which
`resume::dispatch_after_continue` must then dispatch.
There is no abort dispatcher; `Rollback::apply_abort()` owns cleanup.

`roll_back_failed_rebase` skips that cleanup when the rebase never started,
because nothing was autostashed — unless `reset_mixed_to` or `reset_hard_to` is
set, which marks a caller that moved HEAD before the rebase existed (`commit`,
`absorb`) and so has its own work to take back. A caller that unstages before
its rebase without moving HEAD keeps a `staging::StagedAside` guard instead
(Spec 014). `StagedAside::handed_over()` may only name an owner that is durable
or has already run: called before a `rebase_abort_then_cleanup` closure it
drops the patch on exactly the path that skips that closure, so it goes inside
one.

Every rebase autostashes, and that replay reaches the working tree only: a
staged modification comes back unstaged on a rebase that completed just as it
does on one that was aborted. So a caller must also put `saved_staged_patch`
back on the paths `apply_abort()` never sees — the `RebaseOutcome::Completed`
arm and its `after_continue` handler — through
`git::restore_staged_after_rebase`, which applies three-way and never fails its
caller, and on that arm goes before `transaction::delete` so a failed delete
leaves the index as the user had it — with one exception (Spec 014).
`weave::run_rebase_or_abort` does it for its own callers (Specs 004 and 014),
and `transaction::finish_resumable` for a resumable arm whose own work all
follows the delete.

A staged deletion whose file is still on disk (`git rm --cached`) is refused
before any reset or autostash (`git::refuse_staged_deletions_on_disk`): the
autostash refuses to reset over it, a hard reset overwrites it, and no saved
patch holds its content (Spec 004).

A `weave::run_rebase_protecting` caller that can pause must also record its
protected commits in `LoomState.protect`, and the ones it lands on (a fold or
absorb target) in `LoomState.targets`, as full object names; `loom continue`
replays without them otherwise (Spec 004).

Before rebase, `weave::run_rebase` must reject every moved branch checked out
in another non-prunable worktree (see `git/git_worktree.rs`, Spec 004), because
`update-ref` todo lines and rebase completion bypass Git's porcelain guard.

## Comments

Comments are AI context: keep them few and dense. A `///` doc comment is one
line saying what the item is, plus only the non-obvious contract — an
invariant, an ordering requirement, a data-safety rule, why a git flag is
there. A `//` comment explains *why*, never what the next line already says.

Do not write: comments restating the code or the signature, rustdoc
`# Arguments`/`# Returns`/`# Example` sections, multi-line ASCII banners
(one-line `// ── Name ──` if a long file needs sections), or a rationale
already given nearby or in a spec — link the spec instead.

In tests the function name, the fixture calls, and an assert's own label say
what is happening, so do not narrate them. Comment a test only to record why
it exists (the bug it guards), to draw the commit topology it builds, or to
flag a non-obvious fixture trick. Same for `tests/integration/*.sh`, where
`assert_* "..." "<name>"` already names the case.

## Error Convention

`run_git`/`run_git_stdout` failures log stderr only to trace. Never put Git
stderr in `bail!`; `cli.rs` already tells users to run `loom trace`.

## Required Validation

After every code change, run `cargo fmt`, then `cargo test`; all tests must pass.
