#!/bin/bash
# Checks Mod+Shift+p toggles the display settings window (desk-ui
# displays): started again
# while it's open, it closes. In the hidden test session (its own sway and
# D-Bus, so the second start finds the first, as it does live).
# Usage: tests/displays-toggle-check.sh   → "ok displays toggle" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/displays-toggle.XXXXXX")
trap 'rm -rf "$out"' EXIT
cargo build -q --release --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
mkdir "$out/home"
count='swaymsg -t get_tree | jq "[.. | objects | select(.app_id? == \"dotfiles.Displays\")] | length"'
setup="
    export HOME='$out/home'
    '$repo/rust/target/release/desk-ui' displays > '$out/first.log' 2>&1 &
    sleep 4; ($count) > '$out/open'
    '$repo/rust/target/release/desk-ui' displays > '$out/second.log' 2>&1
    sleep 1.5; ($count) > '$out/after'
"
SHOT_WAIT=1 SHOT_SETUP="$setup" "$here/nested-shot.sh" "$out/shot.png" true > /dev/null 2>&1
[ "$(cat "$out/open" 2>/dev/null)" = 1 ] || { echo "FAIL: the window didn't open"; cat "$out/first.log"; exit 1; }
[ "$(cat "$out/after" 2>/dev/null)" = 0 ] || { echo "FAIL: starting it again left $(cat "$out/after") window(s) open"; exit 1; }
echo "ok displays toggle"
