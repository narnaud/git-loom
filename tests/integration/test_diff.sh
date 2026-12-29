#!/usr/bin/env bash
# Integration tests for: gl diff --remote
set -euo pipefail
source "$(dirname "$0")/helpers.sh"

CHANGE_ID=I0123456789abcdef0123456789abcdef01234567

# Make `feature` one commit on the current upstream, and weave it anew.
# Usage: rewrite_feature "content"
rewrite_feature() {
    git -C "$WORK" checkout -q --no-track -B feature "origin/$BASE_BRANCH"
    echo "$1" | tee "$WORK/mine.txt" > "$WORK/other.txt"
    git -C "$WORK" add mine.txt other.txt
    git -C "$WORK" commit -q -m "Mine" -m "Change-Id: $CHANGE_ID"
    switch_to integration
    git -C "$WORK" reset -q --hard "origin/$BASE_BRANCH"
    weave_branch feature
}

# `feature` pushed as "old", then rewritten as "new" on an upstream that moved.
# Usage: setup_pushed [gerrit]
setup_pushed() {
    setup_repo_with_remote
    git -C "$WORK" config loom.remoteType "${1:-plain}"
    rewrite_feature "old"
    if [[ "${1:-}" == gerrit ]]; then
        gl push feature > /dev/null 2>&1
    else
        git -C "$WORK" push -q origin feature
    fi
    PUSHED=$(branch_oid feature)
    switch_to "$BASE_BRANCH"
    commit_file "Upstream" "upstream.txt"
    git -C "$WORK" push -q origin "$BASE_BRANCH"
    rewrite_feature "new"
}

# ── LOCAL AGAINST PUSHED ──────────────────────────────────────────────────────

describe "--remote shows my changes, not what the rebase brought in"
setup_pushed
before="$(git -C "$WORK" for-each-ref; git -C "$WORK" config --list --local)"
gl_capture diff --remote feature -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "pushed_ok"
assert_contains     "$OUT" "-old"         "pushed_old"
assert_contains     "$OUT" "+new"         "pushed_new"
assert_not_contains "$OUT" "upstream.txt" "pushed_no_upstream"
assert_eq "$before" "$(git -C "$WORK" for-each-ref; git -C "$WORK" config --list --local)" "pushed_read_only"

describe "a branch or a commit can be named by short ID, a commit by its full hash"
gl_capture diff --remote "$(branch_sid_from_status feature)" -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "pushed_branch_sid_ok"
assert_contains "$OUT" "-old" "pushed_branch_sid"
gl_capture diff --remote "$(commit_sid_from_status Mine)" -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "pushed_commit_sid_ok"
assert_contains "$OUT" "-old" "pushed_commit_sid"
gl_capture diff --remote "$(branch_oid feature)" -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "pushed_commit_hash_ok"
assert_contains "$OUT" "-old" "pushed_commit_hash_old"
assert_contains "$OUT" "+new" "pushed_commit_hash_new"

describe "file tokens and git options still apply"
gl_capture diff --remote feature mine.txt -- --name-only
assert_exit_ok "$CODE" "pushed_files_ok"
assert_eq "$OUT" "mine.txt" "pushed_files"

describe "without a branch, agent mode asks for one"
create_feature_branch "local-wip"
gl_capture_json --agent diff --remote
assert_eq "10" "$CODE" "pushed_needs_input_exit"
assert_contains "$(json_line)" '"status":"needs_input"' "pushed_needs_input"
assert_contains "$(json_line)" '"feature"' "pushed_needs_input_option"
assert_not_contains "$(json_line)" 'local-wip' "pushed_needs_input_not_hidden"
gl_capture_json --agent diff --remote mine.txt -- --stat
assert_eq "10" "$CODE" "pushed_needs_input_hint_exit"
assert_contains "$(json_line)" 'loom diff --remote <branch> mine.txt -- --stat' "pushed_needs_input_hint"

