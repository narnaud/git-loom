# diff

Show a diff, like `git diff`, naming files and commits by short ID.

**Alias:** `di`

## Usage

```
git loom diff [<arg>...] [--staged | --all] [-- <git args>...]
git loom diff --remote [<branch>|<commit>] [<file>...] [-- <git args>...]
```

### Arguments

| Argument | Description |
|----------|-------------|
| `<arg>...` | Files (short ID or path), commits (short ID or hash), or ranges such as `pop..hug`. Mix them freely. |

### Options

| Option | Description |
|--------|-------------|
| `--staged` (alias `--cached`) | Staged changes only |
| `-a, --all` | Staged and unstaged changes together |
| `--remote` | What you changed in a branch or commit since it was pushed |

Without any, `diff` shows unstaged changes, like `git diff`.

### Git Options

Arguments after `--` go to `git diff` — see [Passing Options to Git](README.md#passing-options-to-git):

```bash
git loom diff -- --stat
git loom diff pop..hug -- --name-only
git loom diff -- -a            # git's --text; loom's own -a is --all
```

## What It Does

| Arguments | Diff |
|-----------|------|
| *(none)* | Your unstaged changes |
| A file | That file's unstaged changes (or staged, or both, with `--staged`/`--all`) |
| A commit | Between that commit and your working tree |
| A range `a..b` | Between the two ends; each end can also be a branch, tag or `HEAD` |
| A commit and a file | That file, between the commit and your working tree |

A single target can't be a branch name or a merge commit: use a range.

## Examples

```bash
git loom diff --all          # everything not committed
git loom diff ma             # one file, by short ID
git loom diff pop            # since commit pop
git loom diff pop..hug       # between two commits
git loom diff pop ma         # one file, since commit pop
```

## Comparing with What Is Pushed

`--remote` compares your local branch with the version on the remote, the one in its pull request. It leaves out what a rebase brought in, so you only see your own changes:

```bash
git loom diff --remote feature               # the whole branch
git loom diff --remote pop                   # one commit of it
git loom diff --remote feature src/main.rs   # one file of it
```

Without a branch or a commit, `loom` asks which branch. A stacked branch is compared without the branches below it. A single commit is found on the remote by its `Change-Id`.

The remote version is the one from your last push or fetch. On Gerrit it is the patch set of your last [`push`](push.md) or [`update`](update.md): run `update` first to compare with a patch set someone else uploaded. A change that is merged or abandoned has nothing to compare with.

On Gerrit, `update` only looks at the changes whose commit is still in your branch. If you dropped the last commit you pushed, or folded it into another, the diff no longer shows it as removed after an `update`, and what you folded shows as new.

If the rebase conflicted, the diff also shows how the conflict was resolved, and a warning names the files.

## Prerequisites

- For short IDs: on a branch with an upstream
- For `--remote`: on an integration branch, with the branch woven into it
