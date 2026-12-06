#!/usr/bin/env bash
# Integration tests for: gl merge --foreign (Spec 025)
set -euo pipefail
source "$(dirname "$0")/helpers.sh"

# A clone standing in for the colleague and the forge: it pushes upstream
# commits and the foreign branch.
setup_other() {
    OTHER="$TMPROOT/other"
    git clone -q "$TMPROOT/remote.git" "$OTHER"
    git -C "$OTHER" config user.email "test@test.com"
    git -C "$OTHER" config user.name "Test"
    git -C "$OTHER" config core.autocrlf false
}

upstream_commit() {
    git -C "$OTHER" checkout -q "$BASE_BRANCH"
    git -C "$OTHER" pull -q --ff-only
    commit_file_in "$OTHER" "$1" "$2"
    git -C "$OTHER" push -q origin "$BASE_BRANCH"
}

# Integration branch with own branch g-own woven, the foreign branch
# x-theirs pushed from the old base, and upstream advanced past that base.
setup_foreign() {
    setup_repo_with_remote
    setup_other
    git -C "$OTHER" checkout -q -b x-theirs
    commit_file_in "$OTHER" "Theirs one" "theirs1.txt"
    commit_file_in "$OTHER" "Theirs two" "theirs2.txt"
    git -C "$OTHER" push -q -u origin x-theirs
    THEIRS_ONE=$(git -C "$OTHER" rev-parse HEAD~1)
    THEIRS_TIP=$(git -C "$OTHER" rev-parse HEAD)

    create_feature_branch g-own
    switch_to g-own
    commit_file "Own one" "own1.txt"
    switch_to integration
    weave_branch g-own

    upstream_commit "Upstream one" "up1.txt"
    gl update > /dev/null 2>&1
}

# ══════════════════════════════════════════════════════════════════════════════
# MERGE --FOREIGN
# ══════════════════════════════════════════════════════════════════════════════

describe "merge --foreign creates the tracking branch and marks it"
setup_foreign
out=$(gl merge --foreign origin/x-theirs 2>&1)
assert_exit_ok $? "merge_foreign_ok"
assert_eq "$(git -C "$WORK" config --bool branch.x-theirs.loomForeign)" "true" "merge_foreign_marked"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "merge_foreign_tip"
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD
assert_exit_ok $? "merge_foreign_in_head"

describe "status marks the foreign branch, human and JSON"
out=$(gl status 2>&1)
assert_contains "$(grep -F '[x-theirs]' <<< "$out")" "foreign" "status_foreign_marker"
assert_not_contains "$(grep -F '[g-own]' <<< "$out")" "foreign" "status_own_no_marker"
gl_capture_json status --agent
assert_exit_ok "$CODE" "status_json_ok"
assert_contains "$(json_line)" '"name":"x-theirs","remote":"synced","foreign":true' "status_json_foreign"
assert_contains "$(json_line)" '"foreign":false' "status_json_own"

# ══════════════════════════════════════════════════════════════════════════════
# UPDATE
# ══════════════════════════════════════════════════════════════════════════════

describe "update rebases own branches and leaves the foreign one alone"
old_own=$(branch_oid g-own)
upstream_commit "Upstream two" "up2.txt"
out=$(gl update 2>&1)
assert_exit_ok $? "update_ok"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "update_foreign_ref_unchanged"
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD
assert_exit_ok $? "update_foreign_tip_in_head"
assert_ne "$(branch_oid g-own)" "$old_own" "update_own_rebased"
git -C "$WORK" merge-base --is-ancestor "$(upstream_oid)" g-own
assert_exit_ok $? "update_own_on_new_upstream"
assert_eq "$(git -C "$WORK" rev-list --count "$(upstream_oid)..HEAD" -- theirs1.txt)" "1" "update_theirs_once"

# ══════════════════════════════════════════════════════════════════════════════
# GUARDS
# ══════════════════════════════════════════════════════════════════════════════

describe "rewriting a foreign commit is refused"
before=$(head_hash)
gl_capture reword "$THEIRS_ONE" -m "Mine now"
assert_exit_fail "$CODE" "reword_foreign_fail"
assert_contains "$OUT" "belongs to foreign branch x-theirs" "reword_foreign_msg"
gl_capture drop -y "$THEIRS_ONE"
assert_exit_fail "$CODE" "drop_foreign_commit_fail"
assert_contains "$OUT" "foreign branch" "drop_foreign_commit_msg"
gl_capture fold "$THEIRS_ONE" g-own
assert_exit_fail "$CODE" "fold_foreign_source_fail"
assert_contains "$OUT" "foreign branch" "fold_foreign_source_msg"
write_file own1.txt "changed"
gl_capture fold own1.txt "$THEIRS_TIP"
assert_exit_fail "$CODE" "fold_into_foreign_fail"
assert_contains "$OUT" "foreign branch" "fold_into_foreign_msg"
gl_capture swap "$THEIRS_ONE" "$THEIRS_TIP"
assert_exit_fail "$CODE" "swap_foreign_fail"
gl_capture split "$THEIRS_ONE" theirs1.txt -m "x"
assert_exit_fail "$CODE" "split_foreign_fail"
assert_contains "$OUT" "foreign branch" "split_foreign_msg"
git -C "$WORK" checkout -q -- own1.txt
own_sha=$(branch_oid g-own)
gl_capture fold "$own_sha" x-theirs
assert_exit_fail "$CODE" "fold_to_foreign_branch_fail"
assert_contains "$OUT" "Branch x-theirs is foreign" "fold_to_foreign_branch_msg"
write_file theirs1.txt "absorbed?"
gl_capture absorb
assert_exit_fail "$CODE" "absorb_foreign_fail"
assert_contains "$OUT" "out of scope" "absorb_foreign_out_of_scope"
git -C "$WORK" checkout -q -- theirs1.txt
assert_eq "$(head_hash)" "$before" "guards_rewrote_nothing"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "guards_ref_unchanged"

describe "commit and push refuse the foreign branch"
write_file new.txt "new"
gl_capture commit -b x-theirs -m "Into theirs" new.txt
assert_exit_fail "$CODE" "commit_foreign_fail"
assert_contains "$OUT" "Branch x-theirs is foreign" "commit_foreign_msg"
rm "$WORK/new.txt"
gl_capture push x-theirs
assert_exit_fail "$CODE" "push_foreign_fail"
assert_contains "$OUT" "Branch x-theirs is foreign" "push_foreign_msg"

describe "update follows the remote branch when it advances"
git -C "$OTHER" checkout -q x-theirs
commit_file_in "$OTHER" "Theirs three" "theirs3.txt"
git -C "$OTHER" push -q origin x-theirs
NEW_TIP=$(git -C "$OTHER" rev-parse HEAD)
out=$(gl update 2>&1)
assert_exit_ok $? "update_follow_ok"
assert_contains "$out" "Updated foreign branch x-theirs" "update_follow_msg"
assert_eq "$(branch_oid x-theirs)" "$NEW_TIP" "update_follow_ref_moved"
git -C "$WORK" merge-base --is-ancestor "$NEW_TIP" HEAD
assert_exit_ok $? "update_follow_in_head"
assert_eq "$(git -C "$WORK" rev-parse "$NEW_TIP~2")" "$THEIRS_ONE" "update_follow_history_kept"

describe "update follows a remote branch that merged its base in"
git -C "$OTHER" checkout -q x-theirs
git -C "$OTHER" merge -q --no-edit "origin/$BASE_BRANCH"
git -C "$OTHER" push -q origin x-theirs
MERGED_TIP=$(git -C "$OTHER" rev-parse HEAD)
out=$(gl update 2>&1)
assert_exit_ok $? "update_merge_in_remote_ok"
assert_eq "$(branch_oid x-theirs)" "$MERGED_TIP" "update_merge_in_remote_ref"

describe "update drops the foreign section once its PR lands upstream"
git -C "$OTHER" checkout -q "$BASE_BRANCH"
git -C "$OTHER" pull -q --ff-only
git -C "$OTHER" merge -q --no-ff --no-edit origin/x-theirs
git -C "$OTHER" push -q origin "$BASE_BRANCH"
out=$(gl update --yes 2>&1)
assert_exit_ok $? "update_landed_ok"
assert_contains "$out" "x-theirs" "update_landed_named"
assert_branch_not_exists x-theirs "update_landed_removed"
assert_eq "$(git -C "$WORK" log --first-parent --merges --format=%s "$(upstream_oid)..HEAD" | grep -c x-theirs || true)" "0" "update_landed_no_merge"

