# Spec 016: Diff

This specification is normative.

## Overview

`git loom diff` shows diffs using short IDs alongside all the standard `git
diff` reference forms. It is a thin, short-ID–aware wrapper around `git diff`
that delegates actual rendering to git, so all pager, color, and diff-driver
configuration is respected automatically.

## CLI

```bash
git-loom diff [args...] [--staged] [--all] [-- <git args>...]
git-loom diff --remote [<branch>|<commit>] [<file>...] [-- <git args>...]
```

**Alias:** `di`

**Arguments:**

- `[args...]`: Zero or more space-separated tokens. Each token is one of:
  - A **file** short ID (e.g. `ma`) or a file path (cwd-relative or absolute)
  - A **commit** short ID (e.g. `ab`), partial hash, or full hash
  - A **commit range** of the form `<left>..<right>`, where each side is a
    commit short ID, hash, branch name, `HEAD`, or any other git reference
    (a token with a `..` path component, like `../file`, is a path)

  Tokens can be mixed freely (e.g. a commit and a file in the same invocation).

**Options:**

- `--staged` (alias `--cached`): Show staged changes (index vs `HEAD`) instead
  of unstaged changes.
- `-a`, `--all`: Show all changes, staged and unstaged combined (working tree
  vs `HEAD`).

- `--remote`: Show what the author changed since what is pushed, see
  [Local Against Pushed](#local-against-pushed).

`--staged`, `--all` and `--remote` are mutually exclusive. With none of them, the
command shows unstaged changes only, exactly like `git diff`.

Everything after a `--` separator goes to `git diff` untouched, so `--stat`,
`-w`, `--name-only`, `--color-words`, `-U5` and the rest of the `git diff`
surface all work — including `-a` (`--text`), which loom's own `-a` shadows
before the separator. See spec 021 for the convention.

## Required Translation

### When No Arguments Are Given

`git diff` is invoked with no additional arguments, showing the diff between
the working tree and the index (unstaged changes), exactly as `git diff` does.

With `--staged`, `git diff --staged` is invoked instead, showing staged
changes (index vs `HEAD`). With `--all`, `git diff HEAD` is invoked, showing
both staged and unstaged changes in one view.

### When a Commit Is Given

The token is resolved to a full hash (via short ID lookup or direct git
reference lookup) and passed to `git diff`. This shows the diff between the
given commit and the working tree, including both staged and unstaged changes.

### When a File Is Given

The token is resolved to a repository-relative file path (via short ID lookup
or direct path lookup) and passed to `git diff -- <path>`, showing unstaged
changes to that file. The `--staged` and `--all` flags apply the same way as
with no arguments: `--staged` shows staged changes
(`git diff --staged -- <path>`) and `--all` shows both
(`git diff HEAD -- <path>`).

### When a Commit Range Is Given (`left..right`)

Each side of the `..` is resolved leniently: short IDs and hashes are looked
up and replaced with full hashes; anything that cannot be resolved (branch
names, `HEAD`, tags, etc.) is passed through to git as-is. The resulting
`<hash>..<hash>` range is forwarded to `git diff`.

### Local Against Pushed

`--remote` compares a woven branch with what is pushed of it, without what a
rebase in between brought in. Neither a branch nor a commit asks for a branch
among those not hidden (`needs_input` in agent mode); a second one is an error.
`core::pushed::versions` finds both versions:

- A branch is the commits it owns, as `loom status` lists them, so a stacked
  one leaves out the branches below it. Its pushed version starts at the first
  commit, from the pushed tip down, that is below the branch here, as itself or
  by its Change-Id. Without one it starts where it left the upstream, and holds
  what is pushed of the branches below.
- A commit is compared alone, parent to commit, with the commit of the pushed
  branch that has its Change-Id. No such commit, no Change-Id, or a loose commit
  is an error. Of the names at the tip of its branch, the first that is pushed
  counts.
- What is pushed is the remote-tracking ref: the branch's upstream, else its own
  name on the push remote (Spec 011). No such ref is an error.
- On Gerrit, where a review push leaves no ref, it is the revision in
  `branch.<name>.loomGerritRevision`, as `push` or `update` saved it last
  (Specs 010 and 011). A patch set that is not here is fetched by hash from the
  push URL, for no ref: the remote may fetch from a mirror. Without a revision
  the remote-tracking ref counts, as `push --no-pr` leaves one; without that
  ref either, the error says so when the change is merged or abandoned.
- Nothing else is fetched and no forge is asked: what someone else pushed
  counts from the next fetch on, and on Gerrit from the next `update`. That one
  saves the topmost change still in the branch: a commit dropped or folded away
  here from above it is no longer compared.

`core::interdiff::between` then gives the two trees to diff:

- The pushed commits are replayed one by one onto the base of the local version
  (`git merge-tree`, in the object database only), as a rebase does, and the
  resulting tree is diffed against the local tip: upstream may have the bottom
  of the stack already. Equal base trees need no replay.
- From the first commit that conflicts, the rest is merged as one onto what
  replayed. A version holding a merge commit is merged as one from its base.
- A conflicted text file is read as both sides' changes instead of between
  markers: base lines either side removed are out, lines either side added are
  in, in the order the local version has them. Blocks both sides added are taken
  as they are when the local version has them whole, one after the other;
  otherwise a line next in both is in once, so that it cannot hide the same line
  added by the author. The diff therefore shows only what the resolution
  dropped, brought back, or wrote anew, a line that combines the edits of both
  sides included. A file both versions delete stays deleted, whatever upstream
  changed in it. A binary file, link or submodule is taken from the pushed
  version. The mode of a file is that of the side that changed it.
- When anything conflicted, a warning on stderr names the files, only those
  among the file tokens if there are any. Stdout holds the patch alone.

No line of the difference between the two trees is ever filtered out. No ref and
no configuration is written. File tokens and `-- <git args>` apply as usual.

### When an Unknown Option Is Given

Before the `--` separator, loom rejects it: an option loom does not define is an
error, with a tip to pass it after `--`. After the separator it is forwarded in
the order it was given, ahead of the pathspec loom builds from file tokens.

### When a Commit and a File Are Both Given

If the invocation contains both a commit token and a file token, the commit is
included in the `git diff` argument list before the `--` separator, and the
file path is appended after `--`. This limits the diff to the specified file
at the given commit.

## Target Resolution

Single tokens (not ranges) are resolved using `resolve_arg()` with the accept
list `[File, Commit]` — file resolution is tried before commit resolution.
This means a short ID that matches both a file and a commit is interpreted as a
file. See Spec 002 for the full resolution algorithm. With `--remote` the list
is `[Branch, File, Commit]`, and a range is an error.

Range endpoints use a lenient resolver: short ID and hash lookup are attempted,
but if resolution fails the raw token is passed to git unchanged. This allows
branch names, `HEAD`, `HEAD~N`, and tags to work in ranges without error.

## Conflict Recovery

`loom diff` is a read-only command and never runs a rebase. It does not save
`LoomState`, does not appear in the command trace, and does not support
`loom continue` or `loom abort`.

## Prerequisites

- A non-bare git repository (working directory required).
- For short ID resolution: upstream tracking configured on the current branch
  (same requirement as `git-loom status`).
- Short IDs are optional; full hashes and standard git references work without
  upstream tracking.
- `--remote` always needs that upstream tracking: it reads the weave, whatever
  names its target.

## Examples

```bash
git-loom diff ma -- --name-only
git-loom diff ab..HEAD -- -U5
git-loom diff ab ma
```

The last form becomes `git diff <hash-of-ab> -- <path-of-ma>`. Git performs
rendering and diagnostics, preserving pager, color, diff-driver, and external
diff configuration. See Spec 021 for forwarding semantics.
