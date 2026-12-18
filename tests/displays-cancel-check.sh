#!/bin/bash
# Checks the display settings window (desk-ui displays) keeps or undoes a
# change as asked. In the hidden test session, with two screens and a HOME
# of its own (so your saved display settings are never touched; only the
# fonts are linked in): the window is opened and a virtual pointer
# (tests/vpointer.py) drags screen 2 below screen 1, which sway must apply
# at once. Then, one session each:
#   cancel   Cancel: back as it was, the window closed
#   done     Done: the change stays, the window closed
#   revert   Revert: back as it was, the window still open
#   keep     Keep changes, then 9 s: the change stays. Then screen 2
#            dragged to the left and nothing for 9 s: back to the kept
#            settings (screen 2 below), not to those the window opened with
#   timeout  nothing for 9 s: back as it was (it asks for 7 s)
# Usage: tests/displays-cancel-check.sh [CASE...]   → "ok displays cancel" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/displays-cancel.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT
cargo build -q --release --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
"$here/dry-run.sh" "$out/dry" > /dev/null

# Logical px of the two-screen layout (3626×1080, side by side). The
# window opens at the same spot each time: screen 2's box at 987,373;
# dropped at 720,470 it lands below screen 1. The banner's Revert and Keep changes at 996 and
# 1100, 571; the footer's Cancel and Done at 995 and 1115, 850.
v=$here/vpointer.py
drag="'$v' move 987 373 wait 0.2 down wait 0.1 move 950 390 wait 0.1 move 880 420 wait 0.1 move 800 450 wait 0.1 move 720 470 wait 0.2 up wait 0.3 > /dev/null 2>&1; sleep 1"
# After the drag the layout is 1920×2146 (screen 2 below), which the
# pointer has to be told.
click() { echo "VPOINTER_LAYOUT=1920x2146 '$v' move $1 $2 wait 0.2 click wait 0.3 > /dev/null 2>&1"; }
# In the kept layout screen 2's box is at 852,420; dropped at 640,330 it
# lands left of screen 1.
again="VPOINTER_LAYOUT=1920x2146 '$v' move 852 420 wait 0.2 down wait 0.1 move 800 400 wait 0.1 move 720 360 wait 0.1 move 640 330 wait 0.2 up wait 0.3 > /dev/null 2>&1; sleep 1"
where='swaymsg -rt get_outputs | jq -c "[.[] | select(.name == \"HEADLESS-2\") | .rect.x, .rect.y]"'
windows='swaymsg -t get_tree | jq "[.. | objects | select(.app_id? == \"dotfiles.Displays\")] | length"'
declare -A steps=(
    [cancel]="$(click 995 850); sleep 1"
    [done]="$(click 1115 850); sleep 1"
    [revert]="$(click 996 571); sleep 1"
    [keep]="$(click 1100 571); sleep 9; ($where) > '$out/keep.kept'; $again; ($where) > '$out/keep.again'; sleep 9"
    [timeout]="sleep 9"
)
# Where screen 2 must end up, and whether the window must still be open.
declare -A want=(
    [cancel]="[1706,0] 0" [done]="[0,1066] 0" [revert]="[1706,0] 1" [keep]="[0,1066] 1" [timeout]="[1706,0] 1"
)
cases=("$@"); [ $# -eq 0 ] && cases=(cancel done revert keep timeout)

fail=0
for c in "${cases[@]}"; do
    home=$out/home-$c
    mkdir -p "$home/.local/share" "$home/.config"
    ln -s "$HOME/.local/share/fonts" "$home/.local/share/fonts"
    [ -e "$HOME/.config/fontconfig" ] && ln -s "$HOME/.config/fontconfig" "$home/.config/fontconfig"
    WAYBAR_RUNTIME_CSS="$out/dry/waybar-runtime.css" SHOT_WAIT=0.2 SHOT_SETUP="
        export HOME='$home' WAYBAR_RUNTIME_CSS='$out/dry/waybar-runtime.css' VPOINTER_LAYOUT=3626x1080
        swaymsg create_output > /dev/null; sleep 0.5
        '$v' move 1300 900 wait 60 > /dev/null 2>&1 &
        '$repo/rust/target/release/desk-ui' displays > '$out/$c.log' 2>&1 &
        sleep 3
        $drag
        ($where) > '$out/$c.changed'
        ${steps[$c]}
        echo \"\$($where) \$($windows)\" > '$out/$c.after'
    " "$here/nested-shot.sh" "$out/$c.png" true > /dev/null 2>&1
    changed=$(cat "$out/$c.changed" 2>/dev/null)
    after=$(cat "$out/$c.after" 2>/dev/null)
    if [ "$changed" != "[0,1066]" ]; then
        echo "FAIL: $c: the drag didn't move screen 2 below screen 1 (it's at ${changed:-?})"; fail=1
    elif [ "$c" = keep ] && [ "$(cat "$out/keep.kept" 2>/dev/null)" != "[0,1066]" ]; then
        echo "FAIL: keep: the kept change didn't stay: $(cat "$out/keep.kept" 2>/dev/null)"; fail=1
    elif [ "$c" = keep ] && [ "$(cat "$out/keep.again" 2>/dev/null)" = "[0,1066]" ]; then
        echo "FAIL: keep: the second drag didn't move screen 2 (test broken)"; fail=1
    elif [ "$after" != "${want[$c]}" ]; then
        echo "FAIL: $c: screen 2 at, windows open: ${after:-?}, wanted ${want[$c]}"; fail=1
    fi
done
(( fail )) && exit 1
echo "ok displays cancel"
