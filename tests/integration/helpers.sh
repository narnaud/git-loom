#!/usr/bin/env bash
# Shared helpers for git-loom integration tests.
# Source this file at the top of each test_*.sh script.

set -euo pipefail
unset CDPATH  # keep cd from echoing the directory into $(...)

# ── Binary detection ──────────────────────────────────────────────────────
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

if [[ -z "${GL_BIN:-}" ]]; then
    if [[ "$OSTYPE" == "msys" || "$OSTYPE" == "cygwin" ]]; then
        GL_BIN="$REPO_ROOT/target/debug/git-loom.exe"
    else
        GL_BIN="$REPO_ROOT/target/debug/git-loom"
    fi
fi

if [[ ! -x "$GL_BIN" ]]; then
    echo "[NOK] $(basename "$0" .sh): binary not found at $GL_BIN — run 'cargo build' first"
    exit 1
fi

# loom must suppress the editor itself (`git merge --continue` is a
# `git commit` with no `--no-edit`), so an editor that leaks through fails
# the test instead of hanging it. The env var beats any core.editor.
export GIT_EDITOR=false

# ── Colors ────────────────────────────────────────────────────────────────
if [[ -t 1 ]]; then
    RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[0;33m'; NC='\033[0m'
else
    RED=''; GREEN=''; YELLOW=''; NC=''
fi

# ── Global state (set by setup helpers) ───────────────────────────────────
TMPROOT=""
WORK=""

# ── Temp dir tracking ─────────────────────────────────────────────────────
# A test creates one temp dir per scenario and reassigns TMPROOT each time, so
# every created dir has to be remembered to be removed at exit.
LOOM_TMPDIRS=()

# Create a temp dir and store its path in the named variable.
# Usage: new_tmpdir TMPROOT
new_tmpdir() {
    local dir
    dir="$(mktemp -d "${TMPDIR:-/tmp}/git-loom-test.XXXXXXXXXX")"
    LOOM_TMPDIRS+=("$dir")
    printf -v "$1" '%s' "$dir"
}

# Remove every temp dir created by new_tmpdir.
# Set LOOM_TEST_KEEP_TMP=1 to keep them for inspection after a failure.
cleanup_tmpdirs() {
    if [[ -n "${LOOM_TEST_KEEP_TMP:-}" ]]; then
        return 0
    fi
    local dir
    for dir in ${LOOM_TMPDIRS[@]+"${LOOM_TMPDIRS[@]}"}; do
        if [[ -n "$dir" ]]; then
            rm -rf "$dir"
        fi
    done
    LOOM_TMPDIRS=()
}
trap cleanup_tmpdirs EXIT

# ── Repo setup helpers ────────────────────────────────────────────────────

# Template for setup_repo_with_remote, built on its first call: a bare remote
# holding one commit, and its configured working clone. Each scenario gets a
# copy: building it from scratch took ~15 git spawns per scenario, about half
# of the suite's time on Windows.
LOOM_TEMPLATE=""

build_repo_template() {
    new_tmpdir LOOM_TEMPLATE

    # Build a seed repo with an initial commit
    local seed="$LOOM_TEMPLATE/seed"
    git init -q "$seed"
    git -C "$seed" config user.email "test@test.com"
    git -C "$seed" config user.name "Test"
    git -C "$seed" config core.autocrlf false
    touch "$seed/.gitkeep"
    git -C "$seed" add .
    git -C "$seed" commit -q -m "Initial"
    # Exported as BASE_BRANCH: git's default branch name differs per machine.
    BASE_BRANCH="$(git -C "$seed" rev-parse --abbrev-ref HEAD)"

    # Clone it as the bare remote
    git clone -q --bare "$seed" "$LOOM_TEMPLATE/remote.git"
    rm -rf "$seed"

    # Working clone
    local WORK="$LOOM_TEMPLATE/work"
    git clone -q "$LOOM_TEMPLATE/remote.git" "$WORK"
    git -C "$WORK" config user.email "test@test.com"
    git -C "$WORK" config user.name "Test"
    git -C "$WORK" config core.autocrlf false
    # Settings loom reads: the tests expect the defaults, whatever ~/.gitconfig says
    git -C "$WORK" config loom.changeId true
    git -C "$WORK" config loom.hideBranchPattern local-
    git -C "$WORK" config loom.statusContext 1
    git -C "$WORK" config loom.pruneGoneBranches false
    git -C "$WORK" config gerrit.createChangeId true
    git -C "$WORK" config gerrit.reviewUrl ""

    # Integration branch tracking origin/<default>
    git -C "$WORK" checkout -q -b integration
    git -C "$WORK" branch --set-upstream-to="origin/$BASE_BRANCH" integration > /dev/null 2>&1
}

# Create a repo with a bare remote.
# Sets WORK (integration branch, tracking origin/<default-branch>).
setup_repo_with_remote() {
    if [[ -z "$LOOM_TEMPLATE" ]]; then
        build_repo_template
    fi
    new_tmpdir TMPROOT
    cp -R "$LOOM_TEMPLATE/remote.git" "$LOOM_TEMPLATE/work" "$TMPROOT/"
    WORK="$TMPROOT/work"
    git -C "$WORK" remote set-url origin "$TMPROOT/remote.git"
    # The copy has fresh stat data: refresh the index before a plumbing
    # command takes .gitkeep for modified.
    git -C "$WORK" update-index -q --refresh
}

# Commit a single file in $WORK.
# Usage: commit_file "commit message" "filename.txt"
commit_file() {
    local msg="$1" file="$2"
    echo "$msg" > "$WORK/$file"
    git -C "$WORK" add "$file"
    git -C "$WORK" commit -q -m "$msg"
}

# Commit a single file in an arbitrary git repo (not necessarily $WORK).
# Usage: commit_file_in REPO "commit message" "filename.txt"
commit_file_in() {
    local repo="$1" msg="$2" file="$3"
    echo "$msg" > "$repo/$file"
    git -C "$repo" add "$file"
    git -C "$repo" commit -q -m "$msg"
}

# Create a feature branch at the current remote base (no commits on it yet).
# Usage: create_feature_branch "feature-a"
create_feature_branch() {
    local name="$1"
    local base_oid
    base_oid="$(git -C "$WORK" rev-parse "$(git -C "$WORK" rev-parse --abbrev-ref --symbolic-full-name @{u})")"
    git -C "$WORK" branch "$name" "$base_oid"
}

# Weave a branch into integration via --no-ff merge.
# Usage: weave_branch "feature-a"
weave_branch() {
    local name="$1"
    git -C "$WORK" merge -q --no-ff "$name" -m "Merge $name"
}

# ── Binary invocation ─────────────────────────────────────────────────────

# Run git-loom from $WORK with color and terminal prompts disabled.
gl() {
    (cd "$WORK" && NO_COLOR=1 GIT_TERMINAL_PROMPT=0 "$GL_BIN" "$@")
}

# ── Action helpers ────────────────────────────────────────────────────────

# ── GitHub (gh shim) ──

# Fake `gh`: records every invocation in $GH_LOG and keeps PR/stack state in
# $GH_STATE so successive pushes see the PRs earlier ones created.
install_gh_shim() {
    GH_SHIM="$TMPROOT/shim"
    GH_LOG="$TMPROOT/gh.log"
    GH_STATE="$TMPROOT/gh-state"
    mkdir -p "$GH_SHIM" "$GH_STATE"
    : > "$GH_LOG"
    cat > "$GH_SHIM/gh" <<'SHIM'
#!/usr/bin/env bash
set -euo pipefail
echo "$*${GH_TOKEN:+ [token $GH_TOKEN]}" >> "$GH_LOG"
arg_after() { local key="$1"; shift; while [[ $# -gt 1 ]]; do [[ "$1" == "$key" ]] && { echo "$2"; return; }; shift; done; echo ""; }
repo="$(arg_after --repo "$@")"
case "$1 ${2:-}" in
    "--version ")
        echo "gh version 9.9.9" ;;
    "auth status")
        # Logged-in accounts are $GH_STATE/account_<user>, holding the token;
        # $GH_STATE/active names the active one.
        accounts=""
        for f in "$GH_STATE"/account_*; do
            [[ -f "$f" ]] || continue
            user="${f##*/account_}"
            active=false; [[ "$(cat "$GH_STATE/active" 2>/dev/null)" == "$user" ]] && active=true
            accounts="$accounts${accounts:+,}{\"state\":\"success\",\"active\":$active,\"login\":\"$user\",\"token\":\"$(cat "$f")\"}"
        done
        echo "{\"hosts\":{\"github.com\":[$accounts]}}" ;;
    "pr list")
        # State files hold "<number> <base> <head owner> [<draft>]"; --head
        # matches the branch name whatever fork it lives in, like GitHub.
        head="$(arg_after --head "$@")"
        if [[ -f "$GH_STATE/pr_$head" ]]; then
            read -r number base owner draft < "$GH_STATE/pr_$head"
            echo "[{\"number\":$number,\"url\":\"https://github.com/$repo/pull/$number\",\"baseRefName\":\"$base\",\"isDraft\":${draft:-false},\"headRepositoryOwner\":{\"login\":\"${owner:-owner}\"}}]"
        else
            echo "[]"
        fi ;;
    "pr create")
        head="$(arg_after --head "$@")"
        base="$(arg_after --base "$@")"
        owner="${repo%%/*}"
        [[ "$head" == *:* ]] && { owner="${head%%:*}"; head="${head#*:}"; }
        draft=false; for arg in "$@"; do [[ "$arg" == --draft ]] && draft=true; done
        number=$(( $(ls "$GH_STATE" | grep -c '^pr_' || true) + 1 ))
        echo "$number $base $owner $draft" > "$GH_STATE/pr_$head"
        echo "https://github.com/$repo/pull/$number" ;;
    "pr edit")
        # $GH_STATE/no_edit makes the retarget fail, like a base GitHub lacks.
        [[ -f "$GH_STATE/no_edit" ]] && { echo "HTTP 422" >&2; exit 1; }
        number="$3"
        base="$(arg_after --base "$@")"
        for f in "$GH_STATE"/pr_*; do
            read -r n _ owner draft < "$f"
            [[ "$n" == "$number" ]] && echo "$number $base ${owner:-owner} ${draft:-false}" > "$f"
        done ;;
    "pr ready")
        # gh pr ready --undo <n> --repo <repo>: back to draft.
        [[ "$3" == "--undo" ]] || { echo "gh shim: only --undo is expected" >&2; exit 1; }
        number="$4"
        for f in "$GH_STATE"/pr_*; do
            read -r n base owner _ < "$f"
            [[ "$n" == "$number" ]] && echo "$number $base ${owner:-owner} true" > "$f"
        done ;;
    "api --hostname")
        # gh api --hostname github.com repos/<repo> --jq .permissions.push:
        # $GH_STATE/push_<token> lists the repos that token can push to, and
        # $GH_STATE/hidden_<token> the ones it cannot see (a 404).
        repo="${4#repos/}"
        grep -qxF "$repo" "$GH_STATE/hidden_${GH_TOKEN:-}" 2>/dev/null && { echo "HTTP 404" >&2; exit 1; }
        grep -qxF "$repo" "$GH_STATE/push_${GH_TOKEN:-}" 2>/dev/null && echo true || echo false ;;
    "api repos"*/stacks/*)
        # gh api repos/<repo>/stacks/<n>: every PR whose stack_<number> is n,
        # bottom first. PR numbers give that order, as a stack grows upward.
        # $GH_STATE/no_stack_read makes the read fail.
        [[ -f "$GH_STATE/no_stack_read" ]] && { echo "HTTP 502" >&2; exit 1; }
        stack="${2##*/}"; members=""
        for f in "$GH_STATE"/pr_*; do
            [[ -f "$f" ]] || continue
            read -r number base _ draft < "$f"
            [[ "$(cat "$GH_STATE/stack_$number" 2>/dev/null)" == "$stack" ]] || continue
            members="$members$number {\"number\":$number,\"state\":\"open\",\"draft\":${draft:-false},\"merged_at\":null,\"head\":{\"ref\":\"${f##*/pr_}\",\"sha\":\"$(printf '0%.0s' {1..40})\"},\"base\":{\"ref\":\"$base\"}}"$'\n'
        done
        prs="$(sort -n <<< "$members" | cut -d' ' -f2- | grep . | paste -sd, - || true)"
        echo "{\"id\":$stack,\"number\":$stack,\"node_id\":\"S_$stack\",\"url\":\"https://api.github.com/repos/$repo/stacks/$stack\",\"base\":{\"ref\":\"main\"},\"open\":true,\"created_at\":\"2026-01-01T00:00:00Z\",\"pull_requests\":[$prs]}" ;;
    "api repos"*)
        # gh api repos/<repo>/pulls/<n> --jq .stack
        number="${2##*/}"
        if [[ -f "$GH_STATE/stack_$number" ]]; then
            echo "{\"number\":$(cat "$GH_STATE/stack_$number"),\"size\":2}"
        else
            echo "null"
        fi ;;
    "api --method")
        # gh api --method POST repos/<repo>/stacks[/<n>/add] --input -
        path="$4"
        repo="${path#repos/}"; repo="${repo%%/stacks*}"
        body="$(cat)"
        echo "STDIN: $body" >> "$GH_LOG"
        if [[ "$path" == */add ]]; then
            stack="${path%/add}"; stack="${stack##*/}"
        else
            stack=7
        fi
        for n in $(echo "$body" | grep -oE '[0-9]+'); do echo "$stack" > "$GH_STATE/stack_$n"; done
        # The Stacks API answers with the API url only, no html_url.
        echo "{\"number\":$stack,\"url\":\"https://api.github.com/repos/$repo/stacks/$stack\",\"base\":{\"ref\":\"main\"},\"open\":true}" ;;
    *)
        echo "gh shim: unexpected arguments: $*" >&2
        exit 1 ;;
