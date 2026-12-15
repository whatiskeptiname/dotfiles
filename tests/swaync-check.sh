#!/bin/bash
# Checks the notification daemon gets this boot's style however it starts,
# in the hidden test session (its own D-Bus, nothing on the live screen):
#   1. a swaync started bare, as D-Bus starts it when something asks for
#      notifications first, loads the generated stylesheet
#      (~/.config/swaync/style.css -> /tmp/swaync-runtime.css);
#   2. sway/scripts/swaync-start.sh with one running reloads its CSS and
#      doesn't start a second;
#   3. swaync-start.sh with none running starts one.
# Usage: tests/swaync-check.sh   → "ok swaync" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/swaync-check.XXXXXX")
trap 'rm -rf "$out"' EXIT

link=$(readlink -f "$HOME/.config/swaync/style.css" 2>/dev/null)
if [ "$link" != /tmp/swaync-runtime.css ]; then
    echo "FAIL: ~/.config/swaync/style.css should link to /tmp/swaync-runtime.css (is: ${link:-missing})"
    exit 1
fi
[ -x "$repo/sway/scripts/swaync-start.sh" ] || { echo "FAIL: sway/scripts/swaync-start.sh missing"; exit 1; }

# swaync processes of the hidden session only (the live one is left alone).
count='n=0; for p in /proc/[0-9]*; do [ "$(cat $p/comm 2>/dev/null)" = swaync ] && { tr "\0" "\n" < $p/environ 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR" && n=$((n+1)); }; done; echo $n'
setup="
    swaync > '$out/bare.log' 2>&1 &
    sleep 2
    '$repo/sway/scripts/swaync-start.sh' > '$out/start1.log' 2>&1
    sleep 1; ($count) > '$out/after-running'
    for p in /proc/[0-9]*; do [ \"\$(cat \$p/comm 2>/dev/null)\" = swaync ] && tr '\0' '\n' < \$p/environ 2>/dev/null | grep -qx \"XDG_RUNTIME_DIR=\$XDG_RUNTIME_DIR\" && kill \${p#/proc/}; done
    sleep 1
    '$repo/sway/scripts/swaync-start.sh' > '$out/start2.log' 2>&1
    sleep 2; ($count) > '$out/after-none'
"
SHOT_WAIT=1 SHOT_SETUP="$setup" "$here/nested-shot.sh" "$out/shot.png" true > /dev/null 2>&1

grep -q "Loading CSS: \"$HOME/.config/swaync/style.css\"" "$out/bare.log" \
    || { echo "FAIL: a bare swaync didn't load ~/.config/swaync/style.css:"; grep -i css "$out/bare.log"; exit 1; }
[ "$(cat "$out/after-running" 2>/dev/null)" = 1 ] \
    || { echo "FAIL: with swaync running, swaync-start.sh left $(cat "$out/after-running") instances"; cat "$out/start1.log"; exit 1; }
[ "$(cat "$out/after-none" 2>/dev/null)" = 1 ] \
    || { echo "FAIL: with none running, swaync-start.sh left $(cat "$out/after-none") instances"; cat "$out/start2.log"; exit 1; }
echo "ok swaync"