describe "update drops the foreign section when its remote branch is gone"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
git -C "$OTHER" push -q origin --delete x-theirs
# Agent mode skips the removal prompt, keeping the ref.
gl_capture_json update --agent
assert_exit_ok "$CODE" "update_gone_ok"
assert_contains "$STDERR" "upstream" "update_gone_offered"
assert_branch_exists x-theirs "update_gone_ref_kept"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "update_gone_ref_unchanged"
CODE=0
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD || CODE=$?
assert_exit_fail "$CODE" "update_gone_left_integration"

describe "update keeps a gone foreign branch checked out in another worktree merged"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
git -C "$WORK" worktree add -q "$TMPROOT/try" x-theirs
git -C "$OTHER" push -q origin --delete x-theirs
gl_capture update
assert_exit_ok "$CODE" "update_gone_checked_out_ok"
assert_contains "$OUT" "Branch x-theirs is checked out in another worktree" "update_gone_checked_out_warned"
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD
assert_exit_ok $? "update_gone_checked_out_kept"

describe "update never overwrites a foreign ref moved locally"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
LOCAL_TIP=$(git -C "$WORK" commit-tree -p "$THEIRS_ONE" -m "Local fix" "$THEIRS_ONE^{tree}")
git -C "$WORK" branch -f x-theirs "$LOCAL_TIP"
git -C "$OTHER" checkout -q x-theirs
commit_file_in "$OTHER" "Theirs three" "theirs3.txt"
git -C "$OTHER" push -q origin x-theirs
NEW_TIP=$(git -C "$OTHER" rev-parse HEAD)
out=$(gl update 2>&1)
assert_exit_ok $? "update_moved_ok"
assert_contains "$out" "Branch x-theirs has commits its remote branch lacks" "update_moved_warned"
assert_eq "$(branch_oid x-theirs)" "$LOCAL_TIP" "update_moved_ref_kept"

describe "update fast-forwards a foreign ref left behind"
git -C "$WORK" branch -f x-theirs "$THEIRS_ONE"
out=$(gl update 2>&1)
assert_exit_ok $? "update_behind_ok"
assert_contains "$out" "Updated foreign branch x-theirs" "update_behind_msg"
assert_eq "$(branch_oid x-theirs)" "$NEW_TIP" "update_behind_caught_up"

describe "update fetches the remote foreign branches track, once"
setup_repo_with_remote
setup_other
git clone -q --bare "$TMPROOT/remote.git" "$TMPROOT/colleague.git"
git -C "$OTHER" remote add colleague "$TMPROOT/colleague.git"
for b in x-theirs w-theirs; do
    git -C "$OTHER" checkout -q -b "$b" "origin/$BASE_BRANCH"
    commit_file_in "$OTHER" "$b one" "$b.txt"
    git -C "$OTHER" push -q colleague "$b"
done
git -C "$WORK" remote add colleague "$TMPROOT/colleague.git"
git -C "$WORK" fetch -q colleague
gl merge --foreign colleague/x-theirs > /dev/null 2>&1
gl merge --foreign colleague/w-theirs > /dev/null 2>&1
git -C "$OTHER" checkout -q x-theirs
commit_file_in "$OTHER" "x-theirs two" "x-theirs2.txt"
git -C "$OTHER" push -q colleague x-theirs
NEW_TIP=$(git -C "$OTHER" rev-parse HEAD)
out=$(gl update 2>&1)
assert_exit_ok $? "update_foreign_remote_ok"
assert_eq "$(grep -c "Fetched .colleague" <<< "$out")" "1" "update_foreign_remote_fetched_once"
assert_contains "$out" "Updated foreign branch x-theirs" "update_foreign_remote_msg"
assert_eq "$(branch_oid x-theirs)" "$NEW_TIP" "update_foreign_remote_ref_moved"
git -C "$WORK" merge-base --is-ancestor "$NEW_TIP" HEAD
assert_exit_ok $? "update_foreign_remote_in_head"

# g-own woven; the colleague's x-theirs is built on upstream commit UP1,
# which the integration branch has not taken yet, and the user
# fast-forwarded the local default branch to it.
setup_newer_base() {
    setup_repo_with_remote
    setup_other
    create_feature_branch g-own
    switch_to g-own
    commit_file "Own one" "own1.txt"
    switch_to integration
    weave_branch g-own
    upstream_commit "Upstream one" "up1.txt"
    UP1=$(git -C "$OTHER" rev-parse HEAD)
    git -C "$OTHER" checkout -q -b x-theirs
    commit_file_in "$OTHER" "Theirs one" "theirs1.txt"
    git -C "$OTHER" push -q -u origin x-theirs
    git -C "$WORK" fetch -q origin
    git -C "$WORK" branch -f "$BASE_BRANCH" "$UP1"
}

describe "merge --foreign of a branch built on the commit local main is at"
setup_newer_base
gl_capture merge --foreign origin/x-theirs
assert_exit_ok "$CODE" "newer_base_merge_ok"
write_file n.txt "n"
git -C "$WORK" add n.txt
gl_capture commit -b g-own -m "Own two"
assert_exit_ok "$CODE" "newer_base_commit_ok"
gl_capture update
assert_exit_ok "$CODE" "newer_base_update_ok"

describe "with the upstream ahead of the base, a branch on it is stacked on no foreign branch"
setup_newer_base
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl_capture branch g-new
assert_exit_ok "$CODE" "newer_base_branch_ok"
write_file g1.txt "g one"
gl_capture commit -b g-new -m "G one" g1.txt
assert_exit_ok "$CODE" "newer_base_branch_commit_ok"
assert_eq "$(git -C "$WORK" log -1 --format=%s g-new)" "G one" "newer_base_branch_on_branch"
git -C "$WORK" merge-base --is-ancestor g-new HEAD
assert_exit_ok $? "newer_base_branch_in_head"
write_file g2.txt "g two"
gl_capture commit -b g-two -m "G two" g2.txt
assert_exit_ok "$CODE" "newer_base_commit_new_ok"
assert_eq "$(git -C "$WORK" log -1 --format=%s g-two)" "G two" "newer_base_commit_new_on_branch"
git -C "$WORK" merge-base --is-ancestor g-two HEAD
assert_exit_ok $? "newer_base_commit_new_in_head"
gl_capture_json status --agent
assert_not_contains "$(json_line)" '"stacked_on":"x-theirs"' "newer_base_not_stacked"

describe "with the upstream ahead of the base, merge --foreign takes an own branch on it for none of its own"
setup_newer_base
git -C "$WORK" branch -q --no-track g-up "origin/$BASE_BRANCH"
switch_to g-up
commit_file "Up own" "upown.txt"
switch_to integration
gl merge g-up > /dev/null 2>&1
gl_capture merge --foreign origin/x-theirs
assert_exit_ok "$CODE" "newer_base_own_first_ok"

# The colleague's x-theirs is built on s-base, a branch of theirs the user
# has a local branch of too.
setup_shared_base() {
    setup_repo_with_remote
    setup_other
    git -C "$OTHER" checkout -q -b s-base
    commit_file_in "$OTHER" "Shared one" "shared1.txt"
    git -C "$OTHER" push -q -u origin s-base
    S1=$(git -C "$OTHER" rev-parse HEAD)
    git -C "$OTHER" checkout -q -b x-theirs
    commit_file_in "$OTHER" "Theirs one" "theirs1.txt"
    git -C "$OTHER" push -q -u origin x-theirs
    git -C "$WORK" fetch -q origin
}

describe "merge --foreign refuses a branch built on an own ref the merge brings in"
setup_shared_base
git -C "$WORK" branch snapshot "$S1"
before=$(head_hash)
gl_capture merge --foreign origin/x-theirs
assert_exit_fail "$CODE" "brought_in_refused"
assert_contains "$OUT" "Foreign branch x-theirs is built on branch snapshot" "brought_in_msg"
assert_not_contains "$OUT" "Clear its mark" "brought_in_no_unmark_remedy"
assert_branch_not_exists x-theirs "brought_in_no_tracking_branch"
assert_eq "$(head_hash)" "$before" "brought_in_head_kept"

