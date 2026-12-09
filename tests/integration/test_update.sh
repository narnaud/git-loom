#!/usr/bin/env bash
# Integration tests for: gl update
set -euo pipefail
source "$(dirname "$0")/helpers.sh"

# ── PRECONDITIONS ─────────────────────────────────────────────────────────────

describe "precond: not in a git repository"
new_tmpdir TMP_NOGIT
CODE=0
(cd "$TMP_NOGIT" && NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update >/dev/null 2>&1) || CODE=$?
assert_exit_fail "$CODE" "precond_not_git_repo"
rm -rf "$TMP_NOGIT"

describe "precond: detached HEAD"
setup_repo_with_remote
git -C "$WORK" checkout -q --detach HEAD
gl_capture update
assert_exit_fail "$CODE" "precond_detached_head"
assert_contains "$OUT" "detached" "precond_detached_msg"

describe "precond: branch with no upstream tracking"
setup_repo_with_remote
git -C "$WORK" branch --unset-upstream integration
gl_capture update
assert_exit_fail "$CODE" "precond_no_upstream"
assert_contains "$OUT" "no upstream" "precond_no_upstream_msg"

# ── ALREADY UP TO DATE ────────────────────────────────────────────────────────

describe "already up-to-date: succeeds and reports updated branch"
setup_repo_with_remote
out=$(gl update 2>&1)
assert_exit_ok $? "already_up_to_date_ok"
assert_contains "$out" "Fetched latest changes"  "already_up_to_date_fetched"
assert_contains "$out" "Rebased onto upstream"   "already_up_to_date_rebased"
assert_contains "$out" "Updated branch"          "already_up_to_date_success_msg"

# ── FETCH AND REBASE NEW UPSTREAM COMMITS ─────────────────────────────────────

describe "new upstream commit: integration rebased on top"
setup_repo_with_remote
OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "test@test.com"
git -C "$OTHER" config user.name "Test"
git -C "$OTHER" config core.autocrlf false
commit_file_in "$OTHER" "Upstream feature" "upstream.txt"
git -C "$OTHER" push -q origin

old_head=$(head_hash)
out=$(gl update 2>&1)
assert_exit_ok $? "upstream_new_ok"
assert_contains "$out" "Fetched latest changes"  "upstream_new_fetched"
assert_contains "$out" "Rebased onto upstream"   "upstream_new_rebased"
assert_contains "$out" "Updated branch"          "upstream_new_success_msg"
# Integration HEAD moved forward (merged upstream)
new_head=$(head_hash)
assert_ne "$old_head" "$new_head" "upstream_new_head_advanced"
assert_log_contains "Upstream feature" "upstream_new_commit_in_log"

describe "new upstream commit: output includes upstream short hash"
assert_contains "$out" "origin/" "upstream_remote_name_in_msg"

# ── LOCAL COMMITS PRESERVED ───────────────────────────────────────────────────

describe "local commits on integration are preserved after rebase"
setup_repo_with_remote
commit_file "Local integration work" "local.txt"
local_msg=$(head_msg)

OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "test@test.com"
git -C "$OTHER" config user.name "Test"
git -C "$OTHER" config core.autocrlf false
commit_file_in "$OTHER" "Remote upstream work" "remote.txt"
git -C "$OTHER" push -q origin

out=$(gl update 2>&1)
assert_exit_ok $? "local_commits_preserved_ok"
assert_log_contains "Local integration work" "local_commits_still_in_log"
assert_log_contains "Remote upstream work" "remote_commit_in_log"

# ── DIRTY WORKING TREE (AUTOSTASH) ────────────────────────────────────────────

describe "dirty working tree is preserved via autostash"
setup_repo_with_remote
# Commit a tracked file so we can modify it
commit_file "Tracked base" "tracked.txt"

OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "test@test.com"
git -C "$OTHER" config user.name "Test"
git -C "$OTHER" config core.autocrlf false
commit_file_in "$OTHER" "Upstream while dirty" "upfile.txt"
git -C "$OTHER" push -q origin

# Create an uncommitted modification
write_file "tracked.txt" "dirty content"

out=$(gl update 2>&1)
assert_exit_ok $? "dirty_tree_ok"
assert_contains "$out" "Rebased onto upstream" "dirty_tree_rebased"
assert_file_content "tracked.txt" "dirty content" "dirty_tree_change_preserved"

# ── WOVEN BRANCHES SURVIVE REBASE (--update-refs) ─────────────────────────────

describe "woven feature branch ref is updated after rebase"
setup_repo_with_remote
create_feature_branch "g-woven"
switch_to g-woven
commit_file "Woven commit A" "woven-a.txt"
commit_file "Woven commit B" "woven-b.txt"
local_tip=$(head_hash)
switch_to integration
weave_branch "g-woven"

OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "test@test.com"
git -C "$OTHER" config user.name "Test"
git -C "$OTHER" config core.autocrlf false
commit_file_in "$OTHER" "Upstream progress" "progress.txt"
git -C "$OTHER" push -q origin

out=$(gl update 2>&1)
assert_exit_ok $? "woven_survive_ok"
assert_contains "$out" "Rebased onto upstream" "woven_survive_rebased"
assert_branch_exists "g-woven" "woven_survive_branch_exists"
# The feature branch tip changed (was rebased)
new_tip=$(branch_oid "g-woven")
assert_ne "$local_tip" "$new_tip" "woven_survive_ref_updated"
assert_contains "$(git -C "$WORK" log g-woven --oneline)" "Woven commit B" "woven_survive_tip_msg"

# ── GONE UPSTREAM CLEANUP ─────────────────────────────────────────────────────

describe "--yes removes a local branch whose remote tracking branch was deleted"
setup_repo_with_remote
# Create and push a feature branch, then weave it so commits are merged
create_feature_branch "g-gone-branch"
switch_to g-gone-branch
commit_file "Gone branch commit" "gone.txt"
git -C "$WORK" push -q -u origin g-gone-branch >/dev/null
switch_to integration
weave_branch "g-gone-branch"
# Delete it on the remote
git -C "$WORK" push -q origin --delete g-gone-branch >/dev/null
# gl update with --yes should fetch (prune), detect gone, and remove
out=$(gl update --yes 2>&1)
assert_exit_ok $? "gone_yes_ok"
assert_contains "$out" "gone upstream" "gone_yes_warning"
assert_contains "$out" "g-gone-branch"  "gone_yes_branch_listed"
assert_contains "$out" "Removed branch" "gone_yes_branch_removed"
assert_branch_not_exists "g-gone-branch" "gone_yes_branch_deleted"

describe "agent mode lists a gone branch and keeps it"
setup_repo_with_remote
create_feature_branch "g-gone-branch"
switch_to g-gone-branch
commit_file "Gone branch commit" "gone.txt"
git -C "$WORK" push -q -u origin g-gone-branch >/dev/null
switch_to integration
weave_branch "g-gone-branch"
git -C "$WORK" push -q origin --delete g-gone-branch >/dev/null
out=$(gl update --agent 2>&1)
assert_exit_ok $? "gone_agent_ok"
assert_contains "$out" "gone upstream" "gone_agent_warning"
assert_contains "$out" "Skipped removing branches (agent mode)" "gone_agent_skipped"
assert_branch_exists "g-gone-branch" "gone_agent_branch_kept"


describe "--yes removes only gone branches, not live ones"
setup_repo_with_remote
# A live branch (has remote)
create_feature_branch "g-live-branch"
switch_to g-live-branch
commit_file "Live branch commit" "live.txt"
git -C "$WORK" push -q -u origin g-live-branch >/dev/null
switch_to integration
weave_branch "g-live-branch"
# A gone branch (also woven so safe_delete can remove it)
create_feature_branch "h-gone-only"
switch_to h-gone-only
commit_file "Gone only commit" "goneonly.txt"
git -C "$WORK" push -q -u origin h-gone-only >/dev/null
switch_to integration
weave_branch "h-gone-only"
git -C "$WORK" push -q origin --delete h-gone-only >/dev/null
out=$(gl update --yes 2>&1)
assert_exit_ok $? "gone_selective_ok"
assert_branch_not_exists "h-gone-only"  "gone_selective_gone_removed"
assert_branch_exists     "g-live-branch" "gone_selective_live_kept"

# ── SUBMODULE UPDATE ──────────────────────────────────────────────────────────

describe "submodule update runs when .gitmodules is present"
setup_repo_with_remote

# Create a submodule repo in the temp dir
SUB_REMOTE="$TMPROOT/sub-remote.git"
SUB_SEED="$TMPROOT/sub-seed"
git init -q "$SUB_SEED"
git -C "$SUB_SEED" config user.email "test@test.com"
git -C "$SUB_SEED" config user.name "Test"
git -C "$SUB_SEED" config core.autocrlf false
echo "submod content" > "$SUB_SEED/sub.txt"
git -C "$SUB_SEED" add sub.txt
git -C "$SUB_SEED" commit -q -m "Sub initial"
git clone -q --bare "$SUB_SEED" "$SUB_REMOTE"
rm -rf "$SUB_SEED"

# Add the submodule; pass protocol.file.allow=always via -c so the internal
# git-clone spawned by submodule-add inherits the permission (file:// is
# disallowed by default since Git 2.38.1).
(cd "$WORK" && git -c protocol.file.allow=always submodule -q add "$SUB_REMOTE" mysubmod)
git -C "$WORK" commit -q -m "Add submodule"

