#!/bin/bash
# Checks only Google Meet's pop-out floats: a small Chrome window titled
# "Meet - <meeting>" floats, stays on every workspace and opens at the size
# sway/config gives it, with a border to drag to resize it. A large window
# with that title (a meeting started in a window of its own) and a browser
# window with a Meet tab ("Meet - <meeting> - Google Chrome") stay tiled.
# In the hidden test session, with the config's `desk meet --watch` line
# and stand-in windows that call themselves google-chrome.
# Usage: tests/meet-float-check.sh   → "ok meet float" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/meet-float.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT
cargo build -q --release --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }

# The config's line, its variables ($floating_border_width ...) filled in.
vars=$(sed -nE 's/^set \$([A-Za-z_]+) +([^|&\\]*)$/s|\\$\1\\b|\2|g;/p' "$repo/sway/config")
line=$(grep -E '^exec(_always)? .*desk meet --watch' "$repo/sway/config" | sed -E "$vars")
[[ -n $line ]] || { echo "FAIL: sway/config doesn't start desk meet --watch"; exit 1; }
grep -qE '^for_window .*Meet' "$repo/sway/config" && { echo "FAIL: a for_window rule still floats every Meet window"; exit 1; }
cmd=${line#exec_always }; cmd=${cmd#exec }
cmd=${cmd/\$HOME\/.config\/waybar\/scripts\/desk/$repo/rust/target/release/desk}

cat > "$out/win.py" <<'PY'
import sys, gi
gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk
GLib.set_prgname("google-chrome")   # the app_id Chrome has on Wayland
Gtk.init()
w = Gtk.Window(title=sys.argv[1]); w.set_default_size(int(sys.argv[2]), int(sys.argv[3])); w.present()
GLib.MainLoop().run()
PY

SHOT_WAIT=0.2 SHOT_SETUP="
    $cmd > '$out/meet.log' 2>&1 &
    sleep 0.5
    python3 '$out/win.py' 'Meet - Test meeting - Google Chrome' 1000 900 > /dev/null 2>&1 &
    sleep 1.5
    python3 '$out/win.py' 'Meet - Big meeting' 1100 750 > /dev/null 2>&1 &
    sleep 1.5
    python3 '$out/win.py' 'Meet - Test meeting' 300 420 > /dev/null 2>&1 &
    sleep 2.5
    swaymsg -t get_tree > '$out/tree.json'
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

state() {  # $1: title → "floating sticky pixel WxH" / "tiled ..."
    jq -r --arg t "$1" '.. | objects | select(.name? == $t and .app_id? == "google-chrome")
        | (if .type == "floating_con" then "floating" else "tiled" end) + " " + (if .sticky then "sticky" else "-" end)
          + " " + .border + " " + (.rect.width | tostring) + "x" + (.rect.height | tostring)' \
        "$out/tree.json" 2>/dev/null
}
fail=0
pop=$(state 'Meet - Test meeting')
big=$(state 'Meet - Big meeting')
tab=$(state 'Meet - Test meeting - Google Chrome')
# Opens at the size the config sets: 350x513 with its 1px border (348x511 inside).
[[ $pop == "floating sticky pixel 350x513" ]] || { echo "FAIL: the pop-out is '${pop:-missing}'"; fail=1; }
[[ $big == tiled* ]] || { echo "FAIL: a large meeting window is '${big:-missing}'"; fail=1; }
[[ $tab == tiled* ]] || { echo "FAIL: a browser window with a Meet tab is '${tab:-missing}'"; fail=1; }
(( fail )) && { cat "$out/meet.log"; exit 1; }
echo "ok meet float"
