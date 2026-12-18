#!/bin/bash
# Checks the display watcher (desk displays --watch, started by sway). In
# the hidden test session, with a HOME of its own whose saved settings say
# HEADLESS-1 is off, and two screens connected (HEADLESS-1 and -2):
#   started    HEADLESS-1 goes off, as saved
#   plugged    a third screen (HEADLESS-3) comes: it's offered in a
#              "Display connected" notification (a stand-in notify-send
#              records it and answers "open"), which opens the display
#              settings window. Only it: the others were there already.
#   unplugged  HEADLESS-2 and -3 go: HEADLESS-1 comes back on, so there's
#              never no screen on
# Usage: tests/displays-watch-check.sh   → "ok displays watch" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/displays-watch.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT
cargo build -q --release --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
mkdir -p "$out/home/.local/state" "$out/bin"
echo '{"outputs": {}, "disabled": ["HEADLESS-1"]}' > "$out/home/.local/state/displays.json"
cat > "$out/bin/notify-send" <<NS
#!/bin/sh
echo "\$*" >> '$out/notified'
echo open
NS
chmod +x "$out/bin/notify-send"

on='swaymsg -rt get_outputs | jq -c "[.[] | select(.name == \"HEADLESS-1\") | .active]"'
windows='swaymsg -t get_tree | jq "[.. | objects | select(.app_id? == \"dotfiles.Displays\")] | length"'
SHOT_WAIT=0.2 SHOT_SETUP="
    export HOME='$out/home' PATH='$out/bin':\$PATH
    swaymsg create_output > /dev/null; sleep 0.5
    '$repo/rust/target/release/desk' displays --watch > '$out/watch.log' 2>&1 &
    sleep 1.5; echo \"started \$($on)\" >> '$out/log'
    swaymsg create_output > /dev/null; sleep 3
    echo \"plugged \$($on) \$($windows)\" >> '$out/log'; cp '$out/notified' '$out/offered' 2>/dev/null
    swaymsg output HEADLESS-2 unplug > /dev/null; swaymsg output HEADLESS-3 unplug > /dev/null; sleep 2
    echo \"unplugged \$($on)\" >> '$out/log'
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

fail=0
want() {  # the log line
    grep -qxF "$1" "$out/log" 2>/dev/null || { echo "FAIL: wanted '$1'"; fail=1; }
}
want "started [false]"
want "plugged [false] 1"
want "unplugged [true]"
# (as it was then: once the third screen goes, the one left is a
# headless screen on its own, known by make, model and serial, not by
# HEADLESS-1, so that's new, and offered too)
[ "$(cat "$out/offered" 2>/dev/null)" = "-a Displays -i video-display -A open=Display settings Display connected HEADLESS-3 (HEADLESS-3), 1920×1080 at 0 Hz" ] \
    || { echo "FAIL: wanted one offer, for HEADLESS-3: $(cat "$out/offered" 2>/dev/null)"; fail=1; }
(( fail )) && { echo "log: $(tr '\n' ';' < "$out/log" 2>/dev/null) $(head -c 300 "$out/watch.log")"; exit 1; }
echo "ok displays watch"
