#!/bin/bash
# Checks the long date on the bar's clock has a separator between the date
# and the time: "Wed, 2026-12-16 · 23:08:13", in idle (click toggles it)
# and while a timer runs (view: clock). Uses its own state dir, so the live
# clock isn't touched. Both the bar's cell (desk) and pomodoro.sh status.
# Usage: tests/clock-check.sh   → "ok clock" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
dir=$(mktemp -d "${TMPDIR:-/tmp}/clock-check.XXXXXX")
trap 'rm -rf "$dir"' EXIT
check() {  # $1: state, $2: what it is
    printf '%s\n' "$1" > "$dir/waybar-pomodoro"
    for cmd in "$repo/rust/target/release/desk pomodoro" "$repo/waybar/scripts/pomodoro.sh"; do
        text=$(XDG_RUNTIME_DIR=$dir $cmd status ':' | jq -r .text)
        if ! [[ $text =~ [0-9]{4}-[0-9]{2}-[0-9]{2}\ ·\ [0-9]{2}:[0-9]{2}:[0-9]{2}$ ]]; then
            echo "FAIL: $2 (${cmd##*/}): no separator between date and time: '$text'"
            exit 1
        fi
    done
}
check $'phase=idle\nalt=1' "idle, long date"
check $'phase=work\nstatus=running\nend='"$(( $(date +%s) + 600 ))"$'\nview=clock' "timer running, showing the clock"
echo "ok clock"
