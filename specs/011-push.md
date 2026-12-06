# Spec 011: Push

## Overview

`git loom push` pushes one woven feature branch to the remote, together with
the branches it is stacked on. It detects the remote type (plain Git, GitHub,
GitLab, Azure DevOps, Gerrit) and uses the appropriate push strategy. It never
pushes the integration branch.

## Why Push?

When working with stacked/woven feature branches, pushing a branch to a remote
varies significantly depending on the hosting platform:

- **Plain Git** needs `--force-with-lease` because the branch is rebased
- **GitHub** benefits from opening a pull request after pushing
- **Gerrit** requires a special `refs/for/` refspec

`git loom push` unifies these under one command with automatic remote detection.

## CLI

```bash
git-loom push [branch] [--no-pr] [-f|--force] [--title <title>] [--draft]
```

**Arguments:**

- `branch` (optional): Branch name or short ID. If omitted, an interactive
  picker is shown.

**Flags:**

- `--no-pr`: Push without creating a PR or Gerrit review. For GitHub and Azure
  DevOps, skips the `gh pr create` / `az repos pr create` step. For Gerrit,
  pushes directly to the branch ref instead of `refs/for/` (see below).
- `-f`, `--force`: Push with `--force` instead of the default
  `--force-with-lease --force-if-includes`. Needed when the lease check refuses
  a push that is intentional, for example after the remote branch was updated
  from elsewhere. It applies to every branch the push contains, not only the
  one named: a stack goes out in one `git push`, so forcing it overwrites the
  downstack and the re-published upstack too. Has no effect on a Gerrit
  `refs/for/` review push, which never forces. Under `loom tui` (Spec 020),
  where it is one key, the push asks first, naming every branch it forces.