esac
SHIM
    chmod +x "$GH_SHIM/gh"
    export GH_LOG GH_STATE
}

# Make origin look like GitHub for `gh --repo` while still pushing to the
# local bare remote.
github_origin() {
    git -C "$WORK" remote set-url origin "https://github.com/owner/repo.git"
    git -C "$WORK" remote set-url --push origin "$TMPROOT/remote.git"
    git -C "$WORK" config loom.remoteType github
}

gl_gh() { PATH="$GH_SHIM:$PATH" gl "$@"; }
gl_gh_capture() { OUT=$(gl_gh "$@" 2>&1) && CODE=$? || CODE=$?; }


# Checkout a branch quietly.
switch_to() { git -C "$WORK" checkout -q "$1"; }

# Write a file in $WORK without committing.
write_file() { echo "$2" > "$WORK/$1"; }

# Install a git hook that always fails.
install_failing_hook() {
    printf '#!/bin/sh\nexit 1\n' | install_hook "$1"
}

# Install a pre-commit hook that acts like a formatter run from the pre-commit
# framework: it strips trailing spaces from staged files, then fails.
install_trailing_space_fixer() {
    install_hook pre-commit <<'HOOK'
#!/bin/sh
for f in $(git diff --cached --name-only); do
  if git show ":$f" | grep -q ' $'; then
    sed 's/ *$//' "$f" > "$f.tmp" && mv "$f.tmp" "$f"
    exit 1
  fi
done
HOOK
}

