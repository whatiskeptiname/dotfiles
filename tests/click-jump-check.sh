#!/bin/bash
# Checks a left click makes the volume, mic, brightness and notification
# cells jump (click.sh's click-jump), also when the click opens a menu that
# holds the cell lifted. In the hidden test session: waybar with only the
# controls pill, on a test copy of the stylesheet (WAYBAR_RUNTIME_CSS), and
# the menu program running. Each click runs the cell's action as waybar
# would; the bar is grabbed every ~15 ms, and frames in the first 0.4 s
# that differ from where the cell settles mean it moved.
# Usage: tests/click-jump-check.sh   → "ok click jump" or FAIL
# (CLICK_FRAMES=1 also prints the moving-frame count per cell)
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
scripts=$repo/waybar/scripts
out=$(mktemp -d "${TMPDIR:-/tmp}/click-jump.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT
BURN_IN_POSITION=top "$here/dry-run.sh" "$out/bar" > /dev/null || { echo "FAIL: dry run"; exit 1; }
sed -E 's/^( *"modules-left": ).*/\1["group\/pill-controls"],/; s/^( *"modules-(center|right)": ).*/\1[],/' \
    "$out/bar/waybar-runtime.jsonc" > "$out/bar.jsonc"
cp "$out/bar/waybar-runtime.css" "$out/live.css"

# name | cell id | action (as in config.jsonc)
cases="control|pulseaudio|true
volume|pulseaudio|$scripts/desk menu out
mic|custom-mic|$scripts/desk menu in
brightness|backlight|$scripts/desk menu light
notifications|custom-notification|true"

export WAYBAR_RUNTIME_CSS=$out/live.css
WAYBAR_RUNTIME_CSS=$out/live.css SHOT_WAIT=0.2 SHOT_SETUP="
    waybar -c '$out/bar.jsonc' -s '$out/live.css' > '$out/waybar.log' 2>&1 &
    '$repo/rust/target/release/desk-ui' menu --daemon > /dev/null 2>&1 &
    swaync > /dev/null 2>&1 &   # the notification cell shows only with it
    sleep 4
    while IFS='|' read -r name cell action; do
        mkdir '$out/'\$name
        t0=\$(date +%s%N)
        '$scripts/click.sh' \$cell \$action &   # waybar doesn't wait for it either
        while (( (\$(date +%s%N) - t0) / 1000000 < 1300 )); do
            grim -g '0,0 700x46' -t ppm '$out/'\$name/\$(( (\$(date +%s%N) - t0) / 1000000 )).ppm
        done
        case \$action in *'desk menu'*) \$action; sleep 0.8 ;; esac   # close the menu again
        sleep 0.7
    done <<< \"$cases\"
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

fail=
while IFS='|' read -r name _; do
    frames=$(ls "$out/$name" 2>/dev/null | sed 's/\.ppm$//' | sort -n)
    last=$(tail -1 <<< "$frames")
    [[ -n $last ]] || { echo "FAIL: $name: no frames"; fail=1; continue; }
    moving=0
    for f in $frames; do
        (( f >= 30 && f <= 400 )) || continue
        d=$(magick "$out/$name/$last.ppm" "$out/$name/$f.ppm" -compose difference -composite \
            -threshold 4% -format '%[fx:mean*w*h]' info: 2>/dev/null)
        (( ${d%.*} > 20 )) && moving=$((moving + 1))
    done
    [[ -n ${CLICK_FRAMES:-} ]] && echo "$name: $moving moving frames"
    (( moving >= 3 )) || { echo "FAIL: $name: the cell doesn't jump ($moving moving frames)"; fail=1; }
done <<< "$cases"
[[ -z $fail ]] && echo "ok click jump"
[[ -z $fail ]]