describe "update reports a weave refusal with its way out"
git -C "$WORK" branch -D -q snapshot
gl merge --foreign origin/x-theirs > /dev/null 2>&1
git -C "$WORK" branch snapshot "$S1"
gl_capture update
assert_exit_fail "$CODE" "update_refusal_fail"
assert_contains "$OUT" "built on branch snapshot" "update_refusal_cause"
assert_contains "$OUT" "Clear its mark" "update_refusal_remedy"
assert_not_contains "$OUT" "own rebase" "update_refusal_no_fallback"

describe "unmerge clears the mark"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
out=$(gl unmerge x-theirs 2>&1)
assert_exit_ok $? "unmerge_foreign_ok"
assert_eq "$(git -C "$WORK" config --bool branch.x-theirs.loomForeign || echo unset)" "unset" "unmerge_foreign_unmarked"


# ══════════════════════════════════════════════════════════════════════════════
# OWN BRANCHES STACKED ON A FOREIGN BRANCH
# ══════════════════════════════════════════════════════════════════════════════

# setup_foreign plus x-theirs merged foreign and y-mine stacked on it with
# one own commit.
setup_stacked() {
    setup_foreign
    gl merge --foreign origin/x-theirs > /dev/null 2>&1
    gl branch y-mine --on x-theirs > /dev/null 2>&1
    write_file mine1.txt "mine one"
    gl commit -b y-mine -m "Mine one" mine1.txt > /dev/null 2>&1
}

first_parent_merges() {
    git -C "$WORK" log --first-parent --merges --format=%s "$(upstream_oid)..HEAD"
}

describe "branch --on refuses a commit inside the foreign branch"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl_capture branch y-mine --on "$THEIRS_ONE"
assert_exit_fail "$CODE" "stack_mid_fail"
assert_contains "$OUT" "inside foreign branch x-theirs" "stack_mid_msg"
assert_branch_not_exists y-mine "stack_mid_not_created"

describe "branch --on the foreign tip, then commit -b, stacks an own branch"
gl_capture branch y-mine --on x-theirs
assert_exit_ok "$CODE" "stack_branch_ok"
assert_eq "$(branch_oid y-mine)" "$THEIRS_TIP" "stack_branch_at_tip"
write_file mine1.txt "mine one"
gl_capture commit -b y-mine -m "Mine one" mine1.txt
assert_exit_ok "$CODE" "stack_commit_ok"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$THEIRS_TIP" "stack_parent_is_foreign_tip"
assert_eq "$(git -C "$WORK" log -1 --format=%s y-mine)" "Mine one" "stack_own_commit"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "stack_foreign_ref_unchanged"
git -C "$WORK" merge-base --is-ancestor "$(branch_oid y-mine)" HEAD
assert_exit_ok $? "stack_own_in_head"
merges=$(first_parent_merges)
assert_contains "$merges" "y-mine" "stack_one_merge_for_stack"
assert_not_contains "$merges" "x-theirs" "stack_foreign_reached_through_own"

describe "status draws the own branch stacked on the foreign one"
out=$(gl status 2>&1)
assert_contains "$(grep -F '[x-theirs]' <<< "$out")" "foreign" "stack_status_foreign_marker"
assert_not_contains "$(grep -F '[y-mine]' <<< "$out")" "foreign" "stack_status_own_unmarked"
assert_contains "$(grep -B1 -F '[x-theirs]' <<< "$out" | head -1)" "││" "stack_status_connected"
gl_capture_json status --agent
assert_exit_ok "$CODE" "stack_status_json_ok"
assert_contains "$(json_line)" '"stacked_on":"x-theirs"' "stack_status_json_stacked_on"

describe "own-on-own-on-foreign: a second own layer"
gl_capture branch z-mine --on y-mine
assert_exit_ok "$CODE" "stack_chain_branch_ok"
write_file mine2.txt "mine two"
gl_capture commit -b z-mine -m "Mine two" mine2.txt
assert_exit_ok "$CODE" "stack_chain_commit_ok"
assert_eq "$(git -C "$WORK" rev-parse z-mine~1)" "$(branch_oid y-mine)" "stack_chain_parent"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$THEIRS_TIP" "stack_chain_foreign_kept"

describe "update rebases the own stack onto the refreshed foreign tip"
upstream_commit "Upstream two" "up2.txt"
git -C "$OTHER" checkout -q x-theirs
commit_file_in "$OTHER" "Theirs three" "theirs3.txt"
git -C "$OTHER" push -q origin x-theirs
NEW_TIP=$(git -C "$OTHER" rev-parse HEAD)
old_y=$(branch_oid y-mine)
out=$(gl update 2>&1)
assert_exit_ok $? "stack_update_ok"
assert_contains "$out" "Updated foreign branch x-theirs" "stack_update_foreign_moved_msg"
assert_eq "$(branch_oid x-theirs)" "$NEW_TIP" "stack_update_foreign_at_remote"
git -C "$WORK" merge-base --is-ancestor "$NEW_TIP" HEAD
assert_exit_ok $? "stack_update_foreign_in_head"
assert_eq "$(git -C "$WORK" rev-parse "$NEW_TIP~2")" "$THEIRS_ONE" "stack_update_foreign_history_kept"
assert_ne "$(branch_oid y-mine)" "$old_y" "stack_update_own_rebased"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$NEW_TIP" "stack_update_own_on_new_tip"
assert_eq "$(git -C "$WORK" rev-parse z-mine~1)" "$(branch_oid y-mine)" "stack_update_chain_kept"
assert_eq "$(git -C "$WORK" log --format=%s "$NEW_TIP..z-mine" | tr '\n' ' ')" "Mine two Mine one " "stack_update_own_commits_intact"
assert_eq "$(git -C "$WORK" show z-mine:mine2.txt)" "mine two" "stack_update_own_content"
assert_eq "$(git -C "$WORK" rev-list --count "$(upstream_oid)..HEAD" -- theirs1.txt)" "1" "stack_update_theirs_once"
git -C "$WORK" merge-base --is-ancestor "$(upstream_oid)" HEAD
assert_exit_ok $? "stack_update_on_new_upstream"

describe "push of the own stack to a plain remote pushes only own branches"
git -C "$WORK" config loom.remoteType plain
gl_capture push z-mine
assert_exit_ok "$CODE" "stack_push_ok"
assert_contains "$OUT" "Pushed y-mine, z-mine to origin" "stack_push_own_only"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse refs/heads/z-mine)" "$(branch_oid z-mine)" "stack_push_z"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse refs/heads/y-mine)" "$(branch_oid y-mine)" "stack_push_y"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse refs/heads/x-theirs)" "$NEW_TIP" "stack_push_foreign_untouched"
gl_capture push x-theirs
assert_exit_fail "$CODE" "stack_push_foreign_refused"
assert_contains "$OUT" "Branch x-theirs is foreign" "stack_push_foreign_msg"

describe "unmerge of the foreign branch under an own stack is refused"
gl_capture unmerge x-theirs
assert_exit_fail "$CODE" "stack_unmerge_foreign_fail"
assert_contains "$OUT" "has z-mine stacked on it" "stack_unmerge_foreign_msg"

describe "update moves the own stack to the new upstream once the foreign PR lands"
git -C "$OTHER" checkout -q "$BASE_BRANCH"
git -C "$OTHER" pull -q --ff-only
git -C "$OTHER" merge -q --no-ff --no-edit origin/x-theirs
git -C "$OTHER" push -q origin "$BASE_BRANCH"
out=$(gl update --yes 2>&1)
assert_exit_ok $? "stack_landed_ok"
assert_branch_not_exists x-theirs "stack_landed_foreign_removed"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$(upstream_oid)" "stack_landed_own_on_upstream"
assert_eq "$(git -C "$WORK" rev-parse z-mine~1)" "$(branch_oid y-mine)" "stack_landed_chain_kept"
assert_eq "$(git -C "$WORK" log --format=%s "$(upstream_oid)..z-mine" | tr '\n' ' ')" "Mine two Mine one " "stack_landed_own_commits"
git -C "$WORK" merge-base --is-ancestor "$(branch_oid z-mine)" HEAD
assert_exit_ok $? "stack_landed_own_in_head"