# Install a git hook whose script is read from stdin. The global config may
# point core.hooksPath elsewhere; aim it back at the repo.
install_hook() {
    mkdir -p "$WORK/.git/hooks"
    git -C "$WORK" config core.hooksPath "$WORK/.git/hooks"
    cat > "$WORK/.git/hooks/$1"
    chmod +x "$WORK/.git/hooks/$1"
}

# Run gl, capturing stdout+stderr into OUT and exit code into CODE.
# Prevents set -e from aborting the script on failure.
# Clears the variables gl_capture_json owns, as it clears OUT: whichever helper
# ran last, a stale read from the other one must not look like this command's.
gl_capture() {
    JSON=""
    STDERR=""
    OUT=$(gl "$@" 2>&1) && CODE=$? || CODE=$?
}

# Run gl in agent mode, capturing stdout into JSON, stderr into STDERR, and the
# exit code into CODE. Agent mode splits the streams: stdout is the JSON status
# object (its last line), stderr the human output; use this to assert which
# stream a line lands on. Stderr is kept rather than dropped, so a failing
# assertion still has the human output that explains it.
gl_capture_json() {
    local err="${TMPROOT:-${TMPDIR:-/tmp}}/agent-stderr.$$"
    # OUT belongs to gl_capture; clearing it keeps a later assertion from
    # reading the previous command's output as if this one had set it.
    OUT=""
    JSON=$(gl "$@" 2>"$err") && CODE=$? || CODE=$?
    STDERR=$(cat "$err")
    rm -f "$err"
}

