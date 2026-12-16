#!/bin/bash
# Checks bar tooltips wait about a second. GTK 3 shows a tooltip after a
# fixed 0.5 s (at once, moving from one cell to the next), which no setting
# changes, so the bar's CSS keeps it invisible for another 0.5 s. In the
# hidden test session, with a virtual pointer (tests/vpointer.py) resting
# on a cell, the tooltip must show at least 0.4 s later with the bar's CSS
# than with that rule switched off (the session draws slower than a
# real screen, so it's timed against GTK's own delay, not the clock), and
# it must show. Twice, with the pointer away in between, as a hold that
# works only the first time would be no good.
# Usage: tests/tooltip-delay-check.sh   → "ok tooltip delay" or FAIL
# (TOOLTIP_TIMES=1 also prints the measured times: ms after the hover)
set -u
here=$(cd "$(dirname "$0")" && pwd)
out=$(mktemp -d "${TMPDIR:-/tmp}/tooltip-delay.XXXXXX")
trap 'rm -rf "$out"' EXIT
BURN_IN_POSITION=top "$here/dry-run.sh" "$out/bar" > /dev/null || { echo "FAIL: dry run"; exit 1; }
cp "$out/bar/waybar-runtime.css" "$out/held.css"
# One cell with a tooltip that never changes: any cell updating its tooltip
# (the clock does every second) restarts GTK's wait for the whole bar.
cat > "$out/bar.jsonc" <<'JSON'
{ "layer": "top", "position": "top", "height": 46, "modules-left": ["custom/tip"],
  "custom/tip": { "exec": "echo '{\"text\": \"tooltip test cell\", \"tooltip\": \"A tooltip\"}'",
                  "return-type": "json", "interval": "once", "tooltip": true } }
JSON
{ cat "$out/held.css"; echo 'tooltip { animation: none; }'; } > "$out/plain.css"

# Prints, for each of the two hovers, ms from the pointer arriving on the
# cell to the first frame with anything under it (or "none").
shown_at() {
    local css=$1 shots=$out/shots
    rm -rf "$shots"; mkdir "$shots"
    SHOT_WAIT=0.2 SHOT_SETUP="
        waybar -c '$out/bar.jsonc' -s '$css' > /dev/null 2>&1 &
        '$here/vpointer.py' move 853 600 wait 4 move 60 18 wait 4 move 853 600 wait 2 move 60 18 wait 4 &
        t0=\$(date +%s%N); now() { echo \$(( (\$(date +%s%N) - t0) / 1000000 )); }
        sleep 3
        while (( \$(now) < 7500 )); do grim -g '20,50 400x120' -t ppm \"$shots/a_\$(( \$(now) - 4000 )).ppm\"; done
        while (( \$(now) < 9500 )); do sleep 0.1; done
        while (( \$(now) < 13500 )); do grim -g '20,50 400x120' -t ppm \"$shots/b_\$(( \$(now) - 10000 )).ppm\"; done
    " "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1
    local round first f
    for round in a b; do
        first=$(ls "$shots" | sed -n "s/^${round}_\(-[0-9]*\)\.ppm$/\1/p" | sort -n | head -1)
        [[ -n $first ]] || { echo none; continue; }
        for f in $(ls "$shots" | sed -n "s/^${round}_\(-\{0,1\}[0-9]*\)\.ppm$/\1/p" | sort -n); do
            (( f > 0 )) || continue
            if [[ $(magick "$shots/${round}_$first.ppm" "$shots/${round}_$f.ppm" -compose difference -composite \
                    -threshold 3% -format '%[fx:mean>0.002]' info: 2>/dev/null) == 1 ]]; then
                echo "$f"; continue 2
            fi
        done
        echo none
    done
}

read -r -d '' plain_a plain_b <<< "$(shown_at "$out/plain.css")"
read -r -d '' held_a held_b <<< "$(shown_at "$out/held.css")"
[[ -n ${TOOLTIP_TIMES:-} ]] && echo "plain $plain_a $plain_b · held $held_a $held_b"
for round in a b; do
    p=plain_$round h=held_$round
    if [[ ${!p} == none ]]; then echo "FAIL: round $round: no tooltip at all, even without the hold"; exit 1; fi
    if [[ ${!h} == none ]]; then echo "FAIL: round $round: the tooltip never shows"; exit 1; fi
    if (( ${!h} - ${!p} < 400 )); then
        echo "FAIL: round $round: tooltip at ${!h} ms, without the hold at ${!p} ms (want 400+ ms later)"; exit 1
    fi
done
echo "ok tooltip delay"
