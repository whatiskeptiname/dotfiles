#!/bin/bash
# Checks the pomodoro panel (desk-ui pomodoro) works when clicked: opened
# the way a right-click on the clock opens it (pomodoro.sh panel), a
# virtual pointer (tests/vpointer.py) clicks Start, Work's +, Pause and
# Reset, which must start the timer, save the new work length, pause it
# and stop it. A click outside the panel must close it, and opened again
# (a new window each time) its buttons must still work. In the hidden test
# session (its own runtime dir, so its own timer), with the settings file
# in a scratch XDG_CONFIG_HOME, so the real timer and settings are never
# touched.
# Usage: tests/pomodoro-panel-check.sh   → "ok pomodoro panel" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/pomodoro-panel.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT
cargo build -q --release --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
BURN_IN_POSITION=top "$here/dry-run.sh" "$out/dry" > /dev/null
cp "$out/dry/waybar-runtime.css" "$out/bar.css"
mkdir "$out/conf"

# The panel sits centred under the bar (46 high): Start at x 777, Reset at
# 922, both at y 189; Work's + at 917, 242. Outside it: 200, 600.
click() { echo "'$here/vpointer.py' move $1 $2 wait 0.2 click wait 0.3 > /dev/null 2>&1; sleep 0.4"; }
state() { echo "{ echo \"$1: \$(tr '\\n' ' ' < \$XDG_RUNTIME_DIR/waybar-pomodoro)\"; } >> '$out/log'"; }
WAYBAR_RUNTIME_CSS="$out/bar.css" SHOT_WAIT=0.2 SHOT_SETUP="
    export XDG_CONFIG_HOME='$out/conf' WAYBAR_RUNTIME_CSS='$out/bar.css' WAYBAR_RUNTIME_CONFIG='$out/dry/waybar-runtime.jsonc'
    '$repo/rust/target/release/desk-ui' pomodoro --daemon > '$out/panel.log' 2>&1 &
    '$here/vpointer.py' move 853 150 wait 40 > /dev/null 2>&1 &
    sleep 2
    '$repo/waybar/scripts/pomodoro.sh' panel; sleep 0.8
    $(click 777 189); $(state started)
    $(click 917 242)
    $(click 777 189); $(state paused)
    $(click 922 189); $(state reset)
    $(click 200 600)
    '$repo/waybar/scripts/pomodoro.sh' panel; sleep 0.8
    $(click 777 189); $(state reopened)
    $(click 922 189)
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

fail=0
want() {  # step, what its state line must hold
    grep -q "^$1: .*$2" "$out/log" || { echo "FAIL: after $1, no '$2' in the timer's state"; fail=1; }
}
want started "phase=work status=running"
want paused "status=paused"
want reset "phase=idle"
# Closed by the click outside, so pomodoro.sh panel opened it again.
want reopened "phase=work status=running"
grep -qx "WORK=26" "$out/conf/waybar-pomodoro.conf" 2>/dev/null \
    || { echo "FAIL: Work's + didn't save WORK=26: $(tr '\n' ';' < "$out/conf/waybar-pomodoro.conf" 2>/dev/null)"; fail=1; }
(( fail )) && { echo "log: $(tr '\n' ';' < "$out/log" 2>/dev/null)"; exit 1; }
echo "ok pomodoro panel"