# The JSON status object: the last line of stdout in agent mode.
json_line() { tail -1 <<< "$JSON"; }

# ── Git query helpers ─────────────────────────────────────────────────────

head_hash()         { git -C "$WORK" rev-parse HEAD; }
head_msg()          { git -C "$WORK" log -1 --pretty=%s; }
msg_at()            { git -C "$WORK" log -1 --skip="$1" --pretty=%s; }  # 0=HEAD, 1=HEAD~1, …
upstream_oid()      { git -C "$WORK" rev-parse "$(git -C "$WORK" rev-parse --abbrev-ref --symbolic-full-name @{u})"; }
branch_oid()        { git -C "$WORK" rev-parse "$1"; }
log_oneline()       { git -C "$WORK" log --oneline; }
head_parent_count()      { git -C "$WORK" log -1         --pretty=%P | wc -w | tr -d ' '; }
parent_count_at()        { git -C "$WORK" log -1 "$1"   --pretty=%P | wc -w | tr -d ' '; }

# Return the short ID for a commit, given its message as shown in gl status:
# the field after the graph prefix (`│●    pop  d072f9a Message`).
# Usage: commit_sid=$(commit_sid_from_status "Commit message")
commit_sid_from_status() {
    gl status | subject="$1" awk '
        ($1 == "●" || $1 == "│●") &&
        $3 ~ /^[0-9a-f]{7,}$/ && index($0, ENVIRON["subject"]) {
            print $2
            exit
        }'
}

