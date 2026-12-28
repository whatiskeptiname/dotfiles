#!/bin/bash
# Mod+Ctrl+s: slow scrolling on the touchpad, or back to normal. Reads the
# touchpad's speed from sway each time, so it's never out of step (a new
# login starts at normal), and says which in a short popup. Slow is an eighth
# of normal speed (SLOW).

SLOW=0.125

notify() { notify-send -e -a "Scrolling" -i input-touchpad -h string:synchronous:scroll-speed "$1" "$2" 2>/dev/null; }

now=$(swaymsg -t get_inputs 2>/dev/null | jq -r '[.[] | select(.type == "touchpad")][0].scroll_factor // empty')
if [[ -z $now ]]; then
    notify "No touchpad" "There's no touchpad to slow down."
    exit 0
fi
if awk -v f="$now" 'BEGIN { exit !(f < 1) }'; then
    swaymsg -q "input type:touchpad scroll_factor 1"
    notify "Slow scrolling off" "The touchpad scrolls at normal speed."
else
    swaymsg -q "input type:touchpad scroll_factor $SLOW"
    notify "Slow scrolling on" "The touchpad scrolls at an eighth of the speed. Mod+Ctrl+s again: normal."
fi