- `--title <title>`: Title of the PR created for the named branch, not for
  the layers below it (see [PR Title and Description](#pr-title-and-description)).
  Conflicts with `--no-pr`. On a plain or Gerrit remote, which have no PR to
  give it to, it is refused before anything is pushed.
- `--draft` (alias `--wip`): The named branch's PR is a draft: created as one, or marked as one
  when it exists (GitHub, GitLab, Azure DevOps; see [Push
  Strategies](#push-strategies)). On Gerrit the review goes to
  `refs/for/<target>%wip`, which marks every change the push uploads
  work-in-progress — the whole relation chain, Gerrit having no per-change
  option. Like `--title`, it applies to the named branch, not to the layers
  below it. Conflicts with `--no-pr`; refused before anything is pushed on a
  plain remote, which has nothing to mark, and on GitHub or Azure DevOps
  without `gh`/`az`, which mark it: the push would otherwise leave an existing
  PR ready for review and say nothing. Nothing is ever taken out of draft: a
  push without `--draft` leaves a draft as it is.

**Behavior:**

- Resolves the target branch (explicit argument or interactive picker)
- Validates the branch is woven into the integration branch
- Works out the push plan: the branch, the branches below it in its stack,
  and the published branches above it that need re-pushing (see
  [Stacked Branches](#stacked-branches))
- Detects the remote type
- Pushes using the appropriate strategy

## Stacked Branches

A feature branch is **stacked** on another when its oldest commit's parent is
the other branch's tip — the same tip adjacency the status graph uses to draw
`│├─` between branches (spec 001). Stacks can be several branches deep.

A stack is **linear**: the weave replays the feature branches one after
another, so a branch built on another branch's tip either continues that stack
or is rebased off it (spec 004). Nothing ever sits beside a layer, and every
branch has at most one branch directly above it.

### What a push contains

Given `d` on `c` on `b` on `a` on `main`, `git loom push b`:

| Branches | Rule |
|----------|------|
| `a`, `b` | **Downstack**: the requested branch and everything below it. A stacked branch cannot be reviewed without the branches it is built on, and their PRs need the lower branches to exist on the remote. |
| `c` (published, out of step) | **Re-published upstack**: an upstack branch whose remote tracking ref is not at its tip (`Different`) — rewritten by the same rebase that rewrote `b`, carrying commits of its own, or both. Either way what is on the server no longer matches the stack, so it is pushed too, but never gets a PR created. |
| `d` (never pushed) | **Hint only**: `Not pushed above 'b': 'd'` with `Run `loom push d` to publish them`. It has no remote ref to keep in step, and creating one is the user's call. |
| upstack `Synced` / `Gone` | Skipped: nothing to update, or its PR was already merged or closed. |
| downstack `Gone` | Skipped: its PR was merged or closed and the branch deleted on the remote, so pushing it would resurrect it. The layer above takes its place and targets what it was stacked on, or `main` when it becomes the bottom. The requested branch is pushed whatever its remote status. |

The hint names the topmost branch left alone: the stack is linear, so pushing
that one publishes every branch below it.

All these branches go out in a single `git push --atomic` (one lease check,
one round trip, and a lease refused on any branch leaves every branch
untouched on the server), except on GitLab where each branch is pushed
separately because the merge-request push options differ per branch. Gerrit is unaffected: a
`refs/for/` push of the requested branch already uploads its whole ancestry as
a relation chain.

```bash
git-loom push b
# ✓ Pushed `a`, `b` to `origin`
#   Re-pushed above `b`: `c`
# ! Not pushed above `b`: `d`
#   Run `loom push d` to publish them
```

### PR base per layer

Each pushed branch is a **layer** whose PR targets the branch below it; the
bottom layer targets the upstream target branch (`main`). A branch this push
leaves off the remote — merged, or never pushed — is no target: the layer
above it takes the nearest branch below that the push does leave there, and
`main` when there is none:

| Remote | Base handling |
|--------|---------------|
| GitHub | `--base <below>` on creation; an existing PR whose base differs is retargeted with `gh pr edit --base` (`PR updated: <url>` with `Retargeted to `a``). |
| GitLab | `-o merge_request.target=<below>` on each branch's push. GitLab renders dependent MRs and retargets them on merge itself. A re-published layer is pushed without `merge_request.create`: the target option updates its existing MR, and none is created. |
| Azure DevOps | Refused — see below. |
| Gerrit | Unchanged: `refs/for/<upstream>`; Gerrit builds the relation chain. |

**Unsupported stacks.** A stack whose PRs the forge cannot chain is refused
before anything reaches the remote, with one message whatever the forge:

```
✗ Cannot create stacked PRs: `b` is stacked on `a`
  › <why>
  › <remedy>, or push without PRs (`--no-pr`)
```

| Forge | Why | Remedy |
|-------|-----|--------|
| Azure DevOps | `Azure DevOps has no stacked pull requests`: `az repos pr update` cannot retarget an existing one either, so a stack would land as PRs whose base says nothing a reviewer can rely on | `Land `a` first` |
| GitHub without `gh` | `Stacked pull requests need `gh`: <install url>`: `--base`, retargeting and stack registration all go through it, and no link carries them | `Install it` |

`--no-pr` still pushes the whole plan.

When a lower branch has landed upstream and `loom update` has rebased the
integration branch, the stack simply shrinks: the next branch becomes the
bottom and its PR is retargeted to `main` (GitHub normally does this by itself
when the lower PR merges). It shrinks the same way before `loom update` runs:
a lower branch whose remote ref is already gone is dropped from the push.

### GitHub stack registration

GitHub links stacked PRs through a *Stack* object on top of the base-branch
chain. After the PRs exist, loom reconciles it through `gh api`, reading each
PR's `stack` field (`GET repos/{owner}/{repo}/pulls/{n}`, bottom to top):

| Memberships (bottom → top) | Action |
|----------------------------|--------|
| none in a stack | `POST repos/{owner}/{repo}/stacks` with `{"pull_requests":[bottom, …, top]}` |
| bottom ones in stack `S`, rest in none | `POST repos/{owner}/{repo}/stacks/S/add` with the rest (`Stack #S extended with N PRs`, N the PRs added, `1 PR` for one) |
| bottom one a foreign branch's PR (Spec 025) in stack `S`, rest in none | `GET repos/{owner}/{repo}/stacks/S` first. Its `pull_requests[]` lists the members bottom first, each with `number`, `state`, `draft`, `merged_at`, `head.ref`, `head.sha` and `base.ref`. When an open member other than the foreign PR is based on its `head.ref`, the stack is left alone (Spec 025); else it is extended as above. A failed or unreadable `GET` is a failed lookup (below) |
| all in the same stack | nothing (`Stack #S already links these N PRs`) |
| anything else | warn and leave the stacks alone |
| a membership lookup failed | warn (`Could not read the GitHub stack of these PRs`) and leave the stacks alone; a failed read is never taken for "not in a stack" |

Nothing is persisted locally: the stack is derived from the branch topology on
each push and GitHub's Stack object is the source of truth. Registration runs
whenever the push looks after more than one branch's PR — its downstack and
the re-published layers above together — on the contiguous run of layers (from
the bottom) that all have a PR and each target the layer below. A branch with
nothing below it still forms a chain when a re-published branch sits above it,
whose PR targets it. The
Stacks API requires every PR's base to be the previous PR's head, so a layer
skipped in between — an upstack branch that was already in sync — ends the
run: with `d` re-published above a synced `c`, only `a` and `b` are linked.
If the API call fails — for example on a
host without stacked pull requests — the PR bases are still in place and a
warning points at `gh extension install github/gh-stack` and `loom trace`.

**PR creation.** Missing PRs are created directly with `gh pr create`
(title and description as in
[PR Title and Description](#pr-title-and-description)), never through the
`--web` form, which leaves the PR uncreated until submitted so a stack could
not be registered in the same run. Each created PR's URL is printed
(`PR created: <url>`); no browser is ever opened.

**Forks.** GitHub does not support stacks across forks. In a fork setup
(pushing to `origin`, PRs on `upstream`) a warning is printed once,
`Stacked pull requests are not supported across forks — PRs target `main``,
every layer's PR targets the upstream branch, and no stack is registered.
Every layer still gets its PR: missing ones are created directly, as in any
stack, only the registration step is skipped.

**Agent mode.** PRs are created as in a terminal (spec 019), except that a
layer needing a title it was not given cannot ask for one: it is reported
(`PR not created for `b`: it has several commits and no `--title``) and,
having no PR, ends the run of layers the stack registration links, like any
other layer without one.

```bash
git-loom push b          # b stacked on a, no PRs yet
# ✓ Pushed `a`, `b` to `origin`
# ✓ PR created: https://github.com/owner/repo/pull/41
# ✓ PR created: https://github.com/owner/repo/pull/42
# ✓ Stack #7 registered with 2 PRs
```

### Creating a stack locally

A stack is a topology, not a flag. The ways to get one:

- `git loom branch part-1 --on <commit inside feature>` — placing a branch on a
  commit inside another branch's section splits it in two stacked layers
  (spec 005).
- `git loom branch b --on a` then `git loom commit -b b` — a branch co-located
  with `a` becomes a stacked layer as soon as it receives its own commit
  (spec 004, co-located branch splitting).

Amending any layer works as usual (`fold` files into a commit, `absorb`,
`reword`): the weave rebase rewrites the layers above it too, and the next push
of any layer re-publishes them. `git loom commit -b a` and
`git loom fold <commit> a` accept a *lower* layer (spec 004).

After the bottom PR merges, `git loom update` rebases the integration branch
and the stack shrinks from the bottom; with `loom.pruneGoneBranches` the merged
local branch is removed too.

## Remote Type Detection

The remote type is settled once per repository, first match wins:

1. **Explicit config**: `git config loom.remoteType` — values: `github`, `gitlab`, `azure`, `gerrit`, `plain`. An unknown value is warned about and treated as unset.
2. **Auto-detection**, saved as `loom.remoteType`:
   - remote URL contains `github.com` → GitHub
   - remote URL contains `gitlab` → GitLab
   - remote URL contains `dev.azure.com` → Azure DevOps
   - remote URL is `ssh://` on port 29418, Gerrit's SSH port → Gerrit
   - `.git/hooks/commit-msg` contains "gerrit" (case-insensitive) → Gerrit
3. **Menu**: nothing detected, so the user picks from every type (GitHub,
   GitLab, Azure DevOps, Gerrit, Plain Git), in the CLI or as a `loom tui`
   popup; the pick is saved as `loom.remoteType`. Cancelling saves nothing.
   Agent mode answers `needs_input` instead (Spec 019).

Saving means a later change of URL or hook is not re-detected: change
`loom.remoteType` instead. A plain push still surfaces the MR link the server
prints (see [Plain](#plain-default)).

Only `git loom push` asks and saves. The detection helper is also used
non-interactively (e.g. by `git loom update` to resolve the fork push remote),
where it reads the config, then auto-detects, then falls back to Plain, without
saving.

## Push Remote Selection

Detection priority (first match wins):

1. **Explicit config**: `git config loom.pushRemote <remote>` — specify the remote name to push to
2. **GitHub fork convention**: if the integration remote is named `upstream` and `origin` exists, push to `origin`
3. **Fallback**: integration branch's remote

The integration remote and the upstream target branch are the integration
branch's `branch.<name>.remote` and `.merge`, never cut from the upstream's
name: a remote name can hold a `/`. A local upstream (remote `.`) is on no
remote, so `loom.pushRemote` stands in for the integration remote, remote
type detection included; without it push refuses before asking anything.

This allows fork workflows where the integration branch tracks the upstream repository but branches are pushed to a personal fork. For non-standard remote names, set `loom.pushRemote` explicitly.

## PR Messages

GitHub, GitLab and Azure DevOps report a push alike: one success line naming
every branch pushed, then one line per PR the push looks after, bottom first.

```
✓ Pushed `a`, `b` to `origin`
  › Re-pushed above `b`: `c`
✓ PR updated: https://github.com/owner/repo/pull/41
✓ PR created: https://github.com/owner/repo/pull/42
```

`PR created` names a PR this push opened, `PR updated` one that existed (GitLab
tells them apart by the branch alone, see [GitLab](#gitlab)); a retargeted PR
adds `Retargeted to `a``. With `--draft` the named branch's line reads `Draft PR
created: <url>`, or adds `Marked as draft` under `PR updated` when this push
converted it — under the retarget warning when that failed, the two being
separate calls; a PR that already was a draft gets no word, like one whose
base already fit (GitLab, which does not say, is always reported as marked). A
conversion that failed is warned about (`Could not mark <url> as draft — see
`loom trace``) and the PR reported as it is. The success line carries the
server's `remote:` links as on a plain remote, except its new-PR hint (GitHub's
`/pull/new/`,
Azure's `pullrequestcreate`), which the PR lines stand for — kept when loom
cannot build the forge's new-PR form (below). GitHub then adds its stack line
([GitHub stack registration](#github-stack-registration)).

A pushed branch loom would open a PR for but leaves without one gets one
warning, whatever the cause (a re-published layer is never one):

```
! PR not created for `a`: `gh` is not installed
  › Create it at https://github.com/owner/repo/compare/main...a?expand=1
  › Install `gh` to have loom create it: https://cli.github.com
```

| Cause | Reason | Last hint |
|-------|--------|-----------|
| CLI missing | `` `gh` is not installed `` / `` `az` is not installed `` | `Install `gh` to have loom create it: <install url>` |
| Agent mode, several commits, no `--title` (spec 019) | `` it has several commits and no `--title` `` | `Re-run with `loom push a --title <title>`` |
| CLI call failed | `` `gh pr create` failed — see `loom trace` `` (`az repos pr create` alike) | none |
| GitLab printed only its create form | `GitLab did not create it` | none |

`Create it at` is the forge's new-PR form, which shows the open PR instead when
there is one; the line is left out when no form can be built:

| Forge | Form |
|-------|------|
| GitHub | `https://github.com/<owner/repo>/compare/<base>...<head>?expand=1`, `head` being `<fork-owner>:<branch>` in a fork; left out unless the target remote's host is `github.com` |
| Azure DevOps | `<org-url>/<project>/_git/<repo>/pullrequestcreate?sourceRef=<branch>&targetRef=<base>`, left out when the remote URL lacks the project or repository |
| GitLab | the `merge_requests/new` link GitLab printed |

Branch names in a built form are percent-encoded, `/` and `:` kept; Azure's
project and repository are copied from the remote URL, already encoded. `gh` and `az` are
probed (`--version`) before the push, so a stack they are missing for is
refused untouched ([Unsupported stacks](#pr-base-per-layer)); a lone branch
without them is pushed and gets the warning.

Gerrit and plain remotes have no PR step: their success line carries the
`remote:` URLs the server printed.

Agent mode records all of the above in the `push` object of its `ok` line
([The push report](019-agent.md#the-push-report)).

## Push Strategies

### Plain (default)

```bash
# a lone branch
git push --force-with-lease --force-if-includes -u <remote> <branch>
# a stack: every branch of the plan in one push
git push --force-with-lease --force-if-includes --atomic -u <remote> <branch>...
```

A `remote.<name>.push` mapping, or `push.default = upstream`, sends a branch
where git sends it. A destination that is a foreign branch's remote branch is
refused before anything is pushed, and while any branch is foreign each
`<branch>` is given as `refs/heads/<branch>:<destination>` (Spec 025).

Uses `--force-with-lease` because woven branches are frequently rebased and
need force pushing. `--force-if-includes` adds an extra safety check that the
local ref includes the remote ref. Which branches a push carries, and the
`--atomic` guarantee over them, are covered in
[Stacked Branches](#stacked-branches) above.

After pushing, any `remote:` lines containing an `http(s)` URL are surfaced as
indented continuation lines below the success message. This shows the MR/PR
creation link that servers like GitLab print on push, even when the remote type
was not detected as GitLab.

### GitHub

```bash
# the plain push above: one branch, or the whole plan atomically
git push --force-with-lease --force-if-includes [--atomic] -u <remote> <branch>...
# If PR exists:
#   Pushed `feature-a` to `origin`
#   PR updated: https://github.com/owner/repo/pull/42
# If no PR, it is created (in a stack, targeting the branch below)
gh pr create --head <head> --base <target> --repo <owner/repo> --title <t> --body <b>
#   PR created: https://github.com/owner/repo/pull/43
# and an existing PR whose base is wrong is retargeted
gh pr edit <n> --repo <owner/repo> --base <branch below>
# --draft adds --draft; an existing PR that is not a draft (`isDraft`) is converted
gh pr ready --undo <n> --repo <owner/repo>
```

Pushes the branch with `--force-with-lease` (same safety as plain), then
checks whether a PR already exists for the branch using `gh pr list`. Its
`--head` filter matches the branch name in every fork of the repository, so
the result is narrowed to the PR whose head lives in the push remote's
repository (`headRepositoryOwner`), so a stranger's PR from a same-named
branch is not reported, retargeted, or taken for ours. That owner comes from
the push remote's URL; in the rare setup where it cannot be read, the first
match stands in and the narrowing does not apply. If a PR exists, prints its
URL. If no PR exists, creates the PR via the `gh` CLI with an auto-generated
title and description (see [PR Title and Description](#pr-title-and-description)
below) and prints its URL. Without `gh`, see [PR Messages](#pr-messages).

**Fork workflow:** When the integration branch tracks `upstream/main` (a fork
setup), feature branches are pushed to `origin` (the user's fork) instead.
The `--head` argument is prefixed with the fork owner (e.g. `user:branch`)
and `--repo` points to the upstream repository so the PR targets the correct
repo.

**gh account:** GitHub only lets the head repository's owner or
collaborators open a PR from it, and `gh`'s active account may be another one.
When `gh auth status --hostname github.com --json hosts --show-token` lists
several accounts, every `gh` call acts as the first that can push to the push
remote's repository (`gh api --hostname github.com repos/<owner>/<repo> --jq
.permissions.push` prints `true`), passed as `GH_TOKEN`. The account named
after the owner is tried first, then the active one, and probing stops at the
first hit; this covers both a fork and a shared repository. Otherwise, or when
the user set `GH_TOKEN`/`GITHUB_TOKEN`, `gh` keeps its own account. Tokens
never reach the trace.

**Upstream branch skip:** If the branch being pushed is the upstream target
branch itself (e.g. pushing `main` when tracking `origin/main`), PR creation
is skipped and the push falls back to the plain force-with-lease strategy.

### GitLab

```bash
# one push per layer, because the MR options differ per branch
git push --force-with-lease --force-if-includes \
    -o merge_request.create -o merge_request.target=<branch below> -u <remote> <branch>
# a re-published layer keeps its MR: the target option without merge_request.create
git push --force-with-lease --force-if-includes \
    -o merge_request.target=<branch below> -u <remote> <branch>
# --title adds -o merge_request.title=<title> to the named branch's push,
# --draft adds -o merge_request.draft, which marks its MR new or not
# ✓ Pushed `feature-a` to `origin`
# ✓ PR created: https://gitlab.com/group/repo/-/merge_requests/42
```

Uses GitLab [push options](https://docs.gitlab.com/ee/user/project/push_options.html)
so the server creates a merge request (or points to the existing one) as part of
the push. No extra CLI tool is required. GitLab prints the same MR link for a
new MR and an existing one, so it is reported as `PR created` when the branch
was not on the remote before the push and `PR updated` otherwise; a layer the
push leaves unchanged gets no line, the server printing nothing for it. The
layers go out one push each and are named in one success line once all are
through; a push that fails after some layers landed names those first, with
their PR lines.

If the branch being pushed is the upstream target branch itself, the MR push
options are skipped and it falls back to a plain push.

### Azure DevOps

```bash
# the plain push above: one branch, or the whole plan atomically
git push --force-with-lease --force-if-includes [--atomic] -u <remote> <branch>...
# If PR exists:
#   Pushed `feature-a` to `origin`
#   PR updated: https://dev.azure.com/org/project/_git/repo/pullrequest/42
# If no PR:
# always for one branch: a stacked branch never gets this far
az repos pr create --output json --source-branch <branch> --target-branch <target> \
    --org <org-url> --project <project> --repository <repo>
#   PR created: https://dev.azure.com/org/project/_git/repo/pullrequest/43
# --draft adds --draft true; an existing PR that is not a draft (`isDraft`) is
# converted by its id, which `az repos pr update` locates with --org alone
az repos pr update --id <id> --draft true --org <org-url>
```

Pushes the branch with `--force-with-lease` (same safety as plain), then checks
whether a PR already exists for the branch using `az repos pr list`. If a PR exists,
prints its URL. If no PR exists, creates the PR via the `az` CLI with an
auto-generated title and description (see
[PR Title and Description](#pr-title-and-description) below) and prints the URL
built from the JSON it returns. No browser is ever opened. The organization,
project and repository are read from the remote URL and passed explicitly,
because az stops auto-detecting the project and repository once `--org` is
given; `--detect` stands in for all three only when the URL cannot be parsed.
Legacy `<org>.visualstudio.com` remotes are unsupported: not detected, not
parsed, and `--detect` fails on them.
Without `az`, see [PR Messages](#pr-messages).

### Gerrit

```bash
git push <remote> <branch>:refs/for/<target>
# --draft: the review and every change uploaded with it are work-in-progress
git push <remote> <branch>:refs/for/<target>%wip
```

Uses the Gerrit `refs/for/` refspec to create or update a change. No topic is
set — Gerrit keeps whatever topic the change already has. The success line
names the refspec target, `%wip` included.

It sets no upstream, so on success it saves each uploaded branch's tip (the
requested branch and the downstack it carries as a relation chain) as
`branch.<name>.loomGerritRevision`, for the status remote indicator (Spec 001).
`loom update` refreshes it from the server (Spec 010).

After pushing, stderr from the git push command is captured and scanned for
review URLs. Lines starting with `remote:` that contain `http://` or `https://`
are extracted and displayed below the success message as indented continuation
lines.

## PR Title and Description

When creating a new PR (GitHub or Azure DevOps), git-loom auto-generates the
title and description from the commits the PR contains: those between its base
and the branch tip. For a layer stacked straight on its base — the usual case —
that is the branch's own commits, not those of the branches below it. When the
base is further down, because a fork's PRs target the trunk or because the
layer below was dropped as merged, the PR's diff spans the branches in between
and the description spans them too, so it always describes what a reviewer
sees:

- **`--title`** (named branch only): the PR title. The description is built
  as for multiple commits, even from a single one.
- **Single commit**: the commit subject becomes the PR title and the commit
  body becomes the PR description.
- **Multiple commits**: the user is prompted for a PR title via an
  interactive input naming the branch (`PR title for `b``); agent mode cannot
  ask, so that PR is not created (see [PR Messages](#pr-messages)). The
  description is built by concatenating all commit messages (oldest to
  newest), separated by `---` dividers. Each entry includes the commit subject
  and body.
- **No commits** (empty branch): `--title`, else the branch name, is the title,
  with an empty description.

Change-Id trailers (both forms, Spec 002) are left out of the description.

On GitLab the server builds the MR itself; `--title` is passed as
`merge_request.title`, which GitLab also applies to an existing MR.

Merge commits in the branch are skipped when gathering commit messages.

## Branch Selection

- **Explicit argument**: Resolved via `resolve_arg()` with `accept = [Branch]` — see spec 002. Must be a woven branch.
- **Interactive picker**: Lists woven, non-hidden branches from `info.branches` via `cliclack::select`
- No "create new" option (unlike commit — we're pushing existing branches)

**Hidden branches** (`loom.hideBranchPattern`, spec 001) are never pushed.
`loom push local-x` is refused (`Branch `local-x` is hidden and is never
pushed`), and so is a branch whose downstack contains one (`Branch `b` is
stacked on hidden branch `local-a`, which is never pushed`), since pushing
`b` would publish `local-a` with it; both point at renaming the branch or
changing the pattern. Hidden branches above the requested one are neither
re-published nor hinted, as `loom status` never shows them.

## Error Cases

### No woven branches

```bash
git-loom push
# error: No woven branches to push. Create a branch with 'git loom branch' first.
```

### Branch not woven

```bash
git-loom push stray-branch
# error: Branch 'stray-branch' is not woven into the integration branch.
```

### Target is not a branch

```bash
git-loom push abc123
# error: Target must be a branch, not a commit.
```

### Forge CLI not installed (GitHub, Azure DevOps)

```bash
git-loom push feature-a
# ✓ Pushed `feature-a` to `origin`
# ! PR not created for `feature-a`: `az` is not installed
#   › Create it at https://dev.azure.com/org/project/_git/repo/pullrequestcreate?sourceRef=feature-a&targetRef=main
#   › Install `az` to have loom create it: https://learn.microsoft.com/cli/azure/install-azure-cli

git-loom push feature-b        # stacked on feature-a, GitHub without gh
# ✗ Cannot create stacked PRs: `feature-b` is stacked on `feature-a`
#   › Stacked pull requests need `gh`: https://cli.github.com
#   › Install it, or push without PRs (`--no-pr`)

git-loom push feature-a --draft    # GitHub without gh
# ✗ `--draft` needs `gh` to mark the pull request: https://cli.github.com
#   › Install it, or push without `--draft` and mark the draft on the forge
```

### Push fails (e.g., no network)

```bash
git-loom push feature-a
# error: git push ... failed:
# fatal: Could not read from remote repository.
```

## Examples

### Push to a plain remote

```bash
git-loom push feature-a
# Pushed `feature-a` to `origin`
```

### Push to GitHub (with gh CLI)

```bash
git-loom push feature-a
# Pushed `feature-a` to `origin`
# PR created: https://github.com/owner/repo/pull/42
```

### Push to Azure DevOps (with az CLI)

```bash
git-loom push feature-a
# Pushed `feature-a` to `origin`
# PR created: https://dev.azure.com/org/project/_git/repo/pullrequest/42
```

### Push to Gerrit

```bash
git-loom push feature-a
# Pushed `feature-a` to `origin` (Gerrit: `refs/for/main`)
#   › https://gerrit.example.com/c/project/+/12345
```

### Interactive branch selection

```bash
git-loom push
# ? Select branch to push
# > feature-a
#   feature-b
#   feature-c
# Pushed `feature-a` to `origin`
```

### Override remote type via config

```bash
git config loom.remoteType gerrit
git-loom push feature-a
# Pushed `feature-a` to `origin` (Gerrit: `refs/for/main`)
#   › https://gerrit.example.com/c/project/+/12345
```

## Gerrit --no-pr Behavior

When `--no-pr` is used with a Gerrit remote, the push goes directly to the
branch ref (not `refs/for/`), which creates or updates a remote branch rather
than a Gerrit change.

**If the branch starts with `wip/`:** pushed directly (no prompt) — Gerrit
projects typically allow users to delete their own `wip/` branches.

**If the branch does not start with `wip/`:** an interactive prompt is shown,
since creating a non-`wip/` remote branch in Gerrit requires a project admin
to delete it later:

```
? Branch `feature-a` is not prefixed with `wip/` — a Gerrit admin will be needed to delete the remote branch later
> Push as `feature-a` (admin required to delete it later)
  Push as `wip/feature-a` instead
  Cancel
```

- **Push as-is**: pushes `feature-a` to `remote/feature-a` with `--force-with-lease`
- **Push as `wip/<branch>`**: pushes with `-u` and refspec `feature-a:wip/feature-a` — no admin needed to delete it
- **Cancel**: aborts with `Push cancelled`

## Design Decisions

### Force-with-lease for all pushes

Woven branches are rebased as part of normal loom operations (fold, drop,
commit). Force pushing is expected, but `--force-with-lease` prevents
accidentally overwriting changes pushed from another machine. This applies
to all remote types (plain, GitHub, and Gerrit's underlying push).

### A refused push names the flag

The lease pair refuses a branch the remote has moved, and the forges move one
routinely: landing the pull request below a stacked branch rebases it
server-side onto the new base, leaving a tip this clone never held.
`--force-if-includes` refuses every later push of that branch from then on, and
no local command makes that tip reachable — git's own hint, to pull first,
would only merge back content the branch already carries.

So a refused push says which flag gets past it:

```
✗ git push failed
  › If `feature-a` has diverged on the remote, push again with `loom push feature-a -f`
```

The command is the one that was run, forced: `--no-pr` survives it, since
without it the re-run would open a pull request that was deliberately declined,
and on Gerrit push a review instead of a branch; so does `--draft`, without
which the re-run would open the PR ready for review. `--title` is left to the
user to retype.

Nothing is checked before saying this. Whether the remote holds anything worth
keeping is a question only someone who can look at it can answer, and the
answer is not always "force" — a colleague's commit and a forge's rebase
leave the branch in the same shape from here. What the user cannot easily guess
is the flag, so that is what is offered; typing it is the part that makes it
their decision.

A push that already carried `-f`, and a failure that was not a refused push, are
left exactly as they were. A refused push is one git reports a `[rejected]` ref
for (the lease, a non-fast-forward); credentials, the network, a hook, or a
server's `[remote rejected]` are not, and forcing would not get past them.

### Forge CLIs as optional dependencies

Neither `gh` nor `az` is required for a branch of its own: the push succeeds
and links the forge's new-PR form instead of creating the PR. A GitHub stack
needs `gh`, its PR chain being what no link can express; `--draft` needs the
CLI, which is what marks the PR.

### GitHub Fork Workflow

In a fork setup where the integration branch tracks `upstream/main`, the push
remote is automatically switched to `origin` (the user's fork). PR creation
targets the upstream repository by resolving the `upstream` remote URL. The
`--head` argument includes the fork owner prefix so GitHub can match the PR
source correctly.

### One branch and its dependencies

Each push names one branch. What goes out with it is not a choice but a
consequence of the stack: the branches below it, which its review depends on,
and the published branches above it that the same rebase rewrote. Independent
branches are never pushed together — that would be confusing and error-prone.

## Prerequisites

- Must be in a git repository with a working tree (not bare)
- Current branch must be an integration branch (has upstream tracking)
- At least one woven branch must exist
- Network access to the remote (for `git push`)
- Git 2.43 or later (checked globally at startup)
- `gh` CLI 2.81+ (optional, for GitHub PR creation; `auth status --json`)
- `az` CLI (optional, for Azure DevOps PR creation)
- GitLab 15.0+ for `--draft` (`merge_request.draft`)
