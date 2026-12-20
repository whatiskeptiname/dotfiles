#!/bin/bash
# A window on another workspace must show when you switch to it while a
# fullscreen window (a fullscreen video) is on this one. SwayFX 0.6 leaves
# it undrawn, showing only the wallpaper, whenever its window animations
# are on (any animation_duration_ms above 0), and it stays undrawn. So this
# runs sway/scripts/fx.sh as the session does, in the hidden test session:
# a green window on workspace 2, a red one fullscreen on workspace 1 (asked
# for by the app, as Chrome does), then switches back and forth.
# Usage: tests/fullscreen-switch-check.sh → "ok ..." or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/fullscreen-switch.XXXXXX")
trap 'rm -rf "${out:?}"' EXIT
command -v kitty > /dev/null || { echo "ok fullscreen-switch (skipped: no kitty)"; exit 0; }

cat > "$out/setup.sh" <<'EOF'
cd "$OUT" || exit 1
bash "$REPO/sway/scripts/fx.sh" top
wait_for() {
    for _ in $(seq 100); do swaymsg -t get_tree | grep -q "\"app_id\": \"$1\"" && return 0; sleep 0.1; done
    echo "no $1 window" > error
}
swaymsg -q workspace 2
kitty --class green -o background=#00ff00 -o foreground=#00ff00 > /dev/null 2>&1 &
wait_for green
swaymsg -q workspace 1
kitty --class red --start-as=fullscreen -o background=#ff0000 -o foreground=#ff0000 > /dev/null 2>&1 &
wait_for red
sleep 1
for i in 1 2 3; do
    swaymsg -q workspace 2; sleep 0.6; grim "ws2-$i.png"
    swaymsg -q workspace 1; sleep 0.6; grim "ws1-$i.png"
done
EOF
SHOT_WAIT=1 SHOT_SETUP="OUT='$out' REPO='$repo'; . '$out/setup.sh'" \
    "$here/nested-shot.sh" "$out/last.png" true > /dev/null 2>&1
[ -s "$out/error" ] && { echo "FAIL: $(cat "$out/error")"; exit 1; }

# The share of the screen in a colour, in percent.
share() { magick "$1" -resize 160x100! -fuzz 20% -fill white -opaque "$2" -fill black +opaque white \
              -format '%[fx:int(mean*100)]' info: 2>/dev/null; }
for i in 1 2 3; do
    [ -s "$out/ws2-$i.png" ] || { echo "FAIL: no screenshot $i"; exit 1; }
    green=$(share "$out/ws2-$i.png" '#00ff00'); red=$(share "$out/ws1-$i.png" '#ff0000')
    (( ${red:-0} >= 80 )) || { echo "FAIL: switch $i: the fullscreen window isn't shown on workspace 1 (${red:-?}% of the screen)"; exit 1; }
    (( ${green:-0} >= 50 )) || { echo "FAIL: switch $i: workspace 2's window isn't drawn beside a fullscreen one (${green:-?}% of the screen; the wallpaper shows)"; exit 1; }
done
echo "ok fullscreen-switch (3 switches)"