describe "update moves the own branch to the new upstream when the foreign remote is gone"
setup_stacked
git -C "$OTHER" push -q origin --delete x-theirs
gl_capture_json update --agent
assert_exit_ok "$CODE" "stack_gone_ok"
assert_branch_exists x-theirs "stack_gone_ref_kept"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "stack_gone_ref_unchanged"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$(upstream_oid)" "stack_gone_own_on_upstream"
assert_eq "$(git -C "$WORK" log -1 --format=%s y-mine)" "Mine one" "stack_gone_own_commit"
CODE=0
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD || CODE=$?
assert_exit_fail "$CODE" "stack_gone_foreign_left_integration"

describe "unmerge of the own branch keeps the foreign one woven"
setup_stacked
gl_capture unmerge y-mine
assert_exit_ok "$CODE" "stack_unmerge_own_ok"
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD
assert_exit_ok $? "stack_unmerge_own_foreign_kept"
CODE=0
git -C "$WORK" merge-base --is-ancestor "$(branch_oid y-mine)" HEAD || CODE=$?
assert_exit_fail "$CODE" "stack_unmerge_own_left"
assert_contains "$(first_parent_merges)" "x-theirs" "stack_unmerge_own_foreign_merge"

# Guards a co-located own ref left at the old tip: it fell out of the weave
# and `commit -b` put the commit on the integration line instead.
describe "update moves an own branch co-located with the foreign tip, which then takes commits"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine --on x-theirs > /dev/null 2>&1
git -C "$OTHER" checkout -q x-theirs
commit_file_in "$OTHER" "Theirs three" "theirs3.txt"
git -C "$OTHER" push -q origin x-theirs
NEW_TIP=$(git -C "$OTHER" rev-parse HEAD)
out=$(gl update 2>&1)
assert_exit_ok $? "coloc_update_ok"
assert_eq "$(branch_oid x-theirs)" "$NEW_TIP" "coloc_update_foreign_moved"
assert_eq "$(branch_oid y-mine)" "$NEW_TIP" "coloc_update_own_followed"
write_file mine1.txt "mine one"
gl_capture commit -b y-mine -m "Mine one" mine1.txt
assert_exit_ok "$CODE" "coloc_commit_ok"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$NEW_TIP" "coloc_commit_on_new_tip"
assert_contains "$(first_parent_merges)" "y-mine" "coloc_commit_merged"

describe "drop of an own branch at the foreign tip deletes only its ref"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine --on x-theirs > /dev/null 2>&1
before=$(head_hash)
gl_capture drop y-mine -y
assert_exit_ok "$CODE" "coloc_drop_own_ok"
assert_branch_not_exists y-mine "coloc_drop_own_removed"
assert_eq "$(head_hash)" "$before" "coloc_drop_own_head_kept"
assert_eq "$(git -C "$WORK" config --bool branch.x-theirs.loomForeign)" "true" "coloc_drop_own_mark_kept"

describe "drop of the foreign branch under an own branch at its tip drops its commits"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine --on x-theirs > /dev/null 2>&1
gl_capture drop x-theirs -y
assert_exit_ok "$CODE" "coloc_drop_foreign_ok"
assert_contains "$OUT" "Dropped branch x-theirs and its 2 commits" "coloc_drop_foreign_msg"
assert_branch_not_exists x-theirs "coloc_drop_foreign_removed"
CODE=0
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD || CODE=$?
assert_exit_fail "$CODE" "coloc_drop_foreign_left_integration"
assert_eq "$(branch_oid y-mine)" "$(git -C "$WORK" merge-base HEAD "$(upstream_oid)")" "coloc_drop_foreign_own_parked"

describe "an own ref at the foreign tip follows a remote tip that only merges the upstream in"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine --on x-theirs > /dev/null 2>&1
# The PR lands, and the colleague merges the upstream back into the branch.
git -C "$OTHER" checkout -q "$BASE_BRANCH"
git -C "$OTHER" pull -q --ff-only
git -C "$OTHER" merge -q --no-ff --no-edit origin/x-theirs
git -C "$OTHER" push -q origin "$BASE_BRANCH"
git -C "$OTHER" checkout -q x-theirs
git -C "$OTHER" merge -q --no-ff --no-edit "$BASE_BRANCH"
git -C "$OTHER" push -q origin x-theirs
MERGE_TIP=$(git -C "$OTHER" rev-parse HEAD)
# Agent mode skips the removal prompt, which offers y-mine as merged.
gl_capture_json update --agent
assert_exit_ok "$CODE" "merge_only_update_ok"
assert_eq "$(branch_oid x-theirs)" "$MERGE_TIP" "merge_only_foreign_moved"
assert_eq "$(branch_oid y-mine)" "$MERGE_TIP" "merge_only_own_moved"

# A colleague's stack: x-a built on x-b, both pushed.
setup_colleague_stack() {
    setup_repo_with_remote
    setup_other
    git -C "$OTHER" checkout -q -b x-b
    commit_file_in "$OTHER" "B one" "b1.txt"
    git -C "$OTHER" push -q -u origin x-b
    git -C "$OTHER" checkout -q -b x-a
    commit_file_in "$OTHER" "A one" "a1.txt"
    git -C "$OTHER" push -q -u origin x-a
    git -C "$WORK" fetch -q origin
}

describe "an own branch stacks on the lower branch of a colleague's stack"
setup_colleague_stack
gl merge --foreign origin/x-b > /dev/null 2>&1
gl merge --foreign origin/x-a > /dev/null 2>&1
gl_capture branch y-mine --on x-b
assert_exit_ok "$CODE" "lower_stack_branch_ok"
assert_eq "$(branch_oid y-mine)" "$(branch_oid x-b)" "lower_stack_branch_at_tip"
gl_capture reword "$(branch_oid x-b)" -m "Mine now"
assert_exit_fail "$CODE" "lower_stack_reword_fail"
assert_contains "$OUT" "belongs to foreign branch x-b" "lower_stack_reword_owner"

describe "an own branch at a foreign tip with a foreign ref below it takes commits"
setup_colleague_stack
gl merge --foreign origin/x-a > /dev/null 2>&1
git -C "$WORK" branch -q --track x-b origin/x-b
git -C "$WORK" config branch.x-b.loomForeign true
gl_capture branch y-mine --on x-a
assert_exit_ok "$CODE" "inner_foreign_branch_ok"
write_file mine1.txt "mine one"
gl_capture commit -b y-mine -m "Mine one" mine1.txt
assert_exit_ok "$CODE" "inner_foreign_commit_ok"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$(branch_oid x-a)" "inner_foreign_commit_on_tip"
gl_capture update
assert_exit_ok "$CODE" "inner_foreign_update_ok"

describe "push of an own stack cuts an own ref at the foreign tip"
setup_stacked
git -C "$WORK" branch a-alias x-theirs
git -C "$WORK" config loom.remoteType plain
gl_capture push y-mine
assert_exit_ok "$CODE" "alias_push_ok"
assert_contains "$OUT" "Pushed y-mine to origin" "alias_push_own_only"
CODE=0
git -C "$TMPROOT/remote.git" rev-parse -q --verify refs/heads/a-alias > /dev/null || CODE=$?
assert_exit_fail "$CODE" "alias_push_alias_not_pushed"

# ══════════════════════════════════════════════════════════════════════════════
# CONFLICTS
# ══════════════════════════════════════════════════════════════════════════════

# setup_stacked, then the colleague and the upstream add shared.txt each their
# own way, so the stack's merge conflicts when the update replays it; staged
# and unstaged work is left in the tree.
setup_refresh_conflict() {
    setup_stacked
    git -C "$OTHER" checkout -q x-theirs
    commit_file_in "$OTHER" "Theirs shared" "shared.txt"
    git -C "$OTHER" push -q origin x-theirs
    NEW_TIP=$(git -C "$OTHER" rev-parse HEAD)
    upstream_commit "Upstream shared" "shared.txt"
    write_file staged.txt "staged"
    git -C "$WORK" add staged.txt
    write_file own1.txt "unstaged edit"
    OLD_HEAD=$(head_hash)
    OLD_Y=$(branch_oid y-mine)
}

assert_work_kept() {
    assert_eq "$(git -C "$WORK" diff --cached --name-only)" "staged.txt" "${1}_staged"
    assert_eq "$(git -C "$WORK" diff --name-only)" "own1.txt" "${1}_unstaged"
    assert_file_content own1.txt "unstaged edit" "${1}_unstaged_content"
}

