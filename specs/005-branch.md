# Spec 005: Branch

> **Normative.** This document defines feature-branch creation, weaving, and unweaving.

## CLI

`branch` has alias `br` and no subcommands, so it reserves no branch names. Weaving and unweaving are the top-level `merge` and `unmerge`.

### Branch

```bash
git-loom branch [name] [--on <branch|commit>]
```

If `[name]` is absent, prompt interactively. `--on` accepts a commit hash/revision, commit or branch short ID, or branch name; without it, use the upstream merge-base. A second positional (Git's start point) is refused with a hint naming `--on <it>`, or, when `--on` is also given, a hint to drop it.

Creation MUST trim and reject empty/whitespace names, validate Git branch-name rules (including no spaces, control characters, or `..`), and reject existing local names before calling `git branch`.

Target resolution uses Spec 002 in this order: exact local branch name (its tip), Git revision, then branch/commit short ID. Reject file targets. Default/short-ID resolution requires upstream tracking; a directly resolvable target does not replace the integration context required when weaving.

### Merge

```bash
git-loom merge [branch] [-a|--all]
git-loom merge --pr [number]
```

Merge an existing non-woven branch with `git merge --no-ff`. Without `[branch]`, show an interactive picker. `--all` adds remote branches lacking local counterparts; selecting one first creates its local tracking branch.

Error if the branch does not exist, is already woven here or into another worktree's integration branch (the branch checked out there, when it has an upstream, whose history holds the branch's tip while its upstream does not), or is that integration branch itself, or HEAD already holds its tip (`git merge` would make no commit and report success). Also refuse unresolved conflicts in the tree (setting the work aside would reset them away), and a change to a file the branch deletes or a deletion of one it changes (the replay could not take either back), naming the files, and a staged submodule pointer: submodule pointers stay out of the set-aside work, a reset not moving a checkout; and a file removed from the index but kept on disk (`git rm --cached`), which the reset would overwrite with its content in neither patch (Spec 004). A branch woven into two integration branches goes stale in one of them on any rewrite from the other; the picker leaves such branches out, and those HEAD holds. The merge is one transaction over the uncommitted work (mechanics: Spec 014, `merge` context). The work is set aside before merging and put back over the merge commit, staging best-effort: staging may be lost, never content. A conflict with it pauses the merge like a conflict of its own, for the user to resolve and `loom continue`. `loom abort`, from any pause and whatever the user did meanwhile, returns to where the merge started. A merge git refuses is rolled back the same way.

`--pr` merges a GitHub pull request, `[number]` (`#` prefix allowed) or picked among the open ones `gh pr list` gives (100 at most, against any base: one stacked on another weaves that base's commits too), as `#<n> <title> (<owner>:<branch>)`; it conflicts with `--all`. It needs a GitHub integration remote (Spec 011's detection, `gh` acting as `push`'s does), and errors when `gh` cannot answer. An open pull request's head is a remote's branch when that remote is the integration remote, or on github.com or the integration remote's host (`loom.remoteType` names the integration remote's forge, not every remote's), holds its head repository (the integration remote first), fetches the branch into `refs/remotes/<remote>/<branch>`, and no local branch of that name tracks anything else: that branch is fetched, then merged as a remote pick is, by its full `refs/remotes/` name, which a local branch called `<remote>/<branch>` cannot shadow. Any other is `refs/pull/<n>/head` of the integration remote, fetched and merged through a new local `pr/<n>` with no upstream. The picker leaves out, and `[number]` refuses, a pull request whose local branch exists (merged by its name, or woven), whose head is the integration branch's upstream (an open one's head repository and branch, whatever a local branch of that name tracks), or whose head HEAD holds.

### Unmerge

```bash
git-loom unmerge [branch]
```

Accept a branch name/short ID or show a picker. Rebase the branch's commits out of integration while preserving its ref at its original commits. Error unless it is currently woven. A branch at the same commit as other woven branches shares their section, so they leave with it: the success message (and the TUI's confirmation) names them all. Error for a branch stacked inside another's section, whose commits leave only with the outer branch: unmerge that one first. The picker leaves such branches out.

## Creation and ownership

For `branch`:

1. obtain and validate the name;
2. resolve `--on`, or find the upstream merge-base;
3. when weaving is required, refuse a weave that cannot be built (Spec 004);
4. create the branch at that full commit hash;
5. weave when required below.

Status ownership walks from a branch tip to the next branch boundary or base. Creating a ref between commits splits ownership; a ref at the base owns none and displays as an empty section (Spec 001).

### Automatic weaving

If the target lies on the first-parent line from HEAD through, but not including, the base, convert those integration commits to a side section rooted at the base and add its merge commit as high as possible without crossing a loose commit above the target, since those were built on it: above every existing merge when none intervenes, so the newest branch is on top (Spec 004). HEAD is included: branching there moves all first-parent integration commits into the section.

Do not restructure when:

- target equals the base (empty branch);
- target is already inside a side branch reached through a merge second parent. Create the ref and split ownership only.

Automatically stash and restore uncommitted changes. Branch refs created by loom MUST survive later integration rebases and advance to rewritten commits.

## Hidden-name warning

After `branch` succeeds, if the name starts with configured `loom.hideBranchPattern` (default `local-`), print exactly:

```text
⚠ Branch `local-secrets` is hidden from status by default. Use `--all` to show it.
```

The setting is a prefix, not glob/regex; an empty setting disables hiding. Only `branch` warns, not `merge`/`unmerge` (Spec 001).

## Conflicts and state

`branch` automatic weaving is hard-fail: abort its rebase, restore the repository, save no state, and require retry.

`merge` is resumable. On conflict, save `.git/loom/state.json` with `branch_name`, report the pause, and permit:

- `loom continue`: complete the merge and print success;
- `loom abort`: run `git merge --abort` and restore original state.

While paused, block other loom commands except `loom show`, `loom diff`, `loom trace`, `loom continue`, and `loom abort` (Spec 014).

## Prerequisites

- Git 2.43+ and a non-bare repository working tree.
- Upstream tracking for a default target or short-ID target.
- An upstream-configured integration context for operations that weave/unweave.

Minimal examples:

```bash
git-loom branch feature-auth                 # at base
git-loom branch feature-b --on feature-a     # at feature-a tip
git-loom merge --all                         # picker includes remote-only refs
git-loom merge --pr 42                       # GitHub pull request 42
git-loom unmerge feature-auth                # ref survives
```