out=$(gl update 2>&1)
assert_exit_ok $? "submodule_ok"
# The spinner animation is skipped when stdout is not a terminal — captured
# output contains only the final line, no "Updating submodules..." frames.
assert_not_contains "$out" "Updating submodules" "submodule_spinner_no_frames"
assert_contains "$out" "Updated submodules" "submodule_spinner_stop"

# ── CHERRY-PICKED UPSTREAM COMMITS ARE FILTERED ───────────────────────────────

describe "cherry-picked feature commit is filtered from rebase"
setup_repo_with_remote
# Enable histogram diff algorithm — this triggers different hunk merging
# between `git log -p` (respects config) and `git diff-tree -p` (ignores it,
# always uses Myers). The resulting patch-IDs differ, which was the root cause
# of the bug where cherry-picked commits weren't detected during update.
git -C "$WORK" config diff.algorithm histogram

# Push a doc file to upstream so the merge-base includes it.
# The doc has sections that produce different diff hunks under histogram
# vs Myers when rewritten — this is key to triggering the bug.
SETUP="$TMPROOT/setup"
git clone -q "$TMPROOT/remote.git" "$SETUP"
git -C "$SETUP" config user.email "test@test.com"
git -C "$SETUP" config user.name "Test"
git -C "$SETUP" config core.autocrlf false
cat > "$SETUP/doc.md" << 'ORIGINAL'
# Title

## Overview

Some overview text here.

## CLI

```bash
command [--yes]
```

**Arguments:**

- `--yes` / `-y`: Skip the prompt.

**Behavior:**

- Validates the current state
- Fetches all changes
- Rebases local commits
- Updates submodules
- On conflict, reports the error
- After success, proposes to remove branches

## What Happens

1. **Validation**:
   - HEAD must be on a branch
   - Must have upstream tracking

2. **Fetch**:
   - All changes are fetched
   - Tags are force-updated

## Conflict Handling

When conflicts occur:
- The operation pauses
- User resolves manually

## Prerequisites

- Git 2.38 or later
- Must be in a git repository
ORIGINAL
git -C "$SETUP" add doc.md
git -C "$SETUP" commit -q -m "Add doc"
git -C "$SETUP" push -q origin
rm -rf "$SETUP"
# Fetch so WORK sees the new upstream base
git -C "$WORK" fetch -q origin
git -C "$WORK" rebase -q "$(git -C "$WORK" rev-parse --abbrev-ref --symbolic-full-name @{u})"

create_feature_branch "cherry-feat"
switch_to cherry-feat
# Rewrite the doc (produces different hunks under histogram vs Myers)
cat > "$WORK/doc.md" << 'UPDATED'
# Title

## Overview

Some overview text here.

## CLI

```bash
command [--yes]
```

**Flags:**

- `--yes` / `-y`: Skip the prompt.

## What Happens

### Normal Update

**What changes:**

1. **Validation**:
   - HEAD must be on a branch
   - Must have upstream tracking

2. **Fetch**:
   - All changes are fetched
   - Tags are force-updated
   - Deleted remote branches are pruned

**What stays the same:**
- Feature branch refs are kept in sync
- Merge topology is preserved

## Conflict Recovery

When conflicts occur:
- State is saved
- User resolves manually
- Continue or abort

## Prerequisites

- Git 2.38 or later
- Must be in a git repository
UPDATED
git -C "$WORK" add doc.md
git -C "$WORK" commit -q -m "Rewrite doc"
switch_to integration
weave_branch "cherry-feat"

# Upstream recreates the same change (simulates cherry-pick with different OID)
OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "upstream@test.com"
git -C "$OTHER" config user.name "Upstream"
git -C "$OTHER" config core.autocrlf false
base_branch=$(git -C "$OTHER" rev-parse --abbrev-ref HEAD)
cat > "$OTHER/doc.md" << 'UPDATED'
# Title

## Overview

Some overview text here.

## CLI

```bash
command [--yes]
```

**Flags:**

- `--yes` / `-y`: Skip the prompt.

## What Happens

### Normal Update

**What changes:**

1. **Validation**:
   - HEAD must be on a branch
   - Must have upstream tracking

2. **Fetch**:
   - All changes are fetched
   - Tags are force-updated
   - Deleted remote branches are pruned

**What stays the same:**
- Feature branch refs are kept in sync
- Merge topology is preserved

## Conflict Recovery

When conflicts occur:
- State is saved
- User resolves manually
- Continue or abort

## Prerequisites