describe "update paused on a conflicting foreign refresh: continue moves the foreign ref"
setup_refresh_conflict
gl_capture update
assert_state_file "refresh_conflict_paused"
assert_contains "$(cat "$WORK/.git/loom/state.json")" "foreign_moves" "refresh_conflict_moves_saved"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "refresh_conflict_ref_waits"
write_file shared.txt "resolved"
git -C "$WORK" add shared.txt
gl_capture continue
assert_exit_ok "$CODE" "refresh_continue_ok"
assert_no_state_file "refresh_continue_state_gone"
assert_contains "$OUT" "Updated foreign branch x-theirs" "refresh_continue_msg"
assert_eq "$(branch_oid x-theirs)" "$NEW_TIP" "refresh_continue_ref_moved"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$NEW_TIP" "refresh_continue_own_on_new_tip"
git -C "$WORK" merge-base --is-ancestor "$(upstream_oid)" HEAD
assert_exit_ok $? "refresh_continue_on_new_upstream"
assert_work_kept "refresh_continue"

describe "update paused on a conflicting foreign refresh: abort moves nothing"
setup_refresh_conflict
gl_capture update
assert_state_file "refresh_abort_paused"
gl_capture abort
assert_exit_ok "$CODE" "refresh_abort_ok"
assert_no_state_file "refresh_abort_state_gone"
assert_eq "$(head_hash)" "$OLD_HEAD" "refresh_abort_head"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "refresh_abort_ref_kept"
assert_eq "$(branch_oid y-mine)" "$OLD_Y" "refresh_abort_own_kept"
assert_work_kept "refresh_abort"

describe "merge --foreign that conflicts pauses marked; continue completes it"
setup_foreign
commit_file "Integration theirs1" "theirs1.txt"
gl_capture merge --foreign origin/x-theirs
assert_state_file "foreign_merge_conflict_paused"
assert_eq "$(git -C "$WORK" config --bool branch.x-theirs.loomForeign)" "true" "foreign_merge_conflict_marked"
write_file theirs1.txt "resolved"
git -C "$WORK" add theirs1.txt
gl_capture continue
assert_exit_ok "$CODE" "foreign_merge_continue_ok"
assert_no_state_file "foreign_merge_continue_state_gone"
assert_eq "$(git -C "$WORK" rev-parse HEAD^2)" "$THEIRS_TIP" "foreign_merge_continue_merged"
assert_eq "$(git -C "$WORK" config --bool branch.x-theirs.loomForeign)" "true" "foreign_merge_continue_marked"

# ══════════════════════════════════════════════════════════════════════════════
# A FOREIGN REF MOVED ON, AND OTHER WORKTREES
# ══════════════════════════════════════════════════════════════════════════════

# Run git-loom from another worktree.
gl_in() {
    local dir="$1"; shift
    (cd "$dir" && NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" "$@")
}

# The colleague pushes a third commit and the local x-theirs fast-forwards
# past the merged tip, as `git pull` or another worktree's update does.
theirs_moves_on() {
    git -C "$OTHER" checkout -q x-theirs
    commit_file_in "$OTHER" "Theirs three" "theirs3.txt"
    git -C "$OTHER" push -q origin x-theirs
    git -C "$WORK" fetch -q origin
    git -C "$WORK" branch -q -f x-theirs origin/x-theirs
}

# The colleague amends the tip and force-pushes it.
theirs_force_pushes() {
    git -C "$OTHER" checkout -q x-theirs
    echo "amended" > "$OTHER/theirs2.txt"
    git -C "$OTHER" commit -q -a --amend -m "Theirs two (amended)"
    git -C "$OTHER" push -q -f origin x-theirs
}

describe "commit -b to an own branch at a pin its foreign ref moved on past stacks there"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine --on x-theirs > /dev/null 2>&1
theirs_moves_on
write_file mine1.txt "mine one"
gl_capture commit -b y-mine -m "Mine one" mine1.txt
assert_exit_ok "$CODE" "moved_on_commit_ok"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$THEIRS_TIP" "moved_on_commit_on_pin"
CODE=0
git -C "$WORK" cat-file -e HEAD:mine1.txt || CODE=$?
assert_exit_ok "$CODE" "moved_on_commit_in_head"
assert_contains "$(first_parent_merges)" "y-mine" "moved_on_commit_merged"

describe "drop of an own ref at a pin its foreign ref moved on past deletes only the ref"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine --on x-theirs > /dev/null 2>&1
theirs_moves_on
before=$(head_hash)
gl_capture drop y-mine -y
assert_exit_ok "$CODE" "moved_on_drop_own_ok"
assert_branch_not_exists y-mine "moved_on_drop_own_removed"
assert_eq "$(head_hash)" "$before" "moved_on_drop_own_head_kept"

describe "status lists a foreign branch moved on past its merged tip, and unmerge takes it out"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
theirs_moves_on
out=$(gl status 2>&1)
assert_contains "$(grep -F '[x-theirs]' <<< "$out")" "foreign" "moved_on_status_listed"
gl_capture unmerge x-theirs
assert_exit_ok "$CODE" "moved_on_unmerge_ok"
CODE=0
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD || CODE=$?
assert_exit_fail "$CODE" "moved_on_unmerge_out"
assert_eq "$(git -C "$WORK" config --bool branch.x-theirs.loomForeign || echo unset)" "unset" "moved_on_unmerge_unmarked"

describe "an own branch named like the generated label of an older foreign merge keeps its merge"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
theirs_moves_on
weave_branch x-theirs
LABEL_NAME="section-$(git -C "$WORK" rev-parse --short=7 "$THEIRS_TIP")"
create_feature_branch "$LABEL_NAME"
switch_to "$LABEL_NAME"
commit_file "Named like a label" "label.txt"
switch_to integration
weave_branch "$LABEL_NAME"
upstream_commit "Upstream two" "up2.txt"
gl_capture update -y
assert_exit_ok "$CODE" "label_collision_update_ok"
git -C "$WORK" merge-base --is-ancestor "$(branch_oid "$LABEL_NAME")" HEAD
assert_exit_ok $? "label_collision_own_merged"
assert_eq "$(git -C "$WORK" log --format=%s HEAD | grep -c 'Named like a label')" "1" "label_collision_own_commit_kept"

describe "drop of a foreign branch moved on past its merged tip takes the merge out"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
theirs_moves_on
gl_capture drop x-theirs -y
assert_exit_ok "$CODE" "moved_on_drop_foreign_ok"
CODE=0
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD || CODE=$?
assert_exit_fail "$CODE" "moved_on_drop_foreign_out"

describe "merge --foreign refuses a branch another worktree weaves, marked or not"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
WTB="$TMPROOT/wtB"
git -C "$WORK" worktree add -q -b integration2 --track "$WTB" "origin/$BASE_BRANCH" 2> /dev/null
before=$(git -C "$WTB" rev-parse HEAD)
for mark in marked unmarked; do
    [[ "$mark" == unmarked ]] && git -C "$WORK" config --unset branch.x-theirs.loomForeign
    OUT=$(gl_in "$WTB" merge --foreign x-theirs 2>&1) && CODE=$? || CODE=$?
    assert_exit_fail "$CODE" "woven_elsewhere_${mark}_refused"
    assert_contains "$OUT" "Branch x-theirs is already woven into integration" "woven_elsewhere_${mark}_msg"
    assert_eq "$(git -C "$WTB" rev-parse HEAD)" "$before" "woven_elsewhere_${mark}_head_kept"
done

describe "a foreign branch woven into another worktree claims none of this one's commits"
# origin: $BASE_BRANCH = base + M, release = base. x-theirs = M + T1, woven
# foreign here; worktree wtB weaves own fix (M + Fix) on origin/release.
setup_repo_with_remote
setup_other
git -C "$OTHER" push -q origin "$BASE_BRANCH:release"
upstream_commit "M on main" "m.txt"
git -C "$OTHER" checkout -q -b x-theirs
commit_file_in "$OTHER" "Theirs one" "theirs1.txt"
git -C "$OTHER" push -q -u origin x-theirs
THEIRS_TIP=$(git -C "$OTHER" rev-parse HEAD)
gl update > /dev/null 2>&1
gl merge --foreign origin/x-theirs > /dev/null 2>&1
M=$(git -C "$WORK" rev-parse "origin/$BASE_BRANCH")
WTB="$TMPROOT/wtB"
git -C "$WORK" worktree add -q -b integration-rel --track "$WTB" origin/release 2> /dev/null
git -C "$WTB" switch -q --no-track -c fix "$M"
commit_file_in "$WTB" "Fix" "fix.txt"
git -C "$WTB" switch -q integration-rel
git -C "$WTB" merge -q --no-ff --no-edit fix
OUT=$(gl_in "$WTB" status 2>&1) && CODE=$? || CODE=$?
assert_exit_ok "$CODE" "elsewhere_status_ok"
assert_not_contains "$OUT" "x-theirs" "elsewhere_status_not_listed"
commit_file_in "$OTHER" "Theirs two" "theirs2.txt"
git -C "$OTHER" push -q origin x-theirs
THEIRS_TWO=$(git -C "$OTHER" rev-parse HEAD)
OUT=$(gl_in "$WTB" update -y 2>&1) && CODE=$? || CODE=$?
assert_exit_ok "$CODE" "elsewhere_update_ok"
assert_not_contains "$OUT" "Updated foreign branch" "elsewhere_update_no_move"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "elsewhere_update_ref_kept"
CODE=0
git -C "$WTB" merge-base --is-ancestor "$THEIRS_TWO" HEAD || CODE=$?
assert_exit_fail "$CODE" "elsewhere_update_not_woven"
OUT=$(gl_in "$WTB" reword "$M" -m "M reworded" 2>&1) && CODE=$? || CODE=$?
assert_exit_ok "$CODE" "elsewhere_reword_own_ok"
assert_eq "$(git -C "$WTB" log -1 --format=%s fix~1)" "M reworded" "elsewhere_reword_own_done"

describe "a foreign branch checked out in another worktree holds back none of its marks"
setup_foreign
git -C "$OTHER" checkout -q -b y-theirs "origin/$BASE_BRANCH"
commit_file_in "$OTHER" "Y one" "y1.txt"
git -C "$OTHER" push -q -u origin y-theirs
git -C "$WORK" fetch -q origin
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl merge --foreign origin/y-theirs > /dev/null 2>&1
git -C "$WORK" worktree add -q "$TMPROOT/wtB" x-theirs 2> /dev/null
commit_file_in "$TMPROOT/wtB" "Local tweak" "local.txt"
gl_capture drop y-theirs -y
assert_exit_ok "$CODE" "checkout_elsewhere_drop_other_ok"
assert_branch_not_exists y-theirs "checkout_elsewhere_drop_other_removed"
gl_capture unmerge x-theirs
assert_exit_ok "$CODE" "checkout_elsewhere_unmerge_ok"
assert_eq "$(git -C "$WORK" config --bool branch.x-theirs.loomForeign || echo unset)" "unset" "checkout_elsewhere_unmarked"

describe "drop of one of two foreign refs at a tip keeps the merge"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
git -C "$WORK" branch -q x-alias x-theirs
git -C "$WORK" config branch.x-alias.loomForeign true
gl_capture drop x-theirs -y
assert_exit_ok "$CODE" "two_refs_drop_ok"
assert_branch_not_exists x-theirs "two_refs_drop_removed"
assert_branch_exists x-alias "two_refs_drop_other_kept"
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD
assert_exit_ok $? "two_refs_drop_merge_kept"

describe "status draws an own branch stacked on a foreign branch topped by a merge"
setup_foreign
git -C "$OTHER" checkout -q x-theirs
git -C "$OTHER" checkout -q -b sub
commit_file_in "$OTHER" "Sub one" "sub1.txt"
git -C "$OTHER" checkout -q x-theirs
git -C "$OTHER" merge -q --no-ff -m "Merge sub" sub
git -C "$OTHER" push -q origin x-theirs
git -C "$WORK" fetch -q origin
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine --on x-theirs > /dev/null 2>&1
write_file mine1.txt "mine one"
gl commit -b y-mine -m "Mine one" mine1.txt > /dev/null 2>&1
out=$(gl status 2>&1)
assert_contains "$out" "Theirs two" "merge_tipped_status_commits"
assert_contains "$out" "Sub one" "merge_tipped_status_merged_in"
assert_contains "$(grep -B1 -F '[x-theirs]' <<< "$out" | head -1)" "││" "merge_tipped_status_connected"

describe "a plain push of an own branch on a foreign one without an upstream"
setup_foreign
git -C "$WORK" branch -q --no-track z-theirs origin/x-theirs
gl merge --foreign z-theirs > /dev/null 2>&1
gl branch y-mine --on z-theirs > /dev/null 2>&1
write_file mine1.txt "mine one"
gl commit -b y-mine -m "Mine one" mine1.txt > /dev/null 2>&1
git -C "$WORK" config loom.remoteType plain
gl_capture push y-mine
assert_exit_ok "$CODE" "plain_no_upstream_push_ok"
assert_contains "$OUT" "Pushed y-mine to origin" "plain_no_upstream_pushed"

describe "push onto a foreign branch's remote branch is refused"
setup_foreign
git -C "$WORK" branch -q --track mate origin/x-theirs
gl merge --foreign mate > /dev/null 2>&1
gl branch x-theirs --on mate > /dev/null 2>&1
write_file mine1.txt "mine one"
gl commit -b x-theirs -m "Mine one" mine1.txt > /dev/null 2>&1
git -C "$WORK" config loom.remoteType plain
gl_capture push x-theirs
assert_exit_fail "$CODE" "foreign_destination_refused"
assert_contains "$OUT" "is foreign branch mate's remote branch" "foreign_destination_msg"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse x-theirs)" "$THEIRS_TIP" "foreign_destination_untouched"