# Return the short ID for a branch, given its name as shown in gl status.
# Usage: branch_sid=$(branch_sid_from_status "branch-name")
branch_sid_from_status() { gl status | grep -F "[$1]" | awk '{print $(NF-1)}'; }

# A patch, proof against the user's diff config: `diff.external` replaces it
# wholesale and `color.diff` paints it (both in tests/hostile.gitconfig).
show_patch()        { git -C "$WORK" show --no-ext-diff --no-color "$@"; }
diff_patch()        { git -C "$WORK" diff --no-ext-diff --no-color "$@"; }

# ── Assertions ────────────────────────────────────────────────────────────

assert_contains() {
    local output="$1" needle="$2" label="${3:-}"
    grep -qF -- "$needle" <<< "$output" \
        || fail "${label:+[$label] }expected output to contain '$needle'"
}

assert_not_contains() {
    local output="$1" needle="$2" label="${3:-}"
    ! grep -qF -- "$needle" <<< "$output" \
        || fail "${label:+[$label] }expected output NOT to contain '$needle'"
}

assert_exit_ok() {
    local code="$1" label="${2:-}"
    [[ "$code" -eq 0 ]] || fail "${label:+[$label] }expected exit 0, got $code"
}

assert_exit_fail() {
    local code="$1" label="${2:-}"
    [[ "$code" -ne 0 ]] || fail "${label:+[$label] }expected non-zero exit, got 0"
}

assert_head_msg() {
    local expected="$1" label="${2:-}"
    local actual; actual="$(head_msg)"
    [[ "$actual" == "$expected" ]] \
        || fail "${label:+[$label] }HEAD message: expected '$expected', got '$actual'"
}

