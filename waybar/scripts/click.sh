#!/usr/bin/env bash
# click.sh [--scroll] CELL COMMAND... — run a bar cell's click (or scroll)
# action, animating the cell.
#
#   "on-click":     "~/.config/waybar/scripts/click.sh pulseaudio pactl ..."
#   "on-scroll-up": "~/.config/waybar/scripts/click.sh --scroll pulseaudio ..."
#
# CELL is the cell's CSS id without the "#" (pulseaudio, custom-mic, ...).
# A click plays click-jump (style.css); each scroll step plays one
# scroll-pulse, a subtle swell in size. Waybar's cells have no pressed state
# to style, so this adds a rule playing the animation on the cell to the
# live stylesheet and takes it out once it's done; waybar restyles on each
# change ("reload_style_on_change" in config.jsonc) without restarting
# modules. The command starts first, so the animation never delays it.
#
# In a burst of events (a touchpad scroll, a double-click) only the last
# event's timer removes the rule. Each scroll step swaps the rule between
# two identical animations, scroll-pulse-a and -b: changing the name is what
# makes GTK play it again.

fx=jump
[ "$1" = --scroll ] && { fx=pulse; shift; }
cell=$1
shift
"$@" &

css=${WAYBAR_RUNTIME_CSS:-/tmp/waybar-runtime.css}   # written by sway/scripts/burn-in.sh (tests: another file)
[ -f "$css" ] || exit 0

# Only the bar on the focused output (focus follows the mouse: the one
# clicked); waybar tags each bar's window with its output's name.
output=$(swaymsg -t get_outputs -r 2>/dev/null | jq -r '.[] | select(.focused) | .name')
sel="${output:+window#waybar.$output }#$cell"

if [ "$fx" = jump ]; then
    rule=$'\n'"$sel { animation: click-jump 500ms ease-out; } /* click-jump */"
    hold=0.55
    kind=click-jump
else
    rule=$'\n'"$sel { animation: scroll-pulse-a 220ms ease-out; } /* scroll-pulse */"
    other=${rule/pulse-a/pulse-b}
    hold=0.3
    kind=scroll-pulse
fi

# This event's time; a later event for the same cell overwrites it.
stamp="${XDG_RUNTIME_DIR:-/tmp}/waybar-fx-$cell-$fx"
me=$EPOCHREALTIME
echo "$me" > "$stamp"

# Shared with battery-pulse.sh, the other script that edits the live file.
exec 9>"${XDG_RUNTIME_DIR:-/tmp}/waybar-css.lock"

set_rule() {  # on|off: add or remove this cell's rule (same inode: no rename)
    local content
    flock 9
    content=$(<"$css")
    if [ "$1" = on ] && [ "$fx" = pulse ]; then
        if [[ $content == *"$rule"* ]]; then   # restart: swap to the twin
            printf '%s\n' "${content//"$rule"/}$other" > "$css"
        else
            printf '%s\n' "${content//"$other"/}$rule" > "$css"
        fi
    elif [ "$1" = on ]; then
        [[ $content == *"$rule"* ]] || printf '%s\n' "$content$rule" > "$css"
    else
        # Every rule of this kind for this cell, whichever output it was
        # written for (focus can move mid-burst).
        local line kept=() changed=
        while IFS= read -r line; do
            if [[ $line == *"#$cell { animation: "*"/* $kind */" ]]; then changed=1; else kept+=("$line"); fi
        done <<< "$content"
        [ -n "$changed" ] && printf '%s\n' "${kept[@]}" > "$css"
    fi
    flock -u 9
}

set_rule on
# Ending the animation waits in the background: waybar doesn't update a
# cell that runs on a timer (the clock, the GPU) until its click command
# has exited, so waiting here held the click's result back by $hold.
{
    sleep "$hold" 9>&-
    # Only the latest event of a burst ends the animation.
    [ "$(<"$stamp")" = "$me" ] && set_rule off
} < /dev/null > /dev/null 2>&1 &
exit 0