describe "drop of a woven foreign branch no remote holds is refused"
setup_foreign
git -C "$WORK" branch -q l-local "$(upstream_oid)"
switch_to l-local
commit_file "Local only" "localonly.txt"
LOCAL_TIP=$(branch_oid l-local)
switch_to integration
gl merge --foreign l-local > /dev/null 2>&1
before=$(head_hash)
gl_capture drop l-local -y
assert_exit_fail "$CODE" "never_published_drop_refused"
assert_contains "$OUT" "Foreign branch l-local holds 1 commit no remote branch holds" "never_published_drop_msg"
assert_eq "$(branch_oid l-local)" "$LOCAL_TIP" "never_published_drop_ref_kept"
assert_eq "$(head_hash)" "$before" "never_published_drop_head_kept"

describe "drop of a foreign branch holding a local-only commit is refused"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
switch_to x-theirs
commit_file "Local fix" "localfix.txt"
LOCAL_TIP=$(branch_oid x-theirs)
switch_to integration
before=$(head_hash)
gl_capture drop x-theirs -y
assert_exit_fail "$CODE" "unpublished_drop_refused"
assert_contains "$OUT" "Foreign branch x-theirs holds 1 commit no remote branch holds" "unpublished_drop_msg"
assert_eq "$(branch_oid x-theirs)" "$LOCAL_TIP" "unpublished_drop_ref_kept"
assert_eq "$(head_hash)" "$before" "unpublished_drop_head_kept"

describe "update keeps a gone foreign branch holding a local-only commit"
git -C "$OTHER" push -q origin --delete x-theirs
gl_capture update -y
assert_exit_ok "$CODE" "unpublished_gone_ok"
assert_contains "$OUT" "Foreign branch x-theirs holds 3 commits no remote branch holds" "unpublished_gone_warned"
assert_eq "$(branch_oid x-theirs)" "$LOCAL_TIP" "unpublished_gone_ref_kept"
CODE=0
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD || CODE=$?
assert_exit_fail "$CODE" "unpublished_gone_left_integration"

describe "update parks an own branch at a gone foreign tip at the base"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine --on x-theirs > /dev/null 2>&1
git -C "$OTHER" push -q origin --delete x-theirs
gl_capture update -y
assert_exit_ok "$CODE" "gone_coloc_ok"
assert_eq "$(branch_oid y-mine)" "$(upstream_oid)" "gone_coloc_parked"
write_file mine1.txt "mine one"
gl_capture commit -b y-mine -m "Mine one" mine1.txt
assert_exit_ok "$CODE" "gone_coloc_commit_ok"
assert_eq "$(git -C "$WORK" rev-parse y-mine~1)" "$(upstream_oid)" "gone_coloc_commit_on_upstream"
assert_contains "$(first_parent_merges)" "y-mine" "gone_coloc_commit_merged"

describe "drop of the foreign branch under an own stack is refused"
setup_stacked
before=$(head_hash)
gl_capture drop x-theirs -y
assert_exit_fail "$CODE" "stack_drop_foreign_refused"
assert_contains "$OUT" "Branch x-theirs has y-mine stacked on it" "stack_drop_foreign_msg"
assert_eq "$(head_hash)" "$before" "stack_drop_foreign_head_kept"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "stack_drop_foreign_ref_kept"

