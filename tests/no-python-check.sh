#!/bin/bash
# Checks the desktop runs without Python: no Python program among the
# files it deploys or runs (sway, waybar, swaync, swayosd, rofi,
# activitywatch, claude), and nothing there that starts python. The tests,
# the benchmark and rust/ don't count: they aren't part of the running
# desktop. Lists what's left, so it doubles as the Rust migration's
# progress meter.
# Usage: tests/no-python-check.sh   → "ok no python" or FAIL with the list
set -u
repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo" || exit 1
dirs=(sway waybar swaync swayosd rofi activitywatch claude system)
left=()
while IFS= read -r f; do
    [[ -f $f && ! -L $f ]] || continue
    if [[ $f == *.py ]] || head -1 "$f" | grep -q python; then
        left+=("program  $f ($(wc -l < "$f") lines)")
    fi
done < <(git ls-files "${dirs[@]}")
while IFS= read -r hit; do
    left+=("starts   $hit")
done < <(git ls-files -z "${dirs[@]}" | xargs -0 grep -n -E '(^|[^.[:alnum:]_])(python3?|uv run)([^[:alnum:]_]|$)|[[:alnum:]_-]+\.py([^[:alnum:]_]|$)' 2>/dev/null \
    | grep -v -E '^[^:]+\.(py|css):' | grep -v -E '^[^:]+:[0-9]+:[[:space:]]*(#|//|/\*|\*)' | cut -c1-110)
if (( ${#left[@]} )); then
    echo "FAIL: the desktop still needs Python in ${#left[@]} places:"
    printf '  %s\n' "${left[@]}"
    exit 1
fi
echo "ok no python"
