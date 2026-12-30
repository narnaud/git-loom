---
name: effort-vs-gain
description: Use before designing or writing any git-loom change (feature, bug fix, refactor), before acting on a review finding, and when reviewing a change. Checks that the work is in the project's scope and that the gain is worth the effort, then picks the smallest answer that meets the need - a refusal with a clear error rather than a repair, the case asked for rather than the generic feature.
---

# Effort vs Gain

Decide whether a change should exist, and at what size, before designing it.
Decide again each time the work grows: a new edge case, a review finding, a
patch larger than planned. The result is a few lines said to the user, never
a document.

## Need

State in one sentence who does what, and what goes wrong or is missing today.
An issue, a brief and a review finding are leads, not the requirement.

- Fix: how does a user get there (loom and everyday git, or git work nobody
  does by accident), how often, and what does it cost them: lost work, a
  wrong result, or one more command?
- Feature: which step of their work does it serve, and what do they do
  without it?
- Nobody has met it ("for completeness", "for symmetry", "in case"): no need.

## Scope

loom keeps independent feature branches woven into one integration branch.
Work is in scope when it serves someone on that branch: seeing the weave,
committing to its branches and rewriting them, updating, pushing for review,
recovering.

- git, the forge's tool, or an existing loom command or flag already does it
  well enough: build nothing, at most a line of docs. loom is not a general
  git front-end; `--` (Spec 021) and plain `git` reach the rest.
- A state that takes deliberate raw-git work to build, and that loom then
  meets, is out: a weave rearranged by hand into a shape no loom command
  produces, refs or loom's saved state changed under a paused operation.
  loom is not hardened against it: no repair, and a refusal only where it
  would lose work, for which an error message is enough. Nor is it
  documented: no spec, page or comment lists the ways to break loom with raw
  git. Everyday git next to loom (commit, add, stash, fetch) is not that.
- The CLI is the base: every operation is available there, in full, before
  anywhere else. The TUI and the GUI try to keep up, and may take a narrower
  version of a feature.
- A limit that a spec or the docs state is decided, not a new problem.

## Cost

Count what the change adds, not only its lines:

| Adds | Costs |
| --- | --- |
| Flag, command, config key | Spec, docs, five completion scripts, `skills/git-loom/SKILL.md`; a rename later is breaking |
| `LoomState` or `Rollback` field, resumable path | Every exit of Spec 014 to prove safe and to test |
| Parsing of git output | Each user config and locale that changes that output |
| The same in the TUI and the GUI | The change twice more |
| Edits to shared code (weave, session, key and mouse routing) | Conflicts with the other branches in progress |
| Special case | A spec rule, a test, and a reader who must know it |

## Smallest answer

Take the first that meets the need:

1. **Nothing.** Say what already covers it.
2. **Document the limit** in the spec and the command's page, if everyday
   work meets it.
3. **Refuse**: a check before anything is changed, whose error says what to
   do instead.
4. **The case asked for**, on a mechanism that exists; refuse the others.
5. **The general mechanism**, once two real cases need it or the narrow
   version would cost as much.

- Fix: a state loom gets wrong is first a state loom can refuse. Doing the
  action and repairing afterwards adds exits to prove safe; a guard adds one
  error. `git::refuse_staged_deletions_on_disk`, and `commit -b` on a branch
  with no merge of its own, are that choice. Repair what users meet in
  everyday work, where a refusal would stop them.
- Feature: build what the user does, not the family it belongs to.
  `diff --remote` compares a branch with what is pushed of it, which is what
  a review round needs; a diff between any two versions is the generic
  feature. No option, parameter or extension point without a caller.
- Data safety is not weighed (`CLAUDE.md` § Data Safety): a path that loses
  work gets closed. A refusal is often the cheapest way to close it.

## While working

- A decision holds for the size it was made at. A patch that turns out to
  need new state, a resumable path or a parser goes back to Smallest answer.
- A review finding gets its own pass: "refuse", "document" and "leave it" are
  valid resolutions, and a fix larger than the defect is not one.
- Code already written is not gain. Dropping a branch that costs more than it
  gives is a normal outcome.
- Leaving out something the request asks for by name is the user's call: give
  the options, the cost of each and a recommendation in a few lines.
  Otherwise take the smaller one and say what was left out and why.

## Output

Before the work: the need, the answer chosen, and what is left out. In a
review: **worth it** / **worth it, smaller** (name the smaller change) /
**not worth it** (say why) / **out of scope** (say whose job it is).
