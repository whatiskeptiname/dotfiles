#!/bin/bash
# Checks the music cell's tooltip: the full "artist - title" (the cell shows
# only 12 characters of it) and what a click does, as JSON from
# waybar/scripts/mpris-now.sh (fake playerctl).
# Usage: tests/mpris-tooltip-check.sh   → "ok mpris tooltip" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
d=$(mktemp -d "${TMPDIR:-/tmp}/mpris-tip.XXXXXX")
trap 'rm -rf "$d"' EXIT
printf '#!/bin/bash\ncase "$1" in status) echo Playing;; metadata) echo "Some Artist - A & B, a long title";; esac\n' > "$d/playerctl"
chmod +x "$d/playerctl"
line=$(PATH="$d:$PATH" timeout 1 "$repo/waybar/scripts/mpris-now.sh" | head -1)
tip=$(jq -r .tooltip <<< "$line" 2>/dev/null)
want=$'Some Artist - A &amp; B, a long title\nClick: play / pause'
if [ "$tip" != "$want" ]; then
    echo "FAIL: tooltip is '$tip' (line: $line)"; exit 1
fi
text=$(jq -r .text <<< "$line")
[ "${#text}" -eq 14 ] || { echo "FAIL: text '$text' is ${#text} characters, not 14"; exit 1; }
echo "ok mpris tooltip"