# x-theirs and x-mate, two remote branches at one tip, both woven foreign.
setup_shared_pin() {
    setup_foreign
    git -C "$OTHER" push -q origin x-theirs:x-mate
    git -C "$WORK" fetch -q origin
    gl merge --foreign origin/x-theirs > /dev/null 2>&1
    git -C "$WORK" branch -q --track x-mate origin/x-mate
    git -C "$WORK" config branch.x-mate.loomForeign true
}

describe "update keeps a shared foreign tip while one remote branch still holds it"
setup_shared_pin
git -C "$OTHER" push -q origin --delete x-theirs
gl_capture update -y
assert_exit_ok "$CODE" "shared_pin_gone_ok"
git -C "$WORK" merge-base --is-ancestor "$THEIRS_TIP" HEAD
assert_exit_ok $? "shared_pin_gone_kept"
assert_eq "$(branch_oid x-mate)" "$THEIRS_TIP" "shared_pin_gone_mate_kept"

describe "update refuses a shared foreign tip whose remote branches part ways"
setup_shared_pin
git -C "$OTHER" checkout -q x-theirs
commit_file_in "$OTHER" "Theirs three" "theirs3.txt"
git -C "$OTHER" push -q origin x-theirs
before=$(head_hash)
gl_capture update
assert_exit_fail "$CODE" "shared_pin_diverged_refused"
assert_contains "$OUT" "foreign branches x-theirs and x-mate share a tip" "shared_pin_diverged_msg"
assert_eq "$(head_hash)" "$before" "shared_pin_diverged_head_kept"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "shared_pin_diverged_ref_kept"

describe "push through another name for the foreign branch's remote is refused"
setup_foreign
git -C "$WORK" remote add colleague "$(git -C "$WORK" remote get-url origin)"
git -C "$WORK" fetch -q colleague
git -C "$WORK" branch -q --track mate colleague/x-theirs
gl merge --foreign mate > /dev/null 2>&1
gl branch x-theirs --on mate > /dev/null 2>&1
write_file mine1.txt "mine one"
gl commit -b x-theirs -m "Mine one" mine1.txt > /dev/null 2>&1
git -C "$WORK" config loom.remoteType plain
gl_capture push x-theirs --force --no-pr
assert_exit_fail "$CODE" "alias_destination_refused"
assert_contains "$OUT" "origin/x-theirs is foreign branch mate's remote branch" "alias_destination_msg"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse x-theirs)" "$THEIRS_TIP" "alias_destination_untouched"

describe "a push mapping onto the foreign branch's remote branch is refused"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
gl branch y-mine > /dev/null 2>&1
write_file mine1.txt "mine one"
gl commit -b y-mine -m "Mine one" mine1.txt > /dev/null 2>&1
git -C "$WORK" config loom.remoteType plain
git -C "$WORK" config remote.origin.push refs/heads/y-mine:refs/heads/x-theirs
gl_capture push y-mine --force --no-pr
assert_exit_fail "$CODE" "push_mapping_refused"
assert_contains "$OUT" "origin/x-theirs is foreign branch x-theirs's remote branch" "push_mapping_msg"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse x-theirs)" "$THEIRS_TIP" "push_mapping_foreign_untouched"

describe "a push mapping to a free name is followed"
git -C "$WORK" config remote.origin.push 'refs/heads/*:refs/heads/me/*'
gl_capture push y-mine --force --no-pr
assert_exit_ok "$CODE" "push_mapping_free_ok"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse me/y-mine)" "$(branch_oid y-mine)" "push_mapping_free_pushed"
assert_eq "$(git -C "$WORK" rev-parse --abbrev-ref y-mine@{upstream})" "origin/me/y-mine" "push_mapping_free_upstream"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse x-theirs)" "$THEIRS_TIP" "push_mapping_free_foreign_untouched"

describe "commit, fold and merge refuse a foreign checkout"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
switch_to x-theirs
write_file mine1.txt "mine one"
git -C "$WORK" add mine1.txt
gl_capture commit -l -m "Mine one"
assert_exit_fail "$CODE" "foreign_checkout_commit_refused"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "foreign_checkout_commit_ref_kept"
assert_eq "$(git -C "$WORK" diff --cached --name-only)" "mine1.txt" "foreign_checkout_commit_staged_kept"
gl_capture fold HEAD
assert_exit_fail "$CODE" "foreign_checkout_fold_refused"
assert_contains "$OUT" "Branch x-theirs is foreign" "foreign_checkout_fold_msg"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "foreign_checkout_fold_ref_kept"
assert_eq "$(git -C "$WORK" diff --cached --name-only)" "mine1.txt" "foreign_checkout_fold_staged_kept"
gl_capture merge g-own
assert_exit_fail "$CODE" "foreign_checkout_merge_refused"
assert_contains "$OUT" "Branch x-theirs is foreign" "foreign_checkout_merge_msg"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "foreign_checkout_merge_ref_kept"
assert_no_merge_in_progress "foreign_checkout_merge_no_state"

# ── GitHub (gh shim) ──────────────────────────────────────────────────────────

if [[ "$OSTYPE" == "msys" || "$OSTYPE" == "cygwin" ]]; then
    skipped "github scenarios (Rust cannot spawn the shell gh shim on Windows)"
    pass
fi
unset GH_TOKEN GITHUB_TOKEN

describe "gerrit and azure refuse a PR stacked on a foreign branch"
setup_stacked
for forge in gerrit azure; do
    git -C "$WORK" config loom.remoteType "$forge"
    gl_capture push y-mine
    assert_exit_fail "$CODE" "${forge}_foreign_fail"
    assert_contains "$OUT" "Cannot create a PR stacked on foreign branch x-theirs" "${forge}_foreign_msg"
done
CODE=0
git -C "$TMPROOT/remote.git" rev-parse -q --verify refs/heads/y-mine > /dev/null || CODE=$?
assert_exit_fail "$CODE" "forge_foreign_nothing_pushed"

describe "github: no open PR on the foreign branch refuses before pushing"
setup_stacked
install_gh_shim
github_origin
gl_gh_capture push y-mine
assert_exit_fail "$CODE" "gh_foreign_no_pr_fail"
assert_contains "$OUT" "Foreign branch x-theirs has no open PR" "gh_foreign_no_pr_msg"
CODE=0
git -C "$TMPROOT/remote.git" rev-parse -q --verify refs/heads/y-mine > /dev/null || CODE=$?
assert_exit_fail "$CODE" "gh_foreign_no_pr_nothing_pushed"
gl_gh_capture push y-mine --no-pr
assert_exit_ok "$CODE" "gh_foreign_no_pr_flag_ok"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse refs/heads/y-mine)" "$(branch_oid y-mine)" "gh_foreign_no_pr_flag_pushed"

describe "github: a foreign ref moved past HEAD still needs its open PR"
setup_stacked
install_gh_shim
github_origin
MOVED=$(git -C "$WORK" commit-tree -p "$THEIRS_TIP" -m "Theirs three" "$THEIRS_TIP^{tree}")
git -C "$WORK" branch -f x-theirs "$MOVED"
gl_gh_capture push y-mine
assert_exit_fail "$CODE" "gh_foreign_moved_fail"
assert_contains "$OUT" "Foreign branch x-theirs has no open PR" "gh_foreign_moved_msg"
CODE=0
git -C "$TMPROOT/remote.git" rev-parse -q --verify refs/heads/y-mine > /dev/null || CODE=$?
assert_exit_fail "$CODE" "gh_foreign_moved_nothing_pushed"

describe "github: a foreign PR in no stack gets a new stack, with a notice"
setup_stacked
install_gh_shim
github_origin
echo "5 $BASE_BRANCH owner" > "$GH_STATE/pr_x-theirs"
gl_gh_capture push y-mine
assert_exit_ok "$CODE" "gh_foreign_create_ok"
assert_contains "$OUT" "Pushed y-mine to origin" "gh_foreign_create_pushed"
assert_not_contains "$OUT" "x-theirs to origin" "gh_foreign_create_not_pushed"
assert_contains "$OUT" "PR created: https://github.com/owner/repo/pull/2" "gh_foreign_create_pr"
assert_contains "$OUT" "Stack #7 registered with 2 PRs" "gh_foreign_create_stack"
assert_contains "$OUT" "Linked x-theirs's PR #5 into the new stack" "gh_foreign_create_notice"
log="$(cat "$GH_LOG")"
assert_contains "$log" "pr create --head y-mine --base x-theirs --repo owner/repo" "gh_foreign_create_base"
assert_contains "$log" "api --method POST repos/owner/repo/stacks --input -" "gh_foreign_create_post"
assert_contains "$log" 'STDIN: {"pull_requests":[5,2]}' "gh_foreign_create_body"

