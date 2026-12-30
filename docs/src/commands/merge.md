# merge

Weave an existing branch into the integration branch.

To take a branch back out, use [`unmerge`](unmerge.md). To create a new branch, use [`branch`](branch.md) or [`commit -b`](commit.md).

## Usage

```
git loom merge [<branch>] [--all] [--foreign]
git loom merge --pr <number>
```

### Arguments

| Argument | Description |
|----------|-------------|
| `<branch>` | A local branch, or a remote one such as `origin/feature-x`. A picker opens if omitted. |

### Options

| Option | Description |
|--------|-------------|
| `-a, --all` | Also list remote branches that have no local branch |
| `--pr <number>` | Merge a pull request (GitHub), merge request (GitLab) or change (Gerrit) instead of a branch |
| `--foreign` | The branch is someone else's: never rewrite or push it |

## What It Does

Merges the branch so it gets its own section in `git loom status`. Merging a remote branch first creates a local branch tracking it.

A branch can be woven into only one integration branch at a time. `merge` refuses a branch already woven here or into another [worktree](worktree.md)'s integration branch, as well as a branch with nothing to merge. It refuses a branch built on a woven branch, too: a stack is woven by a single merge. If yours starts below the tip of the woven branch, rebase it onto that tip first; then, back on the integration branch, unmerge the woven branch and merge yours. It also refuses while the working tree has unresolved conflicts, a staged submodule change, or a file removed from the index with `git rm --cached` but kept on disk, and when the branch deletes a file you changed or changes one you deleted, since your change could not be put back over it.

The merge is one transaction: your staged and unstaged changes are set aside, the branch is merged, then your changes are put back on top — staged ones staged again where possible.

### Pull requests

`--pr` merges a pull request of the remote the integration branch tracks: a GitHub pull request, a GitLab merge request, or a Gerrit change, of which it takes the latest patch set. Azure DevOps is not supported. It fetches the pull request's head into a local `pr/<number>`, which tracks nothing: `loom update` leaves it as fetched, and `loom push` would publish it as a new branch of your own. From there `pr/<number>` is a branch like any other: when you are done with it, `git loom drop pr/<number>` takes it out and deletes it. To test a newer version of the pull request, drop it and merge the pull request again.

It needs no `gh` or `glab`, and takes a closed pull request too. It refuses a pull request whose `pr/<number>` already exists (merge that branch by its name), and one the integration branch already holds. For one built on the tip of a woven branch, unmerge that branch, then run `merge --pr <number>` again. One that starts below that tip would come in without the branch's later commits: fetch it into `pr/<number>` yourself (`git fetch origin pull/<number>/head:pr/<number>` on GitHub), rebase that onto the tip, then, back on the integration branch, unmerge the woven branch and merge `pr/<number>`. A pull request stacked on another brings that other's commits too.

### Someone else's branch

loom rewrites the branches it holds: a commit on one, or an `update`, rebases the others. Use `--foreign` for a colleague's branch you only want to test with. loom merges it at the commit it is at and keeps it there, and `status` shows it as `foreign`.

- Commands that would change the branch or its commits are refused, and so is pushing it.
- A branch of yours cannot be built on it, nor it on one of yours.
- No other woven branch can share commits with it, a second colleague's branch included.
- `update` keeps it as it is, even when its remote branch moved or was deleted. For its new version: `git loom unmerge <branch>`, `git branch -f <branch> origin/<branch>`, then `git loom merge --foreign <branch>`.
- `git loom unmerge <branch>` makes it an ordinary branch again. Do that too once it landed rebased or squashed.
- For a pull request: `git loom merge --pr <number>`, `git loom unmerge pr/<number>`, then `git loom merge --foreign pr/<number>`.

## Examples

### Merge a branch

```bash
git loom merge feature-auth
# ✓ Merged `feature-auth` into integration branch
```

### Pick one, remote branches included

```bash
git loom merge --all
# ? Select branch to merge ›
#   feature-auth
#   origin/feature-logging
```

### Test with a colleague's branch

```bash
git loom merge --foreign origin/feature-logging
# ✓ Merged `feature-logging` into integration branch
```

### Merge a pull request

```bash
git loom merge --pr 42
# ✓ Fetched pull request #42
# ✓ Merged `pr/42` into integration branch
```

## Conflicts

If the merge conflicts, it pauses:

```bash
git loom merge feature-auth
# ! Conflicts detected — resolve them with git, then run:
#   › loom continue   to complete the merge
#   › loom abort      to cancel and restore original state
```

```bash
git add <resolved-files> && git loom continue
# ✓ Merged `feature-auth` into integration branch
```

If your uncommitted changes overlap what the merge brings in, putting them back conflicts and the merge pauses the same way. A binary file cannot show conflict markers: loom leaves your version in it, and `git checkout HEAD -- <file>` takes the merge's instead.

[`loom abort`](abort.md) at any point returns to where the merge started — the merge undone, your changes back as they were — and drops whatever was done in between.

See [`continue`](continue.md) and [`abort`](abort.md).
