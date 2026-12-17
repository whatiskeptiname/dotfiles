#!/bin/bash
# Checks a click on a script cell shows its result at once. The clock and
# the GPU cell keep running and watch their state file for a click. (When
# they ran on a timer, waybar didn't update them until the click command had
# exited, so a click.sh that lingered for its animation held the clock's
# date/time swap back by over half a second.)
# In the hidden test session (its own runtime dir, so its own pomodoro
# state): the bar, a virtual pointer clicking the clock, the bar grabbed
# every frame; the clock must turn into the long date within 250 ms of
# waybar starting the click command.
# Usage: tests/cell-click-delay-check.sh   → "ok cell click delay" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/cell-click.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT
BURN_IN_POSITION=top "$here/dry-run.sh" "$out/dry" > /dev/null
cp "$out/dry/waybar-runtime.css" "$out/bar.css"

# Note when waybar starts the clock's click command.
cat > "$out/stamp.sh" <<STAMP
#!/bin/bash
echo "\$(date +%s%N)" > "$out/clicked"; exec "\$@"
STAMP
chmod +x "$out/stamp.sh"
sed -E "s#\"on-click\": \"([^\"]*/click.sh custom-pomodoro )#\"on-click\": \"$out/stamp.sh \\1#" \
    "$out/dry/waybar-runtime.jsonc" > "$out/bar.jsonc"
grep -q stamp.sh "$out/bar.jsonc" || { echo "FAIL: no clock click in the config"; exit 1; }

# The clock sits in the middle of the bar (x 853 of 1706, y 24).
WAYBAR_RUNTIME_CSS="$out/bar.css" SHOT_WAIT=0.2 SHOT_SETUP="
    export WAYBAR_RUNTIME_CSS='$out/bar.css' WAYBAR_RUNTIME_CONFIG='$out/bar.jsonc'
    waybar -c '$out/bar.jsonc' -s '$out/bar.css' > '$out/waybar.log' 2>&1 &
    sleep 3
    '$here/vpointer.py' move 845 24 wait 0.4 move 853 24 wait 0.6 click wait 3 > /dev/null 2>&1 &
    sleep 0.7; end=\$(( \$(date +%s%N) + 2000000000 ))
    while (( \$(date +%s%N) < end )); do grim -g '0,0 1706x48' '$out/f-'\$(date +%s%N).png; done
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

[[ -s $out/clicked ]] || { echo "FAIL: the click didn't reach the clock"; exit 1; }
clicked=$(<"$out/clicked")
# The first frame where the clock pill is wider than the short clock.
for f in $(ls "$out"/f-*.png | sort -t- -k2 -n); do
    t=${f##*/f-}; t=${t%.png}
    w=$(magick "$f" -crop 900x72+830+0 +repage -fuzz 12% -trim -format '%w' info: 2>/dev/null)
    if (( ${w:-0} > 200 )); then
        ms=$(( (t - clicked) / 1000000 ))
        (( ms <= 250 )) || { echo "FAIL: the clock showed the date ${ms} ms after the click (max 250)"; exit 1; }
        echo "ok cell click delay (${ms} ms)"; exit 0
    fi
done
echo "FAIL: the clock never showed the date"; exit 1
