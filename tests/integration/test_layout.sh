#!/usr/bin/env bash
# Integration tests for: the --layout flag of loom tui and loom gui
set -euo pipefail
source "$(dirname "$0")/helpers.sh"

setup_repo_with_remote

# clap rejects these before any terminal is set up.
assert_usage_error() {
    local label="$1"
    shift
    gl_capture "$@"
    assert_eq "$CODE" "2" "${label}_exit"
    assert_contains "$OUT" "error:" "${label}_error"
    assert_not_contains "$OUT" $'\033[?1049h' "${label}_no_alt_screen"
    assert_not_contains "$OUT" $'\033[?1000h' "${label}_no_mouse_capture"
}

describe "tui: a missing, invalid or repeated --layout exits 2"
assert_usage_error "missing" tui --layout
assert_usage_error "invalid" tui --layout bad
assert_usage_error "invalid_eq" tui --layout=bad
assert_usage_error "case" tui --layout Stacked
assert_usage_error "repeated" tui --layout stacked --layout stacked
assert_usage_error "repeated_mixed" tui --layout stacked --layout=side-by-side

describe "tui: --layout is checked before the agent-mode refusal"
assert_usage_error "agent_invalid" tui --layout bad --agent
assert_usage_error "agent_missing" tui --layout --agent

describe "tui: a valid --layout is still refused in agent mode"
for value in stacked side-by-side; do
    gl_capture tui --layout "$value" --agent
    assert_eq "$CODE" "1" "agent_${value}_exit"
    assert_contains "$OUT" "the TUI is interactive" "agent_${value}_msg"
    gl_capture tui --layout="$value" --agent
    assert_eq "$CODE" "1" "agent_${value}_eq_exit"
done

describe "gui: a missing, invalid or repeated --layout exits 2, before any window"
assert_usage_error "gui_missing" gui --layout
assert_usage_error "gui_invalid" gui --layout bad
assert_usage_error "gui_invalid_eq" gui --layout=bad
assert_usage_error "gui_repeated" gui --layout stacked --layout stacked
assert_usage_error "gui_agent_invalid" gui --layout bad --agent

pass