describe "github: an own PR with another base is retargeted to the foreign branch"
echo "2 $BASE_BRANCH owner" > "$GH_STATE/pr_y-mine"
: > "$GH_LOG"
gl_gh_capture push y-mine
assert_exit_ok "$CODE" "gh_foreign_retarget_ok"
assert_contains "$OUT" "Retargeted to x-theirs" "gh_foreign_retarget_msg"
assert_contains "$(cat "$GH_LOG")" "pr edit 2 --repo owner/repo --base x-theirs" "gh_foreign_retarget_edit"
assert_contains "$OUT" "Stack #7 already links these 2 PRs" "gh_foreign_retarget_complete"

describe "github: a foreign PR already in a stack is extended with the own PR"
setup_stacked
install_gh_shim
github_origin
echo "5 $BASE_BRANCH owner" > "$GH_STATE/pr_x-theirs"
echo 3 > "$GH_STATE/stack_5"
gl_gh_capture push y-mine
assert_exit_ok "$CODE" "gh_foreign_extend_ok"
assert_contains "$OUT" "Stack #3 extended with 1 PR" "gh_foreign_extend_msg"
assert_not_contains "$OUT" "1 PRs" "gh_foreign_extend_msg_singular"
assert_not_contains "$OUT" "Linked" "gh_foreign_extend_no_notice"
log="$(cat "$GH_LOG")"
assert_contains "$log" "api --method POST repos/owner/repo/stacks/3/add --input -" "gh_foreign_extend_post"
assert_contains "$log" 'STDIN: {"pull_requests":[2]}' "gh_foreign_extend_body"

describe "github: a foreign PR below the top of its stack leaves the stack alone"
setup_stacked
install_gh_shim
github_origin
echo "5 $BASE_BRANCH owner" > "$GH_STATE/pr_x-theirs"
echo "6 x-theirs owner" > "$GH_STATE/pr_x-theirs-2"
echo 3 > "$GH_STATE/stack_5"
echo 3 > "$GH_STATE/stack_6"
gl_gh_capture push y-mine
assert_exit_ok "$CODE" "gh_foreign_mid_stack_ok"
assert_contains "$OUT" "Stack #3 has PRs above #5" "gh_foreign_mid_stack_warn"
assert_not_contains "$(cat "$GH_LOG")" "api --method POST" "gh_foreign_mid_stack_no_post"

describe "github: a stack loom cannot read is left alone"
setup_stacked
install_gh_shim
github_origin
echo "5 $BASE_BRANCH owner" > "$GH_STATE/pr_x-theirs"
echo 3 > "$GH_STATE/stack_5"
touch "$GH_STATE/no_stack_read"
gl_gh_capture push y-mine
assert_exit_ok "$CODE" "gh_foreign_unread_stack_ok"
assert_contains "$OUT" "Could not read the GitHub stack of these PRs" "gh_foreign_unread_stack_warn"
assert_not_contains "$OUT" "has PRs above" "gh_foreign_unread_stack_no_shape"
assert_not_contains "$(cat "$GH_LOG")" "api --method POST" "gh_foreign_unread_stack_no_post"

describe "github: an own branch on a newer upstream targets it, not a foreign branch there"
setup_newer_base
gl merge --foreign origin/x-theirs > /dev/null 2>&1
git -C "$WORK" branch -q --no-track g-up "origin/$BASE_BRANCH"
switch_to g-up
commit_file "Up own" "upown.txt"
switch_to integration
gl merge g-up > /dev/null 2>&1
install_gh_shim
github_origin
gl_gh_capture push g-up
assert_exit_ok "$CODE" "gh_newer_base_push_ok"
assert_contains "$(cat "$GH_LOG")" "pr create --head g-up --base $BASE_BRANCH --repo owner/repo" "gh_newer_base_push_base"

describe "github: a foreign branch on another repository is refused before the push"
setup_stacked
install_gh_shim
github_origin
git -C "$WORK" remote add colleague "https://github.com/colleague/repo.git"
git -C "$WORK" update-ref refs/remotes/colleague/x-theirs "$THEIRS_TIP"
git -C "$WORK" config branch.x-theirs.remote colleague
echo "5 $BASE_BRANCH owner" > "$GH_STATE/pr_x-theirs"
gl_gh_capture push y-mine
assert_exit_fail "$CODE" "gh_foreign_other_repo_fail"
assert_contains "$OUT" "Its remote branch is not on owner/repo" "gh_foreign_other_repo_msg"
CODE=0
git -C "$TMPROOT/remote.git" rev-parse -q --verify refs/heads/y-mine > /dev/null || CODE=$?
assert_exit_fail "$CODE" "gh_foreign_other_repo_nothing_pushed"

describe "a plain merge of an own branch with a woven foreign branch merged in is refused"
setup_foreign
gl merge --foreign origin/x-theirs > /dev/null 2>&1
git -C "$WORK" branch -q mixed "$(git -C "$WORK" rev-parse "@{u}")"
switch_to mixed
commit_file "Mixed one" "mixed1.txt"
git -C "$WORK" merge -q --no-ff -m "Merge x-theirs into mixed" x-theirs
switch_to integration
before=$(head_hash)
gl_capture merge mixed
assert_exit_fail "$CODE" "plain_merge_foreign_inside_refused"
assert_contains "$OUT" "Branch mixed has foreign branch x-theirs merged in" "plain_merge_foreign_inside_msg"
assert_eq "$(head_hash)" "$before" "plain_merge_foreign_inside_untouched"

describe "drop and unmerge keep a merged tip only the merge holds"
setup_foreign
git -C "$WORK" branch -q --track x-theirs origin/x-theirs
switch_to x-theirs
commit_file "Theirs local" "theirs3.txt"
switch_to integration
gl merge --foreign x-theirs > /dev/null 2>&1
git -C "$WORK" branch -q -f x-theirs "$THEIRS_TIP"
before=$(head_hash)
gl_capture drop -y x-theirs
assert_exit_fail "$CODE" "pin_ahead_drop_refused"
assert_contains "$OUT" "merged tip" "pin_ahead_drop_msg"
gl_capture unmerge x-theirs
assert_exit_fail "$CODE" "pin_ahead_unmerge_refused"
assert_contains "$OUT" "merged tip" "pin_ahead_unmerge_msg"
assert_eq "$(head_hash)" "$before" "pin_ahead_untouched"
assert_eq "$(branch_oid x-theirs)" "$THEIRS_TIP" "pin_ahead_ref_untouched"

describe "with push.default=upstream, a push writes the branch the check read"
setup_foreign
git -C "$WORK" branch -q --track mate origin/x-theirs
gl merge --foreign mate > /dev/null 2>&1
gl branch x-theirs --on mate > /dev/null 2>&1
write_file mine1.txt "mine one"
gl commit -b x-theirs -m "Mine one" mine1.txt > /dev/null 2>&1
git -C "$WORK" config branch.x-theirs.remote origin
git -C "$WORK" config branch.x-theirs.merge refs/heads/mine
git -C "$WORK" config push.default upstream
git -C "$WORK" config loom.remoteType plain
gl_capture push x-theirs
assert_exit_ok "$CODE" "upstream_default_push_ok"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse mine)" "$(branch_oid x-theirs)" "upstream_default_push_wrote_mine"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse x-theirs)" "$THEIRS_TIP" "upstream_default_push_foreign_untouched"
git -C "$WORK" config branch.x-theirs.merge refs/heads/x-theirs
gl_capture push x-theirs
assert_exit_fail "$CODE" "upstream_default_push_to_foreign_refused"
assert_contains "$OUT" "is foreign branch mate's remote branch" "upstream_default_push_to_foreign_msg"
assert_eq "$(git -C "$TMPROOT/remote.git" rev-parse x-theirs)" "$THEIRS_TIP" "upstream_default_push_to_foreign_untouched"

pass
