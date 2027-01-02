#!/usr/bin/env bash
# Integration tests for foreign branches: gl merge --foreign (Spec 025)
set -euo pipefail
source "$(dirname "$0")/helpers.sh"

# A colleague's branch `theirs` (T1), started before the integration base (M1)
# and pushed; HEAD is on `integration` at M1.
setup_colleague() {
    setup_repo_with_remote
    COL="$TMPROOT/colleague"
    git clone -q "$TMPROOT/remote.git" "$COL"
    git -C "$COL" config user.email "col@test.com"
    git -C "$COL" config user.name "Colleague"
    git -C "$COL" switch -q -c theirs
    commit_file_in "$COL" "T1" "t1.txt"
    git -C "$COL" push -q origin theirs
    upstream_commit "M1" "m1.txt"
    git -C "$WORK" fetch -q
    git -C "$WORK" reset -q --hard "origin/$BASE_BRANCH"
    git -C "$WORK" config loom.remoteType plain
    THEIRS="$(branch_oid origin/theirs)"
}

# Usage: upstream_commit "message" "file"
upstream_commit() {
    git -C "$COL" switch -q "$BASE_BRANCH"
    commit_file_in "$COL" "$1" "$2"
    git -C "$COL" push -q origin "$BASE_BRANCH"
    git -C "$COL" switch -q theirs
}

# Usage: colleague_branch <name> <start> <subject> <file>
# Pushed by the colleague and fetched here.
colleague_branch() {
    git -C "$COL" fetch -q
    git -C "$COL" switch -q --no-track -c "$1" "$2"
    commit_file_in "$COL" "$3" "$4"
    git -C "$COL" push -q origin "$1"
    git -C "$COL" switch -q theirs
    git -C "$WORK" fetch -q
}

# Usage: own_commit <branch> <subject> <file>
own_commit() {
    write_file "$3" "$2"
    gl commit -b "$1" -m "$2" "$3" > /dev/null
}

# Usage: refused "<args>" "<message>" ["<way out>"]
# Nothing moves: HEAD, any branch, the index or the tree. Backquotes are
# dropped, as loom prints a color for them.
refused() {
    local before
    before="$(snapshot)"
    # shellcheck disable=SC2086
    gl_capture $1
    assert_exit_fail "$CODE" "refuse: $1"
    assert_contains "$OUT" "${2//\`/}" "refuse: $1"
    [[ -z "${3:-}" ]] || assert_contains "$OUT" "${3//\`/}" "way out: $1"
    assert_eq "$before" "$(snapshot)" "refuse untouched: $1"
    assert_no_state_file "refuse: $1"
}

snapshot() {
    git -C "$WORK" for-each-ref
    git -C "$WORK" rev-parse HEAD
    git -C "$WORK" status --porcelain
    git -C "$WORK" ls-files -s
    diff_patch HEAD
    git -C "$WORK" config --get-regexp loomforeign || true
}