assert_msg_at() {
    local steps="$1" expected="$2" label="${3:-}"
    local actual; actual="$(msg_at "$steps")"
    [[ "$actual" == "$expected" ]] \
        || fail "${label:+[$label] }message at ~$steps: expected '$expected', got '$actual'"
}

assert_rebase_in_progress() {
    local label="${1:-}"
    [[ -d "$WORK/.git/rebase-merge" || -d "$WORK/.git/rebase-apply" ]] \
        || fail "${label:+[$label] }a rebase should be in progress"
}

assert_no_rebase_in_progress() {
    local label="${1:-}"
    [[ ! -d "$WORK/.git/rebase-merge" && ! -d "$WORK/.git/rebase-apply" ]] \
        || fail "${label:+[$label] }no rebase should be in progress"
}

assert_merge_in_progress() {
    local label="${1:-}"
    [[ -f "$WORK/.git/MERGE_HEAD" ]] \
        || fail "${label:+[$label] }a merge should be in progress"
}

assert_no_merge_in_progress() {
    local label="${1:-}"
    [[ ! -f "$WORK/.git/MERGE_HEAD" ]] \
        || fail "${label:+[$label] }no merge should be in progress"
}

assert_state_file() {
    local label="${1:-}"
    [[ -f "$WORK/.git/loom/state.json" ]] \
        || fail "${label:+[$label] }state file should exist"
}

assert_no_state_file() {
    local label="${1:-}"
    [[ ! -f "$WORK/.git/loom/state.json" ]] \
        || fail "${label:+[$label] }state file should not exist"
}

assert_branch_exists() {
    local name="$1" label="${2:-}"
    git -C "$WORK" rev-parse --verify "refs/heads/$name" > /dev/null 2>&1 \
        || fail "${label:+[$label] }branch '$name' does not exist"
}

assert_branch_not_exists() {
    local name="$1" label="${2:-}"
    ! git -C "$WORK" rev-parse --verify "refs/heads/$name" > /dev/null 2>&1 \
        || fail "${label:+[$label] }branch '$name' should not exist"
}

assert_file_content() {
    local file="$1" expected="$2" label="${3:-}"
    local actual; actual="$(cat "$WORK/$file")"
    [[ "$actual" == "$expected" ]] \
        || fail "${label:+[$label] }$file: expected '$expected', got '$actual'"
}

assert_commit_not_in_log() {
    local hash="$1" label="${2:-}"
    ! git -C "$WORK" log --pretty=%H | grep -qF "$hash" \
        || fail "${label:+[$label] }commit $hash should have been dropped"
}

assert_eq() {
    local a="$1" b="$2" label="${3:-}"
    [[ "$a" == "$b" ]] || fail "${label:+[$label] }expected '$a' == '$b'"
}

assert_ne() {
    local a="$1" b="$2" label="${3:-}"
    [[ "$a" != "$b" ]] || fail "${label:+[$label] }expected '$a' != '$b'"
}

assert_log_contains() {
    local needle="$1" label="${2:-}"
    assert_contains "$(log_oneline)" "$needle" "$label"
}

assert_log_not_contains() {
    local needle="$1" label="${2:-}"
    assert_not_contains "$(log_oneline)" "$needle" "$label"
}

assert_head_parent_count() {
    local expected="$1" label="${2:-}"
    local actual; actual="$(head_parent_count)"
    [[ "$actual" -eq "$expected" ]] \
        || fail "${label:+[$label] }expected $expected parent(s), got $actual"
}

# ── Pass / fail / describe ────────────────────────────────────────────────

describe() { printf " ${YELLOW}=>${NC} %s\n" "$*"; }

pass() {
    printf "${GREEN}[OK]${NC}  %s\n" "$(basename "$0" .sh)"
    exit 0
}

# Report scenarios the current platform cannot run, without claiming they
# passed. The scenarios that did run still decide the script's exit status.
skipped() {
    printf "${YELLOW}[SKIP]${NC} %s: %s\n" "$(basename "$0" .sh)" "$*"
}

fail() {
    printf "${RED}[NOK]${NC} %s: %s\n" "$(basename "$0" .sh)" "$*"
    exit 1
}
