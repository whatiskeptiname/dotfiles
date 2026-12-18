#!/bin/bash
# Checks sway/environment, which Fedora's start-sway sources at login (with
# every variable exported): sway gets the NVIDIA card (card0, the HDMI
# port's) unless the display settings' "HDMI port" switch saved "off" in
# ~/.local/state/hdmi-port. A made-up HOME; nothing real is read or changed.
# Usage: tests/hdmi-port-check.sh   → "ok hdmi port" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/hdmi-port.XXXXXX")
trap 'rm -rf "$out"' EXIT
fail=0
login() {  # STATE (or "none") → what start-sway would export
    rm -rf "${out:?}/home"; mkdir -p "$out/home/.local/state"
    [[ $1 == none ]] || printf '%s\n' "$1" > "$out/home/.local/state/hdmi-port"
    env -i HOME="$out/home" PATH=/usr/bin:/bin sh -c '
        set -o allexport; . "$1"; set +o allexport
        echo "$WLR_DRM_DEVICES $SWAY_EXTRA_ARGS"' sh "$repo/sway/environment" 2>&1
}
expect() {  # STATE WANT
    local got; got=$(login "$1")
    [[ $got == "$2" ]] || { echo "FAIL: with '$1' saved, start-sway would export '$got', not '$2'"; fail=1; }
}
both="/dev/dri/card1:/dev/dri/card0 --unsupported-gpu"
expect none    "$both"
expect on      "$both"
expect garbage "$both"
expect off     "/dev/dri/card1 --unsupported-gpu"

# The switch in the display settings, in the hidden test session: saved
# "off" while this session still has the card, it says so; a click saves "on".
cargo build -q --release --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
rm -rf "${out:?}/home"; mkdir -p "$out/home/.local/state"; echo off > "$out/home/.local/state/hdmi-port"
rect='swaymsg -t get_tree | jq -r ".. | objects | select(.app_id? == \"dotfiles.Displays\") | \"\(.rect.x) \(.rect.y) \(.rect.width)\""'
setup="
    export HOME='$out/home' WLR_DRM_DEVICES=/dev/dri/card1:/dev/dri/card0
    '$repo/rust/target/release/desk-ui' displays > '$out/ui.log' 2>&1 &
    sleep 3; swaymsg '[app_id=dotfiles.Displays] resize set height 1050 px, move position center' > /dev/null; sleep 1
    grim '$out/before.png'
    read -r x y w < <($rect)
    # The switch: 45 px (logical) in from the window's right edge, 720 below its top.
    '$here/vpointer.py' move \$((x + w - 45)) \$((y + 720)) wait 0.3 click wait 1
"
SHOT_WAIT=1 SHOT_SETUP="$setup" "$here/nested-shot.sh" "$out/after.png" true > /dev/null 2>&1
[[ -s $out/before.png ]] || { echo "FAIL: the display settings didn't open"; cat "$out/ui.log"; fail=1; }
saved=$(cat "$out/home/.local/state/hdmi-port" 2>/dev/null)
[[ $saved == on ]] || { echo "FAIL: clicking the HDMI port switch left '$saved' saved, not 'on'"; fail=1; }

(( fail )) || echo "ok hdmi port"
exit $fail