- Git 2.38 or later
- Must be in a git repository
UPDATED
git -C "$OTHER" add doc.md
git -C "$OTHER" commit -q -m "Rewrite doc"
git -C "$OTHER" push -q origin "$base_branch"

out=$(gl update -y 2>&1)
assert_exit_ok $? "cherry_pick_filter_ok"
assert_contains "$out" "Rebased onto upstream" "cherry_pick_rebased"
assert_log_contains "Rewrite doc" "cherry_pick_commit_in_log"
assert_branch_not_exists "cherry-feat" "cherry_pick_branch_removed"

describe "partially cherry-picked branch keeps remaining commits"
setup_repo_with_remote
create_feature_branch "partial-cherry"
switch_to partial-cherry
commit_file "Partial F1" "pf1.txt"
commit_file "Partial F2" "pf2.txt"
commit_file "Partial F3" "pf3.txt"
switch_to integration
weave_branch "partial-cherry"

# Upstream cherry-picks only F1
OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "upstream@test.com"
git -C "$OTHER" config user.name "Upstream"
git -C "$OTHER" config core.autocrlf false
# Recreate F1's change on upstream (simulates cherry-pick with different OID)
base_branch=$(git -C "$OTHER" rev-parse --abbrev-ref HEAD)
echo "Partial F1" > "$OTHER/pf1.txt"
git -C "$OTHER" add pf1.txt
git -C "$OTHER" commit -q -m "Partial F1"
git -C "$OTHER" push -q origin "$base_branch"

out=$(gl update 2>&1)
assert_exit_ok $? "partial_cherry_ok"
assert_contains "$out" "Rebased onto upstream" "partial_cherry_rebased"
assert_contains "$(git -C "$WORK" log partial-cherry --oneline)" "Partial F2" "partial_cherry_f2_kept"
assert_contains "$(git -C "$WORK" log partial-cherry --oneline)" "Partial F3" "partial_cherry_f3_kept"

describe "fully cherry-picked branch is handled gracefully"
setup_repo_with_remote
create_feature_branch "full-cherry"
switch_to full-cherry
commit_file "Full F1" "ff1.txt"
commit_file "Full F2" "ff2.txt"
switch_to integration
weave_branch "full-cherry"

# Upstream cherry-picks both commits
OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "upstream@test.com"
git -C "$OTHER" config user.name "Upstream"
git -C "$OTHER" config core.autocrlf false
# Recreate both changes on upstream (simulates cherry-pick with different OIDs)
base_branch=$(git -C "$OTHER" rev-parse --abbrev-ref HEAD)
echo "Full F1" > "$OTHER/ff1.txt"
git -C "$OTHER" add ff1.txt
git -C "$OTHER" commit -q -m "Full F1"
echo "Full F2" > "$OTHER/ff2.txt"
git -C "$OTHER" add ff2.txt
git -C "$OTHER" commit -q -m "Full F2"
git -C "$OTHER" push -q origin "$base_branch"

out=$(gl update -y 2>&1)
assert_exit_ok $? "full_cherry_ok"
assert_contains "$out" "Rebased onto upstream" "full_cherry_rebased"
assert_log_contains "Full F1" "full_cherry_f1_in_log"
assert_log_contains "Full F2" "full_cherry_f2_in_log"
assert_contains "$out" "fully merged upstream" "full_cherry_merged_warning"
assert_contains "$out" "Removed branch" "full_cherry_branch_removed"
assert_branch_not_exists "full-cherry" "full_cherry_branch_deleted"

# ── WOVEN BRANCH LANDING UPSTREAM ─────────────────────────────────────────────

describe "branch fast-forwarded upstream leaves the rest of the weave intact"
setup_repo_with_remote
create_feature_branch "stays"
switch_to stays
commit_file "Stays F1" "stays1.txt"
switch_to integration
weave_branch "stays"

create_feature_branch "lands"
switch_to lands
commit_file "Lands F1" "lands1.txt"
switch_to integration
weave_branch "lands"

# `lands` is merged upstream as a fast-forward: origin/main becomes its tip
base_branch=$(git -C "$WORK" rev-parse --abbrev-ref --symbolic-full-name @{u} | sed 's|^origin/||')
git -C "$WORK" push -q origin "lands:$base_branch"

out=$(gl update -y 2>&1)
assert_exit_ok $? "lands_upstream_ok"
assert_log_contains "Stays F1" "lands_upstream_other_branch_kept"
assert_eq "$(git -C "$WORK" rev-parse HEAD^2)" "$(git -C "$WORK" rev-parse stays)" "lands_upstream_still_woven"
assert_branch_not_exists "lands" "lands_upstream_merged_branch_removed"
assert_branch_exists "stays" "lands_upstream_live_branch_kept"

