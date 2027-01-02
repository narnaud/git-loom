---
name: git-loom
description: Use git-loom (loom) instead of raw git in repositories managed by git-loom. Applies whenever staging, committing, amending, folding, splitting, rewording, reorganizing, reviewing, dropping, updating, or pushing changes in a repo where `git loom status` succeeds, and whenever the user names a commit, branch, or file by a loom short ID (a commit by three or more letters alternating consonant and vowel, such as `wir`, `pop` or `sunad`; a branch or file by two letters, such as `gh` or `fa`).
---

# Working with git-loom

Loom manages feature branches woven into an integration branch. Raw Git history
rewrites desynchronize the weave.

**MUST: never read stderr.** It carries text rendered for a person (the status
tree included) and is not part of the interface. Everything you need is on
stdout.

## Detect and operate

Run `git loom status --agent` once. If it succeeds, use loom for every history
mutation; read-only Git (`status`, `log`, `blame`, etc.) is allowed. Its stdout
is a single JSON object whose `graph` field is the whole branch graph.
Persistent commit IDs (`pop`) survive every rewrite, and `commit`, `split`,
`reword`, and `fold` name the commits they create or rewrite by them, so chain
commands on those IDs. Re-run `git loom status --agent` to learn the
IDs of new files or branches, after `update`, or when a command reports an
ambiguous ID.

Rules:

1. Always pass `--agent` (or set `LOOM_AGENT=1`). Take the JSON status from the
   **last line** of stdout, never the whole stream: `show`, `diff`, `trace`
   and `absorb` print their own output there first.
2. `-p`/`--patch` works everywhere: it answers with a hunk listing rather than
   opening the picker (see Hunk selection). Reach for it whenever two logical
   changes share one file.
3. Always pass `-m <message>` to `commit`, `split`, and commit `reword`. For
   `commit`, explicitly choose `-b <branch>` or a loose commit on the integration branch `-l`.
4. Name files explicitly. Never use `zz`, except as the destination in
   `git loom fold <commit> zz` (uncommit). In particular, never pass it to
   `add`, `commit`, or `drop`; it includes unrelated local edits. A directory
   takes every untracked file under it too: check that each one belongs.
5. Never pipe answers into prompts. In agent mode, re-invoke with explicit args.
6. If a message says this skill differs from loom's shipped skill, run the named
   `git-loom agent install` command and tell the user to restart the session.

## Agent status

| Status / exit | Action |
|---|---|
| `{"status":"ok","messages":[...]}` / 0 | Success; report optional follow-up messages. |
| `needs_input` or `needs_confirmation` / 10 | No history changed. Show `prompt` and `options`, ask the user, then re-invoke per `hint`; `allow_other: true` permits another value. |
| `paused` / 0 | Conflict, not success. Follow Conflict recovery. Most loom commands are blocked. |
| `error` / 1 | Failed; inspect `git loom trace`. |
| no JSON / 2 | Malformed CLI invocation. |

## IDs and inspection

Every entity in `graph` carries the `id` to pass back: `zz` = all local changes
(`local_changes.id`); two letters such as `fa` = branch or file; `pop` or `3ac`
= commit; `pop:0` = the first file of commit `pop` (with `status -f`, ids count
from 0). A bare token like `wir` or `gh` in the user's request is such an ID:
find it in `graph`. A commit's `id` is persistent when spelled from its Change-Id (letters;
longer prefixes work) and changes on every rewrite when it is a hash prefix.
Neither its shape (`a`–`f` are letters too) nor `change_id` alone (twins sharing
one get hash IDs) tells which: use the `id` as reported, and after a rewrite
re-run `status` for any commit no command message has named by its ID. Short
IDs work in loom commands wherever that entity is accepted; names, paths, and
hashes also work. Short IDs mean
nothing to raw Git: inspect with `git loom show <id> --agent` /
`git loom diff <id> --agent`, or pass Git the commit's `oid` from
`git loom status --agent`. `status -a` includes hidden branches
(`loom.hideBranchPattern`, default `local-`) and their commits. Never commit,
fold, or move into a hidden branch unless the user names it: the result
vanishes from their status.

The `graph` fields:

- `schema` (bumped on breaking changes), `integration_branch`, and
  `cwd_prefix`, the directory every path is relative to.
- `branches[]` — branch groups, top of stack first. `names[]` holds the
  co-located branches sharing one tip, each with `id`, `name` and `remote`
  (`synced` / `different` / `gone` / `null` when never pushed; on Gerrit,
  `gone` means the change was merged or abandoned). `foreign: true` marks
  someone else's branch, which loom refuses to rewrite or push.
