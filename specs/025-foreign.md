# Spec 025: Foreign Branches

> **Normative.** This document defines foreign branches: branches woven into the integration branch that loom merges at a fixed tip and never rewrites, targets or pushes.

A foreign branch is someone else's (a colleague's open pull request). Its local ref follows its remote branch, never the integration branch.

## CLI

```bash
git-loom merge --foreign [branch]
```

`--foreign` merges `[branch]` as Spec 005's `merge` does (a remote branch gets its local tracking branch first, `--all` and the picker included), and marks it foreign. Every other command takes no new argument; `branch <new> --on <foreign>` stacks an own branch on it (see [Stacking](#stacking-own-branches)).

## Marking

| Rule | Behavior |
| --- | --- |
| Key | `branch.<name>.loomForeign = true`. Set before the merge, so a paused merge keeps it, and after its state is saved; `loom abort` unsets it as `unmerge` does, unless the branch was foreign before the merge. Read as a git boolean; anything else is not foreign. |
| Lifetime | `git branch -m` carries it, `git branch -D` removes it. `unmerge` unsets it; a failure to unset only warns. Every worktree sees it. |
| Unpublished | loom never deletes or force-moves a foreign ref whose tip holds commits that no remote-tracking ref holds and nothing left behind keeps. For a deletion that is every other local branch but an own one at a tip the deletion takes out, and the integration tip only while its merge stays. For a refresh it is its remote branch before the fetch. `drop <name>` is refused: `Foreign branch `<name>` holds <n> commit(s) no remote branch holds`, ``Delete it with `git branch -D <name>` if you do not need them``. `update` keeps it and warns the same instead of removing it, and a refresh keeps it pinned (see [Update](#update)). |
| Pin tips | The same holds for a pinned tip its ref moved off: no command takes a pin out or replaces it while its tip holds commits that neither a remote-tracking ref nor a local branch the command leaves where it is holds (for `unmerge`, every local branch its rebase does not move). `drop` and `unmerge` are refused before anything changes: `Foreign branch `<name>`'s merged tip <short> holds <n> commit(s) no remote branch holds`, ``Move the branch there first (`git branch -f <name> <short>`) to keep them``. `update` keeps the pin (see [Update](#update)). |
| Deletion | `drop <name>` deletes the ref it vetted only while it is still at that tip, by compare-and-swap (Spec 010's `git update-ref -d`, refused for a branch checked out in a worktree). A ref that moved since (another worktree committed on it while the question was open) is kept: `Kept branch `<name>`: it moved after it was checked (was <short>)`, the error of a drop that rewrites nothing, and a warning once the rebase took its merges out, followed by `Unmerged `<name>` from integration branch`. |
| Checked out | With a foreign branch checked out, every command that builds on the integration branch is refused before it changes anything: `Branch `<name>` is foreign: loom never rewrites, targets or pushes it`, `Switch to an integration branch` (`commit` reports it under its own integration-branch error). `status` and `show` read it as any branch. |
| Woven elsewhere | A foreign branch is woven into one integration branch at most, as an own one is: `merge --foreign` refuses a branch woven into another worktree's integration branch as Spec 005 says, foreign already or not. |
| Woven here | An integration branch weaves a foreign branch when HEAD holds its local or remote-tracking tip above the base, or that tip holds a merge parent on the first-parent line (its ref moved on past it). Every rule below reads only the foreign branches woven here: another one owns, pins and holds back none of this integration branch's commits, and `update` here never refreshes or moves it. The push destination check reads every foreign branch. |

## Weave

A section holding a foreign branch ref, at its tip or moved onto an inner commit, is pinned at the tip its merge holds (see Spec 004). So is a merge of no branch whose parent a foreign branch's local or remote-tracking tip holds (its ref moved on past it), named after that branch unless a section at the ref is (the branch merged again there). Each pinned section merges its own tip:

- Serialization emits no `reset`/pick/`label`/`update-ref` block for it. Its integration merge is `merge -C <orig> <tip-sha> # Merge branch '<name>'`, or `merge <tip-sha> # Merge branch '<name>'` for a new merge. The rebase therefore leaves its commits and its ref alone.
- Its commits are every non-merge commit of `<base>..<tip>` that the upstream lacks, kept for status and upstream filtering; merge commits inside a foreign branch are allowed. A commit the upstream holds is never foreign, though a foreign branch built on a newer upstream than the base holds it.
- A section whose tip carries an own branch and no foreign one, and whose first-parent walk meets a foreign commit, is an own section stacked on it: see [Stacking](#stacking-own-branches). One whose commits above that commit (or the base) hold a foreign commit, however the weave assigns its refs (merged in), is refused by the weave: `Branch `<own>` has foreign branch `<name>` merged in, which loom does not support`. A section whose tip carries no own branch, or a foreign one beside it, stays pinned whole.
- A commit on the integration branch's first-parent line that a foreign branch holds is refused by the weave: `Commit `<short>` on `<integration>` belongs to foreign branch `<name>`, which loom does not support`.
- `update`'s fallback to git's own rebase (Spec 010) is refused while any branch is foreign, since it would replay them: `Cannot update: <cause>` / `Git's own rebase would rewrite foreign branches`. A refusal below reaches `update` as the weave makes it, never the fallback.
- An own branch is a feature branch as Spec 001 lists them: a local counterpart of the integration branch's upstream is none.
- A foreign branch holding a woven own commit is refused by the weave, by `merge --foreign` before anything changes, and by `update` for a new remote tip whose commits above the merged tip and the new upstream hold one: `Foreign branch `<name>` is built on branch `<own>`, which loom does not support`.
- Each refusal the weave makes above names its way out on a second line: ``Clear its mark: `git config --unset branch.<name>.loomForeign` ``.
- `merge --foreign` refuses before anything changes whatever the weave would refuse once the branch is merged and marked, with the first line only. The merge is made in memory and read with every marked branch, as the weave reads them after it.
- A plain `merge`, while any branch is marked foreign, refuses the same way whatever the weave would refuse once the branch is merged, with both lines.

### Guards

Every weave mutation that would rewrite a pinned section or one of its commits fails before anything is rewritten. Commands check first, with the errors below; the weave refuses too.

| Command | Refused | Exact error |
| --- | --- | --- |
| `fold`, `swap`, `reword`, `split`, `drop` (commit) | a source or target commit of a foreign branch | `Commit `<short>` belongs to foreign branch `<name>`, which loom never rewrites` |
| `fold` | a foreign target branch | `Branch `<name>` is foreign: loom never rewrites, targets or pushes it` |
| `commit -b <foreign>` | the target | same branch error |
| `branch --on <commit of a foreign branch>` | a commit that is not its local tip or a pin's tip (its remote-tracking tip alone is neither) | `Cannot stack a branch inside foreign branch `<name>`: stack it on the tip (`--on <name>`)` |
| `push <foreign>` | the target | same branch error |
| `unmerge <foreign>` or an own branch at its tip, `drop <foreign>` | an own branch stacked on a section it takes out | `Branch `<name>` has `<own>` stacked on it`, `Unmerge `<own>` first` |

A commit several foreign branches hold belongs to the one whose tip it is, else the nearest (fewest commits above it); the errors name that branch.

`reword` of a foreign branch name renames it (no rewrite). `drop <foreign>` and `unmerge <foreign>` are otherwise allowed (Spec 008, Spec 005), and take out every section pinned at a tip of it. An own branch at a foreign tip keeps none of its commits: `drop <own>` deletes only its ref, and `drop <foreign>` removes the section and its merge, parking the own branch at the base; only another foreign branch at the tip keeps them. `drop` of a foreign ref inside another foreign branch's merged tip deletes only the ref. The `commit` picker and the `push` picker leave foreign branches out. `absorb` leaves foreign commits out of scope: hunks blamed on them are skipped as `out of scope`.

## Stacking own branches

An own branch may be stacked on a foreign branch's tip, as on any layer (Spec 011): `branch <new> --on <foreign>` (or `--on` its tip commit) creates the ref there, co-located with the foreign branch, and `commit -b <new>` gives it its first commit. Own-on-own-on-foreign chains are ordinary own stacks above it.

| Rule | Behavior |
| --- | --- |
| Boundary | Walking an own section's first parents from its tip, the first commit a woven foreign branch's local tip holds that the upstream lacks, or a pinned tip, ends the section; a remote-tracking tip never does. That commit is the pinned tip; the own section holds only the commits above it. |
| Serialization | The own section is `reset <pinned-tip-sha>` (a raw hash, no label), then its own picks, `label` and `update-ref` lines for own refs only. The pinned section still emits nothing. |
| Merge | The stack is merged once, at its top (Spec 004's model): the foreign branch is reached through the own section and keeps no merge of its own. `commit -b <new>` turns the foreign merge into the own branch's (a new merge message), as Spec 004's co-located split does. A weave built by hand with both merges keeps both. |
| Leaving | When the last own section on a foreign branch without a merge leaves (`unmerge`, `drop`, or its last commit dropped), its merge becomes the foreign branch's again, by hash. |

One merge per stack keeps the foreign tip an ancestor of HEAD through the own commits, draws the pair as one stack (`│├─`, Spec 001), and gives `push` the same downstack it walks for own stacks. A second merge of the foreign tip would add nothing to HEAD's content.

The foreign ref and its commits are never rewritten: no `update-ref` names it and no pick replays its commits.

## Update

After the integration and push remote fetches, `update` fetches each other remote a foreign branch tracks (`branch.<name>.remote`, never `.`), once per remote, as it fetches the push remote (Spec 010): branches only, pruned, a failure only warns.

The weave is partitioned from the refs as they were before the fetch. Before upstream filtering, each foreign branch's following pin (the one at its local tip, else the newest) is refreshed (Spec 010):

| Remote branch (`branch.<name>.merge`) | Effect |
| --- | --- |
| Missing upstream config | Kept pinned at its merged tip. |
| Gone | Section and merge dropped, the own refs at its tip parked at the base as `drop <foreign>` parks them; the ref stays; offered for removal as gone. |
| Tip contained by the merged tip | Kept pinned. |
| Tip contained by the new upstream | Section and merge dropped, the ref left where it is whatever it holds; offered for removal as merged once the new upstream holds the local ref's tip too. |
| Local tip holds commits no remote-tracking ref holds, nor its remote branch before the fetch | Kept pinned: `Branch `<name>` has commits its remote branch lacks; not following its remote branch`. |
| Otherwise | Pinned at the remote tip, merge commits allowed. |

A section the table drops (gone or landed) leaves only while a ref the update leaves alone still reaches its tip once the rebase lands: a remote-tracking ref after the fetch, a foreign ref, or a local branch HEAD does not weave. A pin the table moves to a new remote tip is replaced only on the same terms, with the remote branches of the refs that follow before the fetch counted and those refs themselves not, as they move off it. Otherwise it stays pinned at its merged tip, moves no ref, is not offered for removal, and warns: ``Nothing but `<integration>` holds foreign branch `<name>`'s merged tip <short>; kept it merged``.

Every marked ref at a following pin, its owner and each foreign ref at its tip, goes through the table. A shared pin stays while any of them keeps it, and is dropped once all are gone. It never splits: when one follows its remote branch and another stays or is gone, or two follow different tips, the update is refused: `Cannot update: foreign branches `<a>` and `<b>` share a tip, and their remote branches went different ways`, ``Drop one of them first (`loom drop <b>`)``.

A branch checked out in another worktree stays pinned at its merged tip, its remote branch gone or not, and is not offered for removal as gone: `Branch `<name>` is checked out in another worktree; not following its remote branch`.

The removal offer (Spec 010) names a foreign branch only when it was woven here before the update, through `loom continue` too: one woven into another integration branch is that one's update's to offer.

`loom update <foreign>` is refused: `Branch `<name>` is foreign: `loom update` follows its remote branch by itself`. `loom update <own>` runs after the refresh. For an own branch stacked on a foreign one, an own ref at its tip included, it takes only its remote's commits above the refreshed foreign tip, an own ref at the tip splitting off as `commit -b` splits it; a remote not stacked on that tip is refused, one at the branch's own tip too: `Cannot update `<own>`: `<remote>` is not stacked on foreign branch `<name>`'s tip`. For any other own branch a remote holding foreign commits is refused: `Cannot update `<own>`: `<remote>` holds commits of foreign branch `<name>``.

Upstream filtering never drops single commits of a pinned section; it drops the whole section only when the new upstream contains its tip.

An own section stacked on a refreshed foreign branch resets to the new remote tip, so the rebase moves the own commits onto it. An own ref at the old tip without commits of its own (co-located, or parked there when its last commit left) moves to the new tip too: `reset <new-tip-sha>`, then its `update-ref`. When the foreign section is dropped (landed or gone), every own section stacked on it resets to `onto` instead and its own commits replay on the new upstream.

After the rebase completes (directly or through `loom continue`) and before its state is deleted, each ref moves to its section's new tip with `git update-ref <ref> <new> <old>`, reported as `Updated foreign branch `<name>` (<hash> <subject>, was <old hash>)`. `<old>` is the ref's tip when the move is planned, so a ref left behind catches up even when its section was not refreshed. A ref checked out in another worktree (as Spec 004 counts it) is left alone with a warning: `Branch `<name>` is checked out in another worktree; left at <short>`; one no longer at `<old>` (moved by anyone) too: `Branch `<name>` moved during the update; left at <short>`; one already at `<new>` is left as is, and one whose `<new>` HEAD does not hold is not moved. When the worktrees cannot be listed, no ref moves and the update fails with its state kept; `loom continue` moves them. `loom continue` moves nothing, and finishes nothing, while the update's rebase has not landed (Spec 014). An abort moves nothing. The persisted `update` context carries these moves as `foreign_moves` (`name`, `old`, `new`; Spec 014).

## Push

A foreign branch is never pushed and never a push target. Pushing an own branch stacked on one pushes only the own layers (Spec 011's downstack, cut at the foreign branch); Spec 011's upstack walk stops below a branch at a foreign commit. The foreign branch is the owner (see [Guards](#guards)) of the first commit down the pushed branch's first parents a foreign branch holds, whether the downstack shows its ref there, an own ref (cut too), or none (its ref moved on past HEAD):

| Rule | Behavior |
| --- | --- |
| PR base | The bottom own layer targets the foreign branch's remote branch (`branch.<name>.merge`). An existing PR with another base is retargeted, as for any layer. A foreign branch without an upstream is refused unless `--no-pr` or the remote is plain, which opens no PR: `Foreign branch `<name>` has no remote branch for a PR to target`. |
| Open PR | On GitHub the foreign branch's remote must be the PR repository and the foreign branch must have an open PR there, else: `Cannot create a PR stacked on foreign branch `<name>``, `Its remote branch is not on `<repo>``, `Push without PRs (`--no-pr`)`, or `Foreign branch `<name>` has no open PR on `<repo>``, `A PR stacked on it needs one to target`, `Push without a PR (`--no-pr`)`. Checked before anything is pushed. |
| Stack | The chain registered is [foreign PR, own PRs…] (Spec 011). Foreign PR at the top of stack `S` (no open PR of `S` is based on its branch): `S` is extended with the own PRs (Spec 011). Below the top: left as it is, `Stack #S has PRs above #<n> — left as it is`, `Fix the stack on GitHub or with `gh stack``. In no stack: a new stack of all of them, the foreign PR included (Spec 011), with the notice ``Linked `<name>`'s PR #<n> into the new stack (it is a colleague's PR)``. |
| Destination | A pushed own branch whose destination is a foreign branch's remote branch, whether or not a fetch pruned its remote-tracking ref, is refused before it is pushed. The push reaches that branch when the foreign branch's remote is the push remote, or fetches from any of the push remote's push URLs (scheme, user, port, trailing `/` and `.git` aside): `Cannot push `<branch>`: `<remote>/<destination>` is foreign branch `<name>`'s remote branch`, ``Rename it first (`loom reword <branch> -m <new-name>`)``. The destination is where git sends the branch, read from config without the network: the first `remote.<name>.push` refspec with a destination whose source matches, else `branch.<branch>.merge` under `push.default = upstream`, else the branch's name; one outside `refs/heads/` writes no branch. While any branch is marked foreign, the push names that destination itself (`refs/heads/<branch>:<destination>`), so git writes the ref checked and no other; without one it names the branch alone. Gerrit's `wip/` choice pushes to `wip/<branch>`, checked once chosen. Gerrit's review push writes no branch and is not checked. |
| Forges | Plain and GitLab push the own layers (GitLab's target option names the foreign remote branch, which must be on the push remote, else refused as on GitHub with `Its remote branch is not on `<remote>``). Azure DevOps, a fork setup, and Gerrit's review push are refused before the push: `Cannot create a PR stacked on foreign branch `<name>``, `<why>`, `Push without PRs (`--no-pr`)`. |

## Status

The foreign branch and the own branch stacked on it are drawn as one stack (Spec 001); status JSON reports the own group's `stacked_on` as the foreign group. The foreign marker is unchanged. A foreign branch whose ref moved on past a pin is listed at that pin's tip, as is an own ref there.

`loom status` appends ` foreign` (dimmed) after the branch's remote indicator. Status JSON adds `"foreign": true|false` to every `branches[].names[]` entry (Spec 019); additive, schema stays 1.

The TUI and GUI offer no foreign branch or commit as a place to fold, move or commit to (Specs 020, 024).

## Conflicts

A foreign merge that conflicts on replay stops the rebase like any merge; the owning command's recovery applies (Spec 014). `merge -C` reuses the message only, so the user resolves again on every update that conflicts.

## Out of scope

Rerere; a foreign ref moved back below the tip an own section is stacked on (the own walk then takes the commits above it for own); a merged tip that neither the foreign ref nor its remote-tracking ref holds any longer (the ref moved by hand, or by another integration branch's update, to a tip off its history), which the weave then takes for an own section; TUI and GUI affordances beyond not offering foreign targets in commands that already refuse them.