describe "stacked inner branch merged upstream is removed, outer branch keeps its commit"
setup_repo_with_remote
create_feature_branch "inner"
switch_to inner
commit_file "Inner I1" "inner1.txt"
git -C "$WORK" branch outer inner
switch_to outer
commit_file "Outer O1" "outer1.txt"
switch_to integration
weave_branch "outer"

# `inner` lands upstream as a fast-forward; `outer` still has O1 on top
base_branch=$(git -C "$WORK" rev-parse --abbrev-ref --symbolic-full-name @{u} | sed 's|^origin/||')
git -C "$WORK" push -q origin "inner:$base_branch"

out=$(gl update -y 2>&1)
assert_exit_ok $? "stacked_merged_ok"
assert_contains "$out" "fully merged upstream" "stacked_merged_warning"
assert_contains "$out" "Removed branch inner" "stacked_merged_inner_removed_msg"
assert_branch_not_exists "inner" "stacked_merged_inner_removed"
assert_branch_exists "outer" "stacked_merged_outer_kept"
assert_branch_exists "$base_branch" "stacked_merged_local_base_kept"
assert_eq "$(git -C "$WORK" rev-parse HEAD^2)" "$(git -C "$WORK" rev-parse outer)" "stacked_merged_outer_still_woven"
assert_eq "$(git -C "$WORK" log --format=%s -1 outer)" "Outer O1" "stacked_merged_outer_commit"
assert_eq "$(git -C "$WORK" rev-parse outer^)" "$(git -C "$WORK" rev-parse "origin/$base_branch")" "stacked_merged_outer_on_upstream"

# ── UPDATING A BRANCH FROM ITS REMOTE ─────────────────────────────────────────

# Push a feature branch, then push more commits to it from another clone.
# Usage: push_feature_then_remote_commit <branch> <remote commit message>
push_feature_then_remote_commit() {
    local name="$1" msg="$2"
    git -C "$WORK" push -q -u origin "$name" >/dev/null 2>&1
    new_tmpdir OTHER_ROOT
    OTHER="$OTHER_ROOT/other"
    git clone -q "$TMPROOT/remote.git" "$OTHER"
    git -C "$OTHER" config user.name "Other"
    git -C "$OTHER" config user.email "other@test.com"
    git -C "$OTHER" config core.autocrlf false
    git -C "$OTHER" checkout -q "$name"
    commit_file_in "$OTHER" "$msg" "remote-$name.txt"
    git -C "$OTHER" push -q origin "$name"
}

describe "update <branch>: takes the remote's commits"
setup_repo_with_remote
create_feature_branch "g-behind"
switch_to g-behind
commit_file "Behind B1" "behind1.txt"
switch_to integration
weave_branch "g-behind"
push_feature_then_remote_commit g-behind "Behind B2 from elsewhere"
old_tip=$(git -C "$WORK" rev-parse --short g-behind)
out=$(gl update g-behind 2>&1)
assert_exit_ok $? "update_branch_ok"
assert_contains "$out" "Updated branch g-behind with origin/g-behind" "update_branch_reported"
assert_contains "$out" "was $old_tip)" "update_branch_old_tip_reported"
assert_eq "$(git -C "$WORK" log --format=%s -2 g-behind | tr '\n' ' ')" "Behind B2 from elsewhere Behind B1 " "update_branch_commits"
assert_eq "$(git -C "$WORK" rev-parse HEAD^2)" "$(git -C "$WORK" rev-parse g-behind)" "update_branch_still_woven"
assert_log_contains "Behind B2 from elsewhere" "update_branch_in_integration"

describe "update <branch> in agent mode reports the branch"
setup_repo_with_remote
create_feature_branch "g-behind"
switch_to g-behind
commit_file "Behind B1" "behind1.txt"
switch_to integration
weave_branch "g-behind"
push_feature_then_remote_commit g-behind "Behind B2 from elsewhere"
gl_capture_json update g-behind --agent
assert_exit_ok "$CODE" "update_branch_agent_ok"
assert_contains "$(json_line)" '"status":"ok"' "update_branch_agent_status"
assert_contains "$(json_line)" "Updated branch" "update_branch_agent_reported"

describe "update <branch> replaces local commits the remote lacks"
setup_repo_with_remote
create_feature_branch "g-diverged"
switch_to g-diverged
commit_file "Diverged D1" "diverged1.txt"
push_feature_then_remote_commit g-diverged "Diverged D2 from elsewhere"
commit_file "Diverged D3 local only" "diverged3.txt"
switch_to integration
weave_branch "g-diverged"
out=$(gl update g-diverged 2>&1)
assert_exit_ok $? "update_diverged_ok"
assert_eq "$(git -C "$WORK" log --format=%s -1 g-diverged)" "Diverged D2 from elsewhere" "update_diverged_remote_taken"
assert_log_not_contains "Diverged D3 local only" "update_diverged_local_gone"