# Usage: refused_hunks "<args>" "<message>"
# `refused` after the first hunk the command lists is picked.
refused_hunks() {
    local pick
    # shellcheck disable=SC2086
    gl_capture_json --agent $1
    assert_eq "10" "$CODE" "hunk list: $1"
    pick="--hunks $(json_line | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)"
    pick="$pick --hunks-from $(json_line | grep -o '"fingerprint":"[^"]*"' | cut -d'"' -f4)"
    refused "--agent $1 $pick" "$2"
}

assert_untouched() {
    assert_eq "$THEIRS" "$(branch_oid theirs)" "$1: ref"
    git -C "$WORK" merge-base --is-ancestor "$THEIRS" HEAD \
        || fail "[$1] HEAD lost the foreign commit"
    assert_eq "$(git -C "$WORK" log --pretty=%s | grep -c '^T1$')" "1" "$1: one copy"
    assert_no_state_file "$1"
}

mark() { git -C "$WORK" config --get branch.theirs.loomForeign || true; }

# ── KEPT ──────────────────────────────────────────────────────────────────────

describe "merge --foreign keeps the branch through every rewrite around it"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
assert_eq "$THEIRS" "$(mark)" "mark"
own_commit mine "A1" a1.txt
assert_untouched "commit"
gl reword mine -m renamed > /dev/null
gl reword "$(branch_oid renamed)" -m "A1 reworded" > /dev/null
assert_untouched "reword"
own_commit renamed "A2" a2.txt
gl swap "$(branch_oid renamed)" "$(branch_oid renamed~1)" > /dev/null
gl drop "$(branch_oid renamed~1)" -y > /dev/null
assert_untouched "swap_drop"
commit_file "Loose" "loose.txt"
gl fold "$(head_hash)" renamed > /dev/null
assert_untouched "fold"
gl_capture_json --agent status
assert_contains "$(json_line)" '"name":"theirs","remote":"synced","foreign":true' "json_foreign"
gl_capture status
assert_contains "$OUT" "[theirs] ✓ foreign" "status_foreign"

describe "update keeps it where it is, above the new upstream"
upstream_commit "M2" "m2.txt"
gl update > /dev/null
assert_untouched "update"
assert_eq "$(branch_oid "origin/$BASE_BRANCH")" "$(branch_oid renamed~2)" "own_rebased"
git -C "$COL" push -q origin --delete theirs
gl update -y > /dev/null
assert_untouched "update_gone"
assert_eq "$THEIRS" "$(mark)" "gone_mark"

describe "absorb leaves a foreign commit alone"
write_file t1.txt changed
refused "absorb" "out of scope"
assert_untouched "absorb"

describe "an aborted merge leaves no mark, a continued one does"
setup_colleague
commit_file "Clash" "t1.txt"
gl_capture merge --foreign origin/theirs
assert_state_file "conflict_paused"
gl abort > /dev/null
assert_eq "" "$(mark)" "abort_no_mark"
gl_capture merge --foreign origin/theirs
write_file t1.txt resolved
git -C "$WORK" add t1.txt
gl continue > /dev/null
assert_eq "$THEIRS" "$(mark)" "continue_mark"
assert_untouched "continued"

# ── REFUSED ───────────────────────────────────────────────────────────────────

describe "commands that would change or push it refuse, until it is made one's own"
setup_colleague
printf 'a\n' > "$COL/two_a.txt"
printf 'b\n' > "$COL/two_b.txt"
git -C "$COL" add two_a.txt two_b.txt
git -C "$COL" commit -q -m T2
git -C "$COL" push -q origin theirs
git -C "$WORK" fetch -q
THEIRS="$(branch_oid origin/theirs)"
gl merge --foreign origin/theirs > /dev/null
own_commit mine "A1" a1.txt
commit_file "Loose" "loose.txt"
git -C "$WORK" branch -q inside "$THEIRS"
loose="$(head_hash)"
own="$(branch_oid mine)"
short="$(git -C "$WORK" rev-parse --short "$THEIRS")"
gl_capture_json --agent status -f
theirs_file="$(json_line | grep -o '"id":"[a-z0-9]*:0","path":"two_a.txt"' | cut -d'"' -f4)"
write_file staged.txt staged
git -C "$WORK" add staged.txt
write_file a1.txt dirty
out='`loom unmerge theirs` takes it out; `loom merge theirs` after that'
for args in "commit -b theirs -m x" "drop theirs -y" "push theirs" "update theirs" \
    "fold $loose theirs" "branch new --on $THEIRS" "branch new --on theirs"; do
    refused "$args" 'is foreign: loom never rewrites or pushes what `theirs` holds' "$out"
done
for args in "fold $THEIRS" "fold staged.txt $THEIRS" "fold $loose $THEIRS" \
    "fold --above $loose $THEIRS" "fold --below $THEIRS $own" "fold -p $THEIRS" "fold -p $loose $THEIRS"; do
    refused "$args" "upstream side of the integration base" \
        'It may belong to a foreign branch, which `loom status` marks'
done
for args in "fold $THEIRS mine" "fold -c $THEIRS new" "swap $THEIRS $own"; do
    refused "$args" "not found in weave graph"
done
refused "drop $THEIRS -y" "Cannot drop commit: $short not found in weave graph"
for args in "fold $theirs_file zz" "split $THEIRS -m x two_a.txt" "reword $THEIRS -m x"; do
    refused "$args" "is not one of the commits loom rewrites"
done
for args in "fold -p $THEIRS zz" "split -p $THEIRS -m x"; do
    refused_hunks "$args" "is not one of the commits loom rewrites"
done
refused "fold -p $THEIRS $own" "Source commit must be newer than target commit"
for args in "commit -b inside -m x" "fold $loose inside" "push inside" "drop inside -y"; do
    refused "$args" 'Branch `inside` is foreign: loom never rewrites or pushes what `theirs` holds' \
        '`loom unmerge theirs` takes it out; `loom merge inside` after that'
done
gl unmerge theirs > /dev/null
assert_eq "" "$(mark)" "unmerge_mark"
assert_eq "$THEIRS" "$(branch_oid theirs)" "unmerge_ref"
assert_log_not_contains "T1" "unmerge_out"
gl merge inside > /dev/null
gl commit -b inside -m "I1" > /dev/null
gl push --no-pr inside > /dev/null
assert_eq "$(branch_oid inside)" "$(git -C "$TMPROOT/remote.git" rev-parse inside)" "inside_pushed"

describe "an unreadable mark stops every command, and says how to clear it"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
own_commit mine "A1" a1.txt
bad='`branch.theirs.loomForeign` is not the full hash of a commit'
for value in true "" "$(git -C "$WORK" rev-parse --short "$THEIRS")"; do
    git -C "$WORK" config branch.theirs.loomForeign "$value"
    refused "status" "$bad"
    refused "reword $(branch_oid mine) -m x" "$bad"
done
git -C "$WORK" config --unset branch.theirs.loomForeign
printf '[branch "theirs"]\n\tloomForeign\n' >> "$WORK/.git/config"
refused "update" "$bad" '`git config --unset-all branch.theirs.loomForeign`'
git -C "$WORK" config --unset-all branch.theirs.loomForeign
gl status > /dev/null

describe "a woven foreign branch is not merged again, wherever its ref is"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
again='Branch `theirs` is already woven here, as a foreign branch'
refused "merge theirs" "$again" '`loom unmerge theirs` first'
commit_file_in "$COL" "T2" "t2.txt"
git -C "$COL" push -q origin theirs
git -C "$WORK" fetch -q
refused "merge --foreign origin/theirs" "$again" \
    'then for a new version `git branch -f theirs <new tip>`'
git -C "$WORK" branch -q -f theirs origin/theirs
refused "merge theirs" "$again" '`loom unmerge theirs` first'
refused "merge --foreign theirs" "$again" '`loom unmerge theirs` first'
own_commit mine "A1" a1.txt
git -C "$WORK" merge-base --is-ancestor "$THEIRS" HEAD || fail "moved ref: pin rewritten"
gl unmerge theirs > /dev/null
gl merge --foreign theirs > /dev/null
assert_eq "$(branch_oid origin/theirs)" "$(mark)" "new_version_mark"
assert_log_contains "T2" "new_version"

describe "update refuses git's own rebase over a foreign branch"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
for b in o1 o2; do
    git -C "$WORK" switch -q --no-track -c "$b" "origin/$BASE_BRANCH"
    commit_file "$b" "$b.txt"
done
switch_to integration
git -C "$WORK" merge -q --no-ff o1 o2 -m octopus > /dev/null
refused "update" "Cannot update with a foreign branch woven" "git reset --keep"
git -C "$WORK" reset -q --keep HEAD^
gl merge o1 > /dev/null
gl merge o2 > /dev/null
upstream_commit "M2" "m2.txt"
gl update > /dev/null
assert_untouched "octopus"

# ── SHARED COMMITS ────────────────────────────────────────────────────────────

# Usage: rebase_way <branch> <ref>
# What the refusal of `<ref>`, built on `theirs`, prints for the local `<branch>`.
rebase_way() {
    local base fork
    base="$(git -C "$WORK" rev-parse --short "origin/$BASE_BRANCH")"
    fork="$(git -C "$WORK" rev-parse --short "$THEIRS")"
    echo "git rebase --onto $base $fork $1"
}

# Usage: follow "<rebase command>" <branch>
follow() {
    # shellcheck disable=SC2086
    git -C "$WORK" ${1#git } -q
    switch_to integration
    gl merge "$2" > /dev/null
}

describe "an own branch built on a foreign one is refused, then taken off it"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
git -C "$WORK" switch -q --no-track -c mine theirs
commit_file "A1" "a1.txt"
switch_to integration
rebase="$(rebase_way mine)"
way="\`$rebase\`, \`git switch integration\`, then \`loom merge mine\`"
refused "merge mine" 'Branch `mine` is built on foreign branch `theirs`' "$way"
refused "merge --foreign mine" 'Branch `mine` is built on foreign branch `theirs`' "$way"
follow "$rebase" mine
own_commit mine "A2" a2.txt
assert_untouched "taken_off"

describe "a remote branch built on a foreign one gets a local branch first"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
colleague_branch upper theirs "U1" u1.txt
refused "merge origin/upper" 'Branch `origin/upper` is built on foreign branch `theirs`' \
    '`git branch upper origin/upper`, then `loom merge upper`'
git -C "$WORK" branch -q upper origin/upper
refused "merge origin/upper" 'is built on foreign branch `theirs`' 'If it is yours, `loom merge upper`'
rebase="$(rebase_way upper)"
refused "merge upper" 'is built on foreign branch `theirs`' "\`$rebase\`"
follow "$rebase" upper
assert_log_contains "U1" "remote_taken_off"
assert_untouched "remote_taken_off"

describe "a pull request built on a foreign branch is kept for the printed steps"
for way in own foreign; do
    setup_colleague
    git -C "$WORK" config loom.remoteType github
    gl merge --foreign origin/theirs > /dev/null
    colleague_branch upper theirs "U1" u1.txt
    git -C "$COL" push -q origin upper:refs/pull/7/head
    rebase="$(rebase_way pr/7)"
    gl_capture merge --pr 7
    assert_exit_fail "$CODE" "pr_refused: $way"
    assert_contains "$OUT" "$rebase" "pr_way: $way"
    assert_eq "$(branch_oid origin/upper)" "$(branch_oid pr/7)" "pr_kept: $way"
    if [[ $way == own ]]; then
        follow "$rebase" pr/7
        assert_untouched "pr_taken_off"
    else
        gl unmerge theirs > /dev/null
        gl merge --foreign pr/7 > /dev/null
    fi
    assert_log_contains "U1" "pr_merged: $way"
done

describe "a foreign branch built on another replaces it"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
colleague_branch upper theirs "U1" u1.txt
refused "merge --foreign origin/upper" 'is built on foreign branch `theirs`' \
    'unmerge `theirs`, then merge this one with `--foreign`'
gl unmerge theirs > /dev/null
gl merge --foreign origin/upper > /dev/null
own_commit mine "A1" a1.txt
assert_eq "$(branch_oid origin/upper)" "$(branch_oid upper)" "upper_ref"
assert_untouched "upper"

describe "a foreign branch built on an own one, or on a loose commit, is refused"
setup_colleague
own_commit mine "A1" a1.txt
gl push --no-pr mine > /dev/null
colleague_branch upper origin/mine "U1" u1.txt
shared="$(git -C "$WORK" rev-parse --short mine)"
refused "merge --foreign origin/upper" 'Branch `origin/upper`' "nmerge"
gl unmerge mine > /dev/null
gl merge --foreign origin/upper > /dev/null
refused "push mine" 'Branch `mine` is foreign: loom never rewrites or pushes what `upper` holds'
upstream_commit "M2" "m2.txt"
gl update > /dev/null
assert_eq "$(branch_oid origin/upper)" "$(branch_oid upper)" "on_own_upper"
assert_eq "$shared" "$(git -C "$WORK" rev-parse --short mine)" "on_own_mine"
setup_colleague
commit_file "Loose" "loose.txt"
git -C "$WORK" push -q origin HEAD:refs/heads/shared
colleague_branch upper origin/shared "U1" u1.txt
loose="$(git -C "$WORK" rev-parse --short HEAD)"
refused "merge --foreign origin/upper" "shares commit \`$loose\` with this integration branch" \
    "Unmerge the branch that holds \`$loose\`, then merge this one again"
gl fold -c "$loose" own > /dev/null
gl unmerge own > /dev/null
gl merge --foreign origin/upper > /dev/null

describe "update refuses a remote version built on a foreign branch"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
own_commit mine "A1" a1.txt
colleague_branch mine theirs "B1" b1.txt
git -C "$WORK" branch -q -u origin/mine mine
refused "update mine" 'is built on foreign branch `theirs`' 'Unmerge `theirs` first'
gl unmerge theirs > /dev/null
gl update mine > /dev/null
assert_log_contains "T1" "update_after_unmerge"

describe "commits upstream has are shared by nobody"
setup_colleague
upstream_commit "M2" "m2.txt"
colleague_branch newer "$BASE_BRANCH" "N1" n1.txt
colleague_branch newest "$BASE_BRANCH" "N2" n2.txt
gl merge --foreign origin/newer > /dev/null
gl branch mine > /dev/null
own_commit mine "A1" a1.txt
own_commit mine "A2" a2.txt
gl update > /dev/null
gl merge --foreign origin/newest > /dev/null
own_commit mine "A3" a3.txt
for b in newer newest; do
    assert_eq "$(branch_oid "origin/$b")" "$(branch_oid "$b")" "newer_base: $b"
    git -C "$WORK" merge-base --is-ancestor "origin/$b" HEAD || fail "newer_base: $b rewritten"
done

# ── NO DEAD END ───────────────────────────────────────────────────────────────

# `theirs` marked, its merge then undone with git.
setup_stale_mark() {
    setup_colleague
    gl merge --foreign origin/theirs > /dev/null
    git -C "$WORK" reset -q --hard HEAD^
}

describe "a mark whose merge is gone blocks nothing"
setup_stale_mark
gl_capture status
assert_not_contains "$OUT" "foreign" "stale_status"
refused "unmerge theirs" "Branch 'theirs' is not woven into the integration branch"
refused "drop theirs -y" "Branch 'theirs' is not woven into the integration branch" \
    "git branch -d theirs"
upstream_commit "M2" "m2.txt"
gl update -y > /dev/null
gl merge theirs > /dev/null
assert_eq "" "$(mark)" "stale_merged_as_own"
own_commit theirs "T2" t2.txt
setup_stale_mark
gl worktree new other > /dev/null
(cd "$(gl worktree path other)" && "$GL_BIN" merge theirs > /dev/null 2>&1)
assert_eq "" "$(mark)" "stale_merged_elsewhere"

describe "a landed branch leaves with the update, or stays an ordinary one"
for removal in "update -y" "--agent update"; do
    setup_colleague
    gl merge --foreign origin/theirs > /dev/null
    git -C "$COL" switch -q "$BASE_BRANCH"
    git -C "$COL" merge -q --no-ff theirs -m "Land theirs"
    git -C "$COL" push -q origin "$BASE_BRANCH"
    git -C "$WORK" fetch -q
    # Upstream has T1 already, the integration branch is not updated yet.
    own_commit mine "A1" a1.txt
    assert_untouched "landed: $removal"
    refused "push theirs" 'Branch `theirs` is foreign'
    # shellcheck disable=SC2086
    gl $removal > /dev/null
    if [[ $removal == "update -y" ]]; then
        assert_eq "" "$(git -C "$WORK" branch --list theirs)" "landed_removed"
        assert_eq "" "$(mark)" "landed_removed_mark"
    fi
    own_commit mine "A2" a2.txt
    git -C "$WORK" merge-base --is-ancestor "$THEIRS" HEAD || fail "landed: HEAD lost T1"
done
assert_eq "$THEIRS" "$(branch_oid theirs)" "landed_kept"
git -C "$WORK" branch -q -d theirs
assert_eq "" "$(mark)" "landed_mark"

describe "a ref upstream does not offer a branch whose pin is not"
setup_colleague
upstream_commit "M2" "m2.txt"
colleague_branch newer "$BASE_BRANCH" "N1" n1.txt
pin="$(branch_oid origin/newer)"
gl merge --foreign origin/newer > /dev/null
git -C "$WORK" branch -q -f newer "origin/$BASE_BRANCH"
gl update -y > /dev/null
assert_eq "$pin" "$(git -C "$WORK" config --get branch.newer.loomForeign || true)" "pin_kept_mark"
assert_eq "$(branch_oid "origin/$BASE_BRANCH")" "$(branch_oid newer)" "pin_kept_ref"

describe "an aborted merge in another worktree leaves a mark as it was"
setup_colleague
gl merge --foreign origin/theirs > /dev/null
gl worktree new other > /dev/null
other="$(gl worktree path other)"
# Switched away, so no worktree's integration branch holds the pin.
git -C "$WORK" switch -q --no-track -c parked
commit_file_in "$other" "Clash" "t1.txt"
(cd "$other" && "$GL_BIN" merge --foreign theirs > /dev/null 2>&1) || true
assert_eq "AA t1.txt" "$(git -C "$other" status --porcelain)" "other_paused"
(cd "$other" && "$GL_BIN" abort > /dev/null 2>&1)
assert_eq "$THEIRS" "$(mark)" "other_abort_mark"

describe "a stale mark does not hide a tip woven in another worktree"
setup_stale_mark
gl worktree new other > /dev/null
other="$(gl worktree path other)"
commit_file_in "$other" "Q1" "q1.txt"
git -C "$WORK" branch -q -f theirs "$(git -C "$other" rev-parse HEAD)"
refused "merge theirs" 'Branch `theirs` is already woven into'

describe "a mark held by another worktree stays, and blocks nothing here"
setup_colleague
own_commit mine "A1" a1.txt
gl push --no-pr mine > /dev/null
colleague_branch upper origin/mine "U1" u1.txt
gl worktree new other > /dev/null
other="$(gl worktree path other)"
(cd "$other" && "$GL_BIN" merge --foreign origin/upper > /dev/null 2>&1)
gl reword "$(branch_oid mine)" -m "A1 reworded" > /dev/null
own_commit mine "A2" a2.txt
refused "unmerge upper" "Branch 'upper' is not woven into the integration branch"
git -C "$WORK" branch -q -f upper "origin/$BASE_BRANCH"
refused "merge upper" 'Branch `upper` is already woven into' '`loom unmerge upper`'
(cd "$other" && "$GL_BIN" unmerge upper > /dev/null 2>&1)
git -C "$WORK" branch -q -f upper origin/upper
gl unmerge mine > /dev/null
gl merge upper > /dev/null

describe "a foreign branch that merged upstream in is kept, merges and all"
setup_colleague
git -C "$COL" merge -q --no-edit "origin/$BASE_BRANCH"
git -C "$COL" push -q origin theirs
git -C "$WORK" fetch -q
THEIRS="$(branch_oid origin/theirs)"
gl merge --foreign origin/theirs > /dev/null
own_commit mine "A1" a1.txt
assert_untouched "with_merge"
gl unmerge theirs > /dev/null
assert_log_not_contains "T1" "with_merge_unmerged"

pass
