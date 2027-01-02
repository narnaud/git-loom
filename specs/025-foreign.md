# Spec 025: Foreign Branches

> **Normative.** This document defines foreign branches: branches of someone else, woven in at a fixed commit, that loom never rewrites or pushes.

## CLI

```bash
git-loom merge --foreign [branch] [-a|--all]
```

Merges as Spec 005's `merge` does, then marks the branch. Conflicts with `--pr`.

## Mark

`branch.<name>.loomForeign = <hash>`: the full hash of the commit merged, the **pin**. Written once the merge landed, through `loom continue` too, so an aborted merge leaves none. Any other value, or none, fails every command that reads marks.

- A mark counts only on the integration branch whose first-parent line, above the base, holds a merge of the pin. Elsewhere it changes nothing.
- The pin, not the ref, says what is foreign: the ref may move while the branch is woven.
- `merge` clears a mark that does not count, once it lands. It refuses, with Spec 005's error, while another worktree's integration branch holds the pin or the branch's tip.

## Weave

- The merge of a pin is rebuilt as `merge -C <merge> <pin>`. It has no section, so its commits are in no todo line, and no `update-ref` names the branch.
- A commit upstream has is not foreign, whoever holds it.

## Commands

| Command | Behavior |
| --- | --- |
| `fold`, `swap`, `split`, `reword`, `drop` with a commit of the branch | Refused, as for any commit not in the weave |
| `branch --on` with a commit of the branch | Refused: `Commit `<short>` is foreign: loom never rewrites or pushes what `<name>` holds` |
| `commit -b`, `fold` onto, `drop`, `push`, `update <branch>` with the branch, or an own one whose tip it holds | Refused, the same with `Branch `<branch>`` |
| `commit` without `-b` | Does not offer the branch; typed, refused as with `-b` |
| `merge` of the branch, with or without `--foreign`, wherever its ref is | Refused: `Branch `<name>` is already woven here, as a foreign branch` |
| `merge` of a branch built on it | Refused: `Branch `<other>` is built on foreign branch `<name>`, which loom never rewrites` |
| `merge --foreign` of a branch that shares a commit above the upstream with the integration branch | Refused: `Branch `<name>` shares commit `<short>` with this integration branch, so loom could not keep it as it is` |
| `update <own>` when its remote branch is built on it | Refused: `Cannot update `<own>`: `<remote>` is built on foreign branch `<name>`` |
| `reword <branch> -m <new>` | Renames it, mark included. |
| `absorb` | Its commits are out of scope. |
| `unmerge` | Takes the merge out, keeps the ref and clears the mark. |
| `update` | Merges the same pin over the new upstream; does not follow the remote. Offers the branch for removal once upstream holds its tip and its pin, not when its remote branch is gone. Git's own rebase (Spec 010's fallback) is refused: `Cannot update with a foreign branch woven: <cause>` |
| `status` | ` foreign` after the remote indicator; `foreign` in the JSON (Spec 019). |

Every refusal comes before anything is changed, and names the way out.