describe "plain update leaves a branch behind its remote alone"
setup_repo_with_remote
create_feature_branch "g-behind"
switch_to g-behind
commit_file "Behind B1" "behind1.txt"
switch_to integration
weave_branch "g-behind"
push_feature_then_remote_commit g-behind "Behind B2 from elsewhere"
tip_before=$(git -C "$WORK" rev-parse g-behind)
out=$(gl update -y 2>&1)
assert_exit_ok $? "plain_update_ok"
assert_eq "$tip_before" "$(git -C "$WORK" rev-parse g-behind)" "plain_update_branch_kept"

describe "update <branch> refuses a branch without an upstream"
setup_repo_with_remote
create_feature_branch "g-local"
switch_to g-local
commit_file "Local L1" "local1.txt"
switch_to integration
weave_branch "g-local"
gl_capture update g-local
assert_exit_fail "$CODE" "update_no_upstream_fails"
assert_contains "$OUT" "no upstream branch" "update_no_upstream_msg"

# ── PERSISTENT IDS ────────────────────────────────────────────────────────────

describe "a commit keeps its short ID across the update rebase"
setup_repo_with_remote
echo "stable" > "$WORK/stable.txt"
gl_capture commit -b g-stable -m "Stable id commit" stable.txt
assert_exit_ok "$CODE" "update_stable_commit_ok"
sid_before=$(commit_sid_from_status "Stable id commit")
hash_before=$(git -C "$WORK" rev-parse g-stable)
new_tmpdir OTHER_ROOT
OTHER="$OTHER_ROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.name "Other"
git -C "$OTHER" config user.email "other@test.com"
commit_file_in "$OTHER" "Remote upstream work" "remote.txt"
git -C "$OTHER" push -q origin
gl_capture update -y
assert_exit_ok "$CODE" "update_stable_ok"
assert_ne "$hash_before" "$(git -C "$WORK" rev-parse g-stable)" "update_stable_hash_changed"
assert_eq "$sid_before" "$(commit_sid_from_status "Stable id commit")" "update_stable_sid_kept"

# ── GERRIT REMOTE INDICATORS ──────────────────────────────────────────────────

describe "on Gerrit, update asks the server what it holds for each branch"
# They come before the fake ssh on PATH.
unset GIT_SSH_COMMAND GIT_SSH GIT_SSH_VARIANT
setup_repo_with_remote
git -C "$WORK" config loom.remoteType gerrit
git -C "$WORK" remote add review https://review.example.com/proj
git -C "$WORK" remote set-url --push review ssh://me@review.example.com:29418/proj.git
git -C "$WORK" config loom.pushRemote review
echo a > "$WORK/a.txt"
gl_capture commit -b g-open -m "Open change" a.txt
echo b > "$WORK/b.txt"
gl_capture commit -b g-merged -m "Merged change" b.txt
echo c > "$WORK/c.txt"
gl_capture commit -b g-unknown -m "Unknown change" c.txt
echo d > "$WORK/d.txt"
gl_capture commit -b g-moved -m "Moved change" d.txt
change_id() { git -C "$WORK" log -1 --format=%B "$1" | sed -n 's/^Change-Id: //p'; }
mkdir "$TMPROOT/bin"
cat > "$TMPROOT/bin/ssh" <<FAKE
#!/bin/sh
echo "\$*" > "$TMPROOT/ssh-args"
echo '{"id":"$(change_id g-open)","status":"NEW","currentPatchSet":{"revision":"$(branch_oid g-open)"}}'
echo '{"id":"$(change_id g-merged)","status":"MERGED","currentPatchSet":{"revision":"0000"}}'
echo '{"id":"$(change_id g-moved)","status":"NEW","currentPatchSet":{"revision":"1111111111111111111111111111111111111111"}}'
echo '{"type":"stats","rowCount":3}'
FAKE
chmod +x "$TMPROOT/bin/ssh"
CODE=0
OUT=$(cd "$WORK" && PATH="$TMPROOT/bin:$PATH" NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update -y 2>&1) || CODE=$?
assert_exit_ok "$CODE" "gerrit_update_ok"
assert_contains "$OUT" "Asked Gerrit" "gerrit_update_asked"
args=$(cat "$TMPROOT/ssh-args")
assert_contains "$args" "-o BatchMode=yes" "gerrit_update_never_prompts"
assert_contains "$args" "-p 29418 -- me@review.example.com gerrit query" "gerrit_update_server"
target=$(git -C "$WORK" rev-parse --abbrev-ref @{u})
assert_contains "$args" "project:proj branch:${target#origin/}" "gerrit_update_project_branch"
assert_contains "$args" "--format=JSON --current-patch-set" "gerrit_update_query_flags"
assert_contains "$args" "change:$(change_id g-open)" "gerrit_update_query_open_change"
assert_contains "$args" "change:$(change_id g-merged)" "gerrit_update_query_merged_change"
assert_contains "$args" "change:$(change_id g-unknown)" "gerrit_update_query_unknown_change"
status=$(gl status)
assert_contains "$status" "[g-open] ✓" "gerrit_update_open_synced"
assert_contains "$status" "[g-merged] ✗" "gerrit_update_merged_gone"
assert_contains "$status" "[g-moved] ↑" "gerrit_update_moved_different"
assert_not_contains "$status" "[g-unknown] " "gerrit_update_unknown_unmarked"

