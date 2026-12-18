#!/bin/bash
# Checks the sound menu opens centred under the pointer (as under the icon
# you click), in the hidden test session with a virtual pointer
# (tests/vpointer.py): the pointer rests at x, the menu is opened the way a
# click on the bar opens it, and the menu's centre in the screenshot must
# be at x. Then near the right edge, where it must stay on screen.
# Usage: tests/menu-place-check.sh   → "ok menu placement" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/menu-place.XXXXXX")
trap 'rm -rf "$out"' EXIT
cp /tmp/waybar-runtime.css "$out/bar.css" 2>/dev/null || : > "$out/bar.css"   # the menu writes its hold rule here
SCALE=1.5   # nested.cfg's output scale: screenshot pixels per logical pixel

place() {  # $1: pointer x (logical) → prints the menu's centre x (logical) and its edges
    local x=$1
    WAYBAR_RUNTIME_CSS="$out/bar.css" SHOT_WAIT=1.5 SHOT_SETUP="
        '$repo/rust/target/release/desk-ui' menu --daemon > '$out/menu.log' 2>&1 &
        '$here/vpointer.py' move $x 20 wait 6 &
        sleep 2.5; grim '$out/before.png'
        '$repo/rust/target/release/desk' menu out
    " "$here/nested-shot.sh" "$out/after.png" true > /dev/null 2>&1
    magick "$out/before.png" "$out/after.png" -compose difference -composite -threshold 3% \
        -trim -format '%w %X' info: 2>/dev/null | awk -v s=$SCALE '{x = $2 + 0; printf "%d %d %d\n", (x + $1 / 2) / s, x / s, (x + $1) / s}'
}

read -r centre left right <<< "$(place 700)"
if [ -z "$centre" ] || (( centre < 695 || centre > 705 )); then
    echo "FAIL: pointer at 700, menu centred at '${centre:-nothing}'"; cat "$out/menu.log"; exit 1
fi
read -r centre left right <<< "$(place 1700)"
if [ -z "$right" ] || (( right > 1707 - 8 || right < 1707 - 14 )); then
    echo "FAIL: pointer at the right edge, menu ends at '${right:-nothing}' (want ~10px in from 1707)"; exit 1
fi
echo "ok menu placement"