describe "what cannot be compared is refused"
create_feature_branch "unpushed"
gl_capture diff --remote unpushed
assert_exit_fail "$CODE" "pushed_never_fails"
assert_contains "$OUT" "Nothing of unpushed is on origin" "pushed_never_msg"
gl_capture diff --remote feature unpushed
assert_exit_fail "$CODE" "pushed_refuses_two_fails"
assert_contains "$OUT" "takes one branch or commit" "pushed_refuses_two"
commit_file "Loose" "loose.txt"
gl_capture diff --remote "$(head_hash)"
assert_exit_fail "$CODE" "pushed_refuses_loose_fails"
assert_contains "$OUT" "is on no feature branch" "pushed_refuses_loose"
gl_capture diff --remote --staged
assert_exit_fail "$CODE" "pushed_refuses_staged"

describe "a stacked branch is compared without the branches below it"
setup_pushed
gl branch upper --on feature > /dev/null 2>&1
write_file upper.txt "old"
gl commit -b upper -m "Upper" upper.txt > /dev/null 2>&1
git -C "$WORK" push -q -f origin feature upper
echo "newer" | tee "$WORK/mine.txt" > "$WORK/other.txt"
gl fold mine.txt other.txt "$(commit_sid_from_status Mine)" > /dev/null 2>&1
write_file upper.txt "new"
gl fold upper.txt "$(commit_sid_from_status Upper)" > /dev/null 2>&1
gl_capture diff --remote upper -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "pushed_stacked_ok"
assert_contains     "$OUT" "+new"     "pushed_stacked_own"
assert_not_contains "$OUT" "mine.txt" "pushed_stacked_not_below"
gl_capture diff --remote feature -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "pushed_stacked_lower_ok"
assert_contains     "$OUT" "+newer"    "pushed_stacked_lower"
assert_not_contains "$OUT" "upper.txt" "pushed_stacked_not_above"

describe "the conflict warning names only the files asked for"
setup_pushed
switch_to "$BASE_BRANCH"
echo "up" > "$WORK/mine.txt"
git -C "$WORK" add mine.txt
git -C "$WORK" commit -q -m "Upstream takes mine.txt"
git -C "$WORK" push -q origin "$BASE_BRANCH"
rewrite_feature "new"
gl_capture diff --remote feature
assert_exit_ok "$CODE" "pushed_conflict_ok"
assert_contains "$OUT" "resolved in: mine.txt" "pushed_conflict_warns"
assert_not_contains "$(gl diff --remote feature 2>/dev/null)" "The rebase conflicted" "pushed_conflict_on_stderr"
gl_capture diff --remote feature other.txt
assert_exit_ok "$CODE" "pushed_conflict_filter_ok"
assert_not_contains "$OUT" "The rebase conflicted" "pushed_conflict_filter"
gl_capture diff --remote feature .
assert_exit_ok "$CODE" "pushed_conflict_whole_tree_ok"
assert_contains "$OUT" "resolved in: mine.txt" "pushed_conflict_whole_tree"

# ── GERRIT ────────────────────────────────────────────────────────────────────

describe "on Gerrit, a branch or a commit is compared with the patch set last pushed"
setup_pushed gerrit
gl_capture diff --remote feature -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "gerrit_ok"
assert_contains     "$OUT" "-old"         "gerrit_old"
assert_contains     "$OUT" "+new"         "gerrit_new"
assert_not_contains "$OUT" "upstream.txt" "gerrit_no_upstream"
gl_capture diff --remote "$(commit_sid_from_status Mine)" -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "gerrit_commit_ok"
assert_contains "$OUT" "-old" "gerrit_commit_old"

describe "on Gerrit, a patch set that is not here is fetched from the push URL, not from a mirror"
git clone -q --bare --no-local "$TMPROOT/remote.git" "$TMPROOT/mirror.git"
git -C "$WORK" remote set-url origin "$TMPROOT/mirror.git"
git -C "$WORK" remote set-url --push origin "$TMPROOT/remote.git"
git -C "$WORK" reflog expire --expire=now --all
git -C "$WORK" gc -q --prune=now
git -C "$WORK" cat-file -e "$PUSHED" 2>/dev/null && fail "the patch set is still here"
before="$(git -C "$WORK" for-each-ref; git -C "$WORK" config --list --local)"
gl_capture diff --remote feature -- --no-ext-diff --no-color
assert_exit_ok "$CODE" "gerrit_fetched_ok"
assert_contains "$OUT" "-old" "gerrit_fetched_old"
assert_eq "$before" "$(git -C "$WORK" for-each-ref; git -C "$WORK" config --list --local)" "gerrit_read_only"

pass
