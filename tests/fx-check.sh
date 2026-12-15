#!/bin/bash
# Runs sway/scripts/fx.sh inside the hidden test session and checks it
# behaves: on plain sway it must exit 0 and print nothing (SwayFX-only
# commands are rejected there); on SwayFX every command must be accepted.
# Also checks sway/config with `sway -C`.
# Usage: tests/fx-check.sh   → prints "ok fx (<compositor>)" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/fx-check.XXXXXX")
trap 'rm -rf "$out"' EXIT

if ! cfg=$(sway -C -c "$repo/sway/config" 2>&1); then
    echo "FAIL: sway -C rejects sway/config:"; echo "$cfg"; exit 1
fi
[ -x "$repo/sway/scripts/fx.sh" ] || { echo "FAIL: sway/scripts/fx.sh missing"; exit 1; }

SHOT_WAIT=1 SHOT_SETUP="FX_STRICT=1 '$repo/sway/scripts/fx.sh' > '$out/stdout' 2>&1; echo \$? > '$out/status'; swaymsg -t get_version -r > '$out/version'" \
    "$here/nested-shot.sh" "$out/shot.png" true > /dev/null 2>&1
status=$(cat "$out/status" 2>/dev/null)
fx=$(sway --version 2>/dev/null | grep -qi swayfx && echo swayfx || echo sway)
if [ "$status" != 0 ] || [ -s "$out/stdout" ]; then
    echo "FAIL: fx.sh on $fx exited '$status' with output:"; cat "$out/stdout"; exit 1
fi
echo "ok fx ($fx)"