describe "on Gerrit, update forgets a branch the server knows nothing of"
git -C "$WORK" config branch.g-unknown.loomGerritRevision "$(branch_oid g-unknown)"
assert_contains "$(gl status)" "[g-unknown] ✓" "gerrit_update_forget_before"
CODE=0
OUT=$(cd "$WORK" && PATH="$TMPROOT/bin:$PATH" NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update -y 2>&1) || CODE=$?
assert_exit_ok "$CODE" "gerrit_update_forget_ok"
assert_eq "" "$(git -C "$WORK" config branch.g-unknown.loomGerritRevision)" "gerrit_update_forget_unset"
assert_not_contains "$(gl status)" "[g-unknown] " "gerrit_update_forget_unmarked"

describe "on Gerrit, a failed query only warns"
printf '#!/bin/sh\nexit 255\n' > "$TMPROOT/bin/ssh"
CODE=0
OUT=$(cd "$WORK" && PATH="$TMPROOT/bin:$PATH" NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update -y 2>&1) || CODE=$?
assert_exit_ok "$CODE" "gerrit_update_failed_query_ok"
assert_contains "$OUT" "Could not ask Gerrit" "gerrit_update_failed_query_warned"
assert_contains "$(gl status)" "[g-open] ✓" "gerrit_update_failed_query_keeps_state"

describe "on Gerrit, a query Gerrit refuses only warns"
printf '#!/bin/sh\necho %s\n' "'{\"type\":\"error\",\"message\":\"Unsupported operator\"}'" > "$TMPROOT/bin/ssh"
CODE=0
OUT=$(cd "$WORK" && PATH="$TMPROOT/bin:$PATH" NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update -y 2>&1) || CODE=$?
assert_exit_ok "$CODE" "gerrit_update_refused_query_ok"
assert_contains "$OUT" "Gerrit refused the query: Unsupported operator" "gerrit_update_refused_query_warned"
assert_contains "$(gl status)" "[g-open] ✓" "gerrit_update_refused_query_keeps_state"

describe "on Gerrit, the query runs the ssh command git uses"
mkdir "$TMPROOT/sshcmd"
cat > "$TMPROOT/sshcmd/my-ssh" <<FAKE
#!/bin/sh
echo "\$*" > "$TMPROOT/sshcmd-args"
echo '{"id":"$(change_id g-open)","status":"NEW","currentPatchSet":{"revision":"$(branch_oid g-open)"}}'
echo '{"type":"stats","rowCount":1}'
FAKE
chmod +x "$TMPROOT/sshcmd/my-ssh"
git -C "$WORK" config core.sshCommand "$TMPROOT/sshcmd/my-ssh -i key"
git -C "$WORK" config ssh.variant ssh
git -C "$WORK" config --unset branch.g-open.loomGerritRevision
CODE=0
OUT=$(cd "$WORK" && PATH="$TMPROOT/bin:$PATH" NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update -y 2>&1) || CODE=$?
assert_exit_ok "$CODE" "gerrit_update_ssh_command_ok"
assert_contains "$(cat "$TMPROOT/sshcmd-args")" "-i key -o BatchMode=yes -o ConnectTimeout=10 -o ServerAliveInterval=10 -o ServerAliveCountMax=3 -p 29418 -- me@review.example.com" "gerrit_update_ssh_command_used"
assert_contains "$OUT" "Asked Gerrit" "gerrit_update_ssh_command_asked"
assert_eq "$(branch_oid g-open)" "$(git -C "$WORK" config branch.g-open.loomGerritRevision)" "gerrit_update_ssh_command_saved"

