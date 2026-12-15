#!/bin/bash
# Checks that a cell keeps its size when its value changes width (9 → 100),
# in the hidden test session with the bar's real stylesheet. A pill with a
# CPU cell (fed from a file through waybar/scripts/fig.sh, the padding the
# real cells use) followed by the disk cell is shot twice, once per value.
# If the cell keeps its size only the digits differ between the shots; if
# it grows, the disk cell and the pill's edge move too.
# Usage: tests/fixed-width-check.sh   → "ok fixed width (<n>px changed)" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/fixed-width.XXXXXX")
trap 'rm -rf "$out"' EXIT

BURN_IN_POSITION=top "$here/dry-run.sh" "$out/dry" > /dev/null
cat > "$out/bar.json" <<EOF
{
  "layer": "top", "position": "top", "height": 46, "spacing": 8,
  "margin-left": 10, "margin-right": 10,
  "modules-left": ["group/pill-system"],
  "group/pill-system": { "orientation": "horizontal", "modules": ["custom/cpu", "disk"] },
  "custom/cpu": {
    "exec": "bash -c '. $repo/waybar/scripts/fig.sh; echo \"\$(fig_pad \$(cat $out/value) 3)%\"'",
    "format": "<span color='#ffffff'>C</span> {}", "interval": 1
  },
  "disk": { "format": "D {free}", "path": "/", "interval": 30 }
}
EOF
shot() {
    echo "$1" > "$out/value"
    SHOT_WAIT=4 "$here/nested-shot.sh" "$out/$1.png" waybar -c "$out/bar.json" -s "$out/dry/waybar-runtime.css" > /dev/null 2>&1
    magick "$out/$1.png" -crop 1280x70+0+0 +repage "$out/$1-bar.png"
}
shot 9
shot 100
# Width of the area that differs between the two shots.
changed=$(magick "$out/9-bar.png" "$out/100-bar.png" -compose difference -composite \
          -threshold 8% -trim -format '%w' info: 2>/dev/null)
# Some change is required (the digits), or the cell didn't render at all.
if [ -z "$changed" ] || [ "$changed" -lt 10 ]; then
    echo "FAIL: the value didn't show (only ${changed:-0}px changed); is waybar/scripts/fig.sh there?"
    exit 1
fi
if [ "$changed" -gt 60 ]; then
    echo "FAIL: going from 9 to 100 changed ${changed}px of the bar (cell resized, neighbours moved)"
    exit 1
fi
echo "ok fixed width (${changed}px changed)"
