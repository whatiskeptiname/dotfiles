#!/bin/bash
# Checks sway/config floats Google Meet's meeting window (a Chrome window
# titled "Meet - <meeting>"), keeps it on every workspace and gives it a
# border to drag to resize it, while a
# browser window with a Meet tab ("Meet - <meeting> - Google Chrome")
# stays tiled. In the hidden test session, with the config's for_window
# rules and two stand-in windows that call themselves google-chrome.
# Usage: tests/meet-float-check.sh   → "ok meet float" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/meet-float.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT

# Each rule's commands quoted: sent through swaymsg, sway would otherwise
# split "floating enable, sticky enable" at the comma (in the config file
# the whole line belongs to the rule).
# The config's variables ($border_width ...) filled in, as the hidden
# session doesn't have them.
vars=$(sed -nE 's/^set \$([A-Za-z_]+) +([^|&\\]*)$/s|\\$\1\\b|\2|g;/p' "$repo/sway/config")
grep '^for_window' "$repo/sway/config" | sed -E "$vars" | sed -E 's/^(for_window \[.*\]) (.*)$/\1 "\2"/' > "$out/rules"
cat > "$out/win.py" <<'EOF'
import sys, gi
gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk
GLib.set_prgname("google-chrome")   # the app_id Chrome has on Wayland
Gtk.init()
w = Gtk.Window(title=sys.argv[1]); w.present()
GLib.MainLoop().run()
EOF

SHOT_WAIT=0.2 SHOT_SETUP="
    while read -r rule; do swaymsg -- \"\$rule\" > /dev/null; done < '$out/rules'
    python3 '$out/win.py' 'Meet - Test meeting - Google Chrome' > /dev/null 2>&1 &
    sleep 1.5
    python3 '$out/win.py' 'Meet - Test meeting' > /dev/null 2>&1 &
    sleep 2.5
    swaymsg -t get_tree > '$out/tree.json'
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

state() {  # $1: title → "floating sticky" / "tiled ..."
    jq -r --arg t "$1" '.. | objects | select(.name? == $t and .app_id? == "google-chrome")
        | (if .type == "floating_con" then "floating" else "tiled" end) + " " + (if .sticky then "sticky" else "-" end)
          + " " + .border + " " + (.rect.width | tostring) + "x" + (.rect.height | tostring)' \
        "$out/tree.json" 2>/dev/null
}
meet=$(state 'Meet - Test meeting')
tab=$(state 'Meet - Test meeting - Google Chrome')
# A border of sway's own (pixel): Chrome gives this window no edges to drag.
# Opens at the size set in the rule: 350x513 with its 1px border (348x511 inside).
[[ $meet == "floating sticky pixel 350x513" ]] || { echo "FAIL: meeting window is '${meet:-missing}'"; exit 1; }
[[ $tab == tiled* ]] || { echo "FAIL: browser window with a Meet tab is '${tab:-missing}'"; exit 1; }
# The stand-in draws no frame of its own, so it gets a sway border anyway;
# Chrome draws its own, which only the rule's "border pixel" replaces.
grep -E '^for_window \[app_id="google-chrome" title="\^Meet - ' "$repo/sway/config" | grep -q 'border pixel' \
    || { echo "FAIL: the Meet rule doesn't give the window a border of sway's to drag"; exit 1; }
echo "ok meet float"