describe "on Gerrit, an ssh.variant other than OpenSSH is not queried"
rm -f "$TMPROOT/sshcmd-args"
git -C "$WORK" config ssh.variant plink
CODE=0
OUT=$(cd "$WORK" && PATH="$TMPROOT/bin:$PATH" NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update -y 2>&1) || CODE=$?
assert_exit_ok "$CODE" "gerrit_update_plink_ok"
assert_eq "no" "$([ -e "$TMPROOT/sshcmd-args" ] && echo yes || echo no)" "gerrit_update_plink_not_run"
assert_not_contains "$OUT" "Gerrit" "gerrit_update_plink_silent"
git -C "$WORK" config --unset ssh.variant

describe "on Gerrit, an ssh git does not take for OpenSSH is not queried"
rm -f "$TMPROOT/sshcmd-args"
CODE=0
OUT=$(cd "$WORK" && PATH="$TMPROOT/bin:$PATH" NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update -y 2>&1) || CODE=$?
assert_exit_ok "$CODE" "gerrit_update_not_openssh_ok"
assert_not_contains "$OUT" "Gerrit" "gerrit_update_not_openssh_silent"
assert_eq "no" "$([ -e "$TMPROOT/sshcmd-args" ] && echo yes || echo no)" "gerrit_update_not_openssh_not_run"
git -C "$WORK" config --unset core.sshCommand

describe "on Gerrit, a remote loom does not push to over ssh is not queried"
git -C "$WORK" config --unset remote.review.pushurl
CODE=0
OUT=$(cd "$WORK" && PATH="$TMPROOT/bin:$PATH" NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" update -y 2>&1) || CODE=$?
assert_exit_ok "$CODE" "gerrit_update_https_ok"
assert_not_contains "$OUT" "Gerrit" "gerrit_update_https_silent"

describe "an update given up with git rebase --abort, then committed on, has not landed"
setup_repo_with_remote
commit_file "Local" "shared.txt"
OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "upstream@test.com"
git -C "$OTHER" config user.name "Upstream"
git -C "$OTHER" config core.autocrlf false
commit_file_in "$OTHER" "Upstream" "shared.txt"
git -C "$OTHER" push -q origin "$(git -C "$OTHER" rev-parse --abbrev-ref HEAD)"
gl_capture update -y
assert_contains "$OUT" "loom continue" "manual_abort_update_paused"
git -C "$WORK" rebase --abort
commit_file "After giving up" "after.txt"
gl_capture continue
assert_exit_fail "$CODE" "manual_abort_continue_refused"
assert_contains "$OUT" "The update has not landed" "manual_abort_continue_msg"
gl_capture abort
assert_exit_ok "$CODE" "manual_abort_abort_ok"
assert_eq "$(head_msg)" "After giving up" "manual_abort_commit_kept"
assert_eq "no" "$([ -e "$WORK/.git/loom/state.json" ] && echo yes || echo no)" "manual_abort_state_gone"

describe "an update whose replayed subject reads like a rebase event lands"
setup_repo_with_remote
commit_file "Document (start): behavior" "doc.txt"
commit_file "Local" "shared.txt"
OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "upstream@test.com"
git -C "$OTHER" config user.name "Upstream"
git -C "$OTHER" config core.autocrlf false
commit_file_in "$OTHER" "Upstream" "shared.txt"
git -C "$OTHER" push -q origin "$(git -C "$OTHER" rev-parse --abbrev-ref HEAD)"
gl_capture update -y
assert_contains "$OUT" "loom continue" "event_subject_update_paused"
echo "Resolved" > "$WORK/shared.txt"
git -C "$WORK" add shared.txt
gl_capture continue
assert_exit_ok "$CODE" "event_subject_continue_ok"
assert_eq "no" "$([ -e "$WORK/.git/loom/state.json" ] && echo yes || echo no)" "event_subject_state_gone"

describe "an update run under a GIT_REFLOG_ACTION holding a colon lands"
setup_repo_with_remote
commit_file "Local" "shared.txt"
OTHER="$TMPROOT/other"
git clone -q "$TMPROOT/remote.git" "$OTHER"
git -C "$OTHER" config user.email "upstream@test.com"
git -C "$OTHER" config user.name "Upstream"
git -C "$OTHER" config core.autocrlf false
commit_file_in "$OTHER" "Upstream" "shared.txt"
git -C "$OTHER" push -q origin "$(git -C "$OTHER" rev-parse --abbrev-ref HEAD)"
GIT_REFLOG_ACTION="custom: action" gl_capture update -y
assert_contains "$OUT" "loom continue" "colon_action_update_paused"
echo "Resolved" > "$WORK/shared.txt"
git -C "$WORK" add shared.txt
gl_capture continue
assert_exit_ok "$CODE" "colon_action_continue_ok"
assert_eq "no" "$([ -e "$WORK/.git/loom/state.json" ] && echo yes || echo no)" "colon_action_state_gone"

pass