- `stacked_on` — the branch directly below in the stack, or `null`. A stacked
  push includes it. Each group's `commits[]` already excludes what the branch
  below owns. `stacked_on_hidden: true` means the branch below is hidden:
  `push` refuses this group, and `stacked_on` is `null` unless `status -a`.
- `commits[]` — newest first, with `id`, `hash`, `oid`, `subject`,
  `change_id`, and `files[]` under `-f`.
- `local_changes.files[]` — `state` is `conflicted`, `tracked` or `untracked`;
  `index`/`worktree` are the raw `XY` characters.
- `loose_commits[]` — commits on the integration line owning no branch.
- `upstream` — `label`, `base_hash`, `base_oid`, `base_subject`, `base_date`,
  `commits_ahead`.
- `context_commits[]` — display-only history below the base: `hash`, `date`,
  `subject`.

## Commands

| Intent | Command / rule |
|---|---|
| Stage | `git loom add <files>`; list files, never `zz`. |
| Commit | `git loom commit -b <branch> -m "<msg>" <files...>`; a new branch name creates it. Use `-l` for a loose commit on integration. Name files, or omit them to commit exactly the staged set; never `zz`. |
| Amend/fixup | `git loom fold <files...> <commit>`; for staged changes, `git loom fold <commit>`. Git options for the amend follow `--` (`-- --no-verify`). |
| Auto-fixup | `git loom absorb`; `-n` dry-runs. |
| Move commits | `git loom fold <commit>... <branch>`; `-c` creates a new branch and rejects an existing name. `--above <commit>` / `--below <commit>` moves next to a commit, in any branch or the same one. |
| Uncommit | `git loom fold <commit> zz`. |
| Split | `git loom split <commit> -m "<msg>" <files...>`; `-p` splits inside one file. |
| Edit message | `git loom reword <commit> -m "<msg>"`. |
| Rename branch | `git loom reword <branch> -m <new-name>`. |
| Reorder | `git loom swap <a> <b>`. |
| Delete/discard/reset | `git loom drop <target> -y`; explicitly name commits, branches, or files; never `zz`. Dropping a branch also deletes its commits: check with `status --agent -a -f` that each one is meant to go. |
| Create branch | Usually commit with `-b <new-name>`; empty branch: `git loom branch <name>`. `--on <branch>` starts it empty on that branch's tip, so its first commit stacks on it. `--on <commit>`: a commit inside a branch splits that branch into two stacked layers, the new one owning that commit and those below; a loose commit moves the loose commits up to it into the new branch. |
| Merge/unmerge | `git loom merge <branch>` / `git loom unmerge <branch>`; `git loom merge --pr <number>` weaves a GitHub pull request, GitLab merge request or Gerrit change. A branch woven into another worktree's integration branch is refused: unmerge it there first. A branch built on a woven one is refused too, since one merge weaves a stack: unmerge the branches below (top one first), then merge the top one. If it starts below the tip of the branch underneath, it needs a raw `git rebase` onto that tip first, then a switch back to the integration branch: ask the user before running it. |
| Pull-rebase | `git loom update -y`. `git loom update <branch>` first replaces a woven branch's commits with its remote branch's (another machine's or a teammate's push), whatever the local branch had; the report names the old tip. |
| Someone else's branch | `git loom merge --foreign <branch>`: without it loom rebases its commits. Nothing can be stacked on it. For its new version: `git loom unmerge <branch>`, `git branch -f <branch> origin/<branch>`, merge it again. |
| Push / PR | `git loom push <branch> [--title "<title>"] [--draft]` pushes and opens or updates its PR (see Pull requests); `--no-pr` skips PR/review creation. |
| Diff/show | `git loom diff` / `git loom show`; short IDs work; Git options follow `--`. |
| Changes since the push | `git loom diff --remote <branch-or-commit>`: local against what is pushed, without what a rebase brought in. |
| Test branch | `git loom switch <branch>`. |
| Worktrees | Each worktree holds its own integration branch and runs every command as the main one does. `git loom wt new <name>` creates `../<dir>-<name>` on `integration-<name>`; `git loom wt` (or `git loom wt list`) lists them; `git loom wt path <id>` prints a path; `git loom wt drop <id>` refuses dirty or paused worktrees and keeps a branch with unique commits; with cloned submodules it needs `-y`, which deletes their unpushed commits and stashes: ask the user first. `git loom init` in a plain git worktree names the branch the same way. |

## Pull requests

`git loom push <branch>` publishes the branch with the branches below it and
opens or updates one PR per branch (GitHub, GitLab, Azure DevOps; a Gerrit
review). Push only when the user asked to publish: it is visible to others.

- Same-repo PRs target the branch below, and GitHub links them as a stack;
  GitHub fork PRs target upstream. Azure refuses a stacked branch.
