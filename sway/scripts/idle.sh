#!/bin/bash
# Idle handling: dim, then suspend (battery) or lock + display off (charger), and
# lock before sleep.
# Lives in a script (not inline in sway/config) because sway splits config
# lines on ';', so an inline `pkill ...; swayidle ...` never starts swayidle
# on first login — only after a reload.

# Both: dim at 3 min. Battery: suspend at 10. Charger: lock + display off at 19.
# Checked when each timeout fires, so it follows whether the charger is connected
# at that moment.
# Without a charger (a desktop PC) it counts as always plugged in.
here=$(dirname "$(readlink -f "$0")")
if online=$("$here/charger.sh"); then
    ON_BATTERY="[ \"\$(cat $online)\" = 0 ]"
    ON_CHARGER="[ \"\$(cat $online)\" = 1 ]"
else
    ON_BATTERY=false ON_CHARGER=true
fi

# The swayidle this script started last time (sway runs it on every
# reload), told by its dim command: not another login's, nor the one the
# usage tracker (desk aw-watcher) runs, which would end the tracker.
DIM='brightnessctl -s set 1%'
"$here/stop-own.sh" --with "$DIM" swayidle
exec swayidle -w \
    timeout 180 "$DIM" resume 'brightnessctl -r' \
    timeout 600 "$ON_BATTERY && systemctl suspend" \
    timeout 1140 "$ON_CHARGER && $HOME/.config/sway/scripts/lock.sh" \
    timeout 1142 "$ON_CHARGER && swaymsg 'output * power off'" resume 'swaymsg "output * power on"' \
    before-sleep "$HOME/.config/sway/scripts/lock.sh"
