#!/bin/bash
# Checks floating windows get a 1px border, thinner than tiled ones (the
# focused one's is drawn in the accent; a thick line looks heavy around a
# small floating window), and that floating a window and tiling it again
# with Mod+Shift+space sets the right one each way. In the hidden test
# session, with sway/config's border settings (its variables filled in) and
# a stand-in window that's tiled, then floated and tiled again with what
# Mod+Shift+space runs.
# Usage: tests/floating-border-check.sh   → "ok floating border" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/floating-border.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT

vars=$(sed -nE 's/^set \$([A-Za-z_]+) +([^|&\\]*)$/s|\\$\1\\b|\2|g;/p' "$repo/sway/config")
grep -E '^default_(floating_)?border ' "$repo/sway/config" | sed -E "$vars" > "$out/rules"
# What Mod+Shift+space runs.
toggle=$(sed -nE 's/^ *bindsym \$mod\+Shift\+space (.*)$/\1/p' "$repo/sway/config" | sed -E "$vars")
[[ -n $toggle ]] || { echo "FAIL: no Mod+Shift+space binding"; exit 1; }
printf '%s\n' "$toggle" > "$out/toggle"
cat > "$out/win.py" <<'EOF'
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk
GLib.set_prgname("test.border")
Gtk.init()
Gtk.Window(title="border test").present()
GLib.MainLoop().run()
EOF

width() { echo "swaymsg -t get_tree | jq -r '.. | objects | select(.app_id? == \"test.border\") | .current_border_width' >> '$out/widths'"; }
SHOT_WAIT=0.2 SHOT_SETUP="
    while read -r rule; do swaymsg -- \"\$rule\" > /dev/null; done < '$out/rules'
    python3 '$out/win.py' > /dev/null 2>&1 &
    sleep 2.5; $(width)
    swaymsg '[app_id=test.border] focus' > /dev/null
    swaymsg -- \"\$(cat '$out/toggle')\" > /dev/null; sleep 0.5; $(width)
    swaymsg -- \"\$(cat '$out/toggle')\" > /dev/null; sleep 0.5; $(width)
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

{ read -r tiled; read -r floating; read -r back; } < "$out/widths"
[[ -n ${tiled:-} && -n ${floating:-} ]] || { echo "FAIL: no window: $(cat "$out/widths")"; exit 1; }
(( floating == 1 )) || { echo "FAIL: floating border ${floating}px (want 1)"; exit 1; }
(( tiled == 2 )) || { echo "FAIL: tiled border ${tiled}px (want 2)"; exit 1; }
(( ${back:-99} == tiled )) || { echo "FAIL: tiled again, border ${back:-?}px (want ${tiled}px back)"; exit 1; }
echo "ok floating border"