- A one-commit branch's PR takes the commit's subject and body. Give
  `--title "<title>"` for a branch with several commits; it titles the named
  branch's PR only, the description still comes from the commits.
- `--draft` makes the named branch's PR a draft (a Gerrit review and its chain
  work-in-progress), created or existing. Its `prs[]` entry says `draft` when
  this push created it as a draft or converted it: a GitHub or Azure DevOps PR
  that already was one has no `draft` field (GitLab cannot tell and always
  says it). Nothing takes a PR out of draft: that is done on the forge.
- Read the `push` object of the `ok` line: `pushed`, then `prs[]` with
  `branch`, `base`, `state` (`created` / `updated` / `not_created`) and `url`.
  A `not_created` entry says why in `reason`; when it has a `hint` (a lower
  branch with several commits and no title), run that hint, which pushes again
  harmlessly and creates the PR. Otherwise report `reason` and `create_url` to
  the user.
- If the remote type is unknown, push answers `needs_input` listing the forges:
  ask the user, then set `git config loom.remoteType <value>` as the hint says.

## Hunk selection

When two logical changes share a file, `-p` works at hunk level — on the
working tree (`git loom add -p <files>`, `git loom commit -b <b> -m "<msg>" -p
<files>`, `git loom fold -p <files> <commit>`) and on a commit
(`git loom split <commit> -m "<msg>" -p`, `git loom fold -p <source> <target>`,
`git loom fold -p <commit> zz`). Each takes two calls.

The first returns `needs_input` / exit 10 with `items` (one per hunk: `id`,
`path`, `diff`, and `staged` when it already is) and a `fingerprint`. Nothing
changed. Pick the ids you want and re-run the command the `hint` gives, adding
`--hunks <id>` once per id, plus `--hunks-from <fingerprint>`.

- `--hunks` is the **whole** selection. On a working-tree source, an id marked
  `staged: true` that you leave out is unstaged by `add -p` — list it again to
  keep it — and kept staged but out of the result by `commit -p` and `fold -p`.
  `add -p` refuses to leave one out when the working tree changed its lines
  again.
- An **untracked** file is listed as `(new file, <n> line(s))` rather than its
  content: there is nothing to pick between, and reading the file (the `path`
  is repo-relative) gives exactly that content. Everything else is verbatim,
  including the same file once staged or `git add -N` — from there the entry is
  the indexed content, which a filter can make something else than the file.
- A binary file, a deletion and a submodule are one entry each and move whole.
  Their `diff` is only a label (`(binary file)`, `(file deleted)`,
  `(submodule)`): read the file at `path` if its content matters.
- The fingerprint is checked against the current diff and a mismatch is
  refused, because ids are positional. Re-list rather than reusing an old one.
- Re-run the whole `hint`, including any `<files>` filter: dropping one changes
  the listing and the fingerprint check then fails.
- For `split`, leave at least one hunk for the second commit.

Never directly run `git rebase`, `git commit --amend`, `git cherry-pick`,
`git reset --hard`, `git push --force`, or `git merge` into integration.

## Preserve old commits

`git rebase --update-refs` moves every branch pointing into rewritten weave
history, so an in-weave branch is not a backup. Rewrite first, then preserve the
old SHA outside the weave:

```sh
git loom fold <files> <commit>
git branch <name> <old-sha>
```

Alternatively, `git tag <name> <old-sha>` works before or after; update-refs
only updates `refs/heads/`.

## Conflict recovery

1. Inspect with `git status` or `git loom diff --agent`.
2. Edit conflicts and stage with raw `git add <files>`. While paused,
   `git loom add` and all loom commands except `continue`, `abort`, `diff`,
   `show`, and `trace` are blocked.
3. Run `git loom continue --agent`; repeat if it pauses again. A staged
   resolution identical to HEAD's tree drops the commit being replayed, and
   `continue` still reports `ok` — during a rebase `git checkout --ours` is
   HEAD's side — so check that `git diff --cached --quiet` exits 1 first.
   Exceptions: a `fold`/`absorb` target is kept as an empty commit, and a
   folded change resolved away returns to the working tree; the messages say
   what was not folded. Both need the stop as git left it: resolve with
   `git checkout HEAD -- <file>` plus `git add`, never `git reset --hard` or a
   commit of your own.
4. Or run `git loom abort --agent`, which restores the original state,
   including staged and working-tree changes.

Context recovery: `git loom status --agent -f` (adds `files[]` to every
commit), `git loom status --agent -a` (includes hidden branches),
`git loom show <target> --agent`, `git loom diff <target> --agent` (patch on
stdout, JSON object last), and `git loom trace` (underlying Git commands from
the last invocation, on stdout before the JSON object).
