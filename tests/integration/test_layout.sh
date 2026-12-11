#!/usr/bin/env bash
# Integration tests for: the --layout flag of loom tui and loom gui
set -euo pipefail
source "$(dirname "$0")/helpers.sh"

# clap rejects these before any terminal is set up.
assert_usage_error() {
    local label="$1"
    shift
    gl_capture "$@"
    assert_exit_fail "$CODE" "${label}_fail"
    assert_eq "$CODE" "2" "${label}_exit"
    assert_contains "$OUT" "error:" "${label}_error"
    assert_not_contains "$OUT" $'\033[?1049h' "${label}_no_alt_screen"
    assert_not_contains "$OUT" $'\033[?1000h' "${label}_no_mouse_capture"
}

# ── PRECONDITIONS ─────────────────────────────────────────────────────────────

describe "precond: tui refuses agent mode, even with a valid --layout"
setup_repo_with_remote
for value in stacked side-by-side; do
    label="${value//-/_}"
    gl_capture tui --layout "$value" --agent
    assert_exit_fail "$CODE" "agent_${label}_fail"
    assert_eq "$CODE" "1" "agent_${label}_exit"
    assert_contains "$OUT" "the TUI is interactive" "agent_${label}_msg"
    gl_capture tui --layout="$value" --agent
    assert_exit_fail "$CODE" "agent_${label}_eq_fail"
    assert_eq "$CODE" "1" "agent_${label}_eq_exit"
done

# ── --LAYOUT ──────────────────────────────────────────────────────────────────

describe "tui: a missing, invalid or repeated --layout exits 2"
setup_repo_with_remote
assert_usage_error "missing" tui --layout
assert_usage_error "invalid" tui --layout bad
assert_usage_error "invalid_eq" tui --layout=bad
assert_usage_error "case" tui --layout Stacked
assert_usage_error "repeated" tui --layout stacked --layout stacked
assert_usage_error "repeated_mixed" tui --layout stacked --layout=side-by-side

describe "tui: --layout is checked before the agent-mode refusal"
setup_repo_with_remote
assert_usage_error "agent_invalid" tui --layout bad --agent
assert_usage_error "agent_missing" tui --layout --agent

describe "gui: a missing, invalid or repeated --layout exits 2, before any window"
setup_repo_with_remote
assert_usage_error "gui_missing" gui --layout
assert_usage_error "gui_invalid" gui --layout bad
assert_usage_error "gui_invalid_eq" gui --layout=bad
assert_usage_error "gui_repeated" gui --layout stacked --layout stacked
assert_usage_error "gui_agent_invalid" gui --layout bad --agent

pass
