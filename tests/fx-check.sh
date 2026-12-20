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

# Once per bar edge: the shadows fall away from the bar (light from where
# apps are launched), so the offset flips with it. FX_LOG records what was sent.
setup=""
for edge in top bottom; do
    setup+="FX_STRICT=1 FX_LOG='$out/$edge.log' '$repo/sway/scripts/fx.sh' $edge > '$out/$edge.stdout' 2>&1; echo \$? > '$out/$edge.status'; "
done
SHOT_WAIT=1 SHOT_SETUP="$setup" "$here/nested-shot.sh" "$out/shot.png" true > /dev/null 2>&1
fx=$(sway --version 2>/dev/null | grep -qi swayfx && echo swayfx || echo sway)
for edge in top bottom; do
    status=$(cat "$out/$edge.status" 2>/dev/null)
    if [ "$status" != 0 ] || [ -s "$out/$edge.stdout" ]; then
        echo "FAIL: fx.sh $edge on $fx exited '$status' with output:"; cat "$out/$edge.stdout"; exit 1
    fi
done
if [ "$fx" = swayfx ]; then
    grep -qsx "shadow_offset 0 2" "$out/top.log" || { echo "FAIL: bar on top: shadows don't fall downward"; exit 1; }
    grep -qsx "shadow_offset 0 -2" "$out/bottom.log" || { echo "FAIL: bar at the bottom: shadows don't fall upward"; exit 1; }
    # Window animations off: SwayFX 0.6 then leaves windows undrawn after a
    # switch away from a fullscreen one (tests/fullscreen-switch-check.sh).
    ms=$(sed -n 's/^animation_duration_ms \([0-9]*\)$/\1/p' "$out/top.log" 2>/dev/null)
    [[ $ms == 0 ]] || { echo "FAIL: window animations '${ms:-not set}' (want 0: off)"; exit 1; }
fi
echo "ok fx ($fx)"
