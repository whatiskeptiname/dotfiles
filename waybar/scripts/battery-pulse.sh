#!/usr/bin/env bash
# battery-pulse.sh off|on — stop or re-arm the low-battery pulse on the
# waybar battery cell (#battery.critical.discharging in style.css).
#
#   off  run by clicking the battery cell. Only while it's pulsing (on
#        battery, at or below the "critical" state in the config, not yet
#        stopped): the cell stays red but stops pulsing until the charger is
#        next plugged in. That click also toggled the time display; the bar
#        reload below undoes it, so the click only stops the pulse. Any other
#        click changes nothing here and just toggles the time as usual.
#   on   run by battery-alert.sh when the charger is plugged in
#
# Waybar can't change a module's CSS per click, so this edits the live
# stylesheet burn-in.sh generated; "reload_style_on_change" in config.jsonc
# makes waybar restyle at once, without restarting modules. A sway reload
# regenerates the stylesheet from style.css, which re-arms it too.

css=${WAYBAR_RUNTIME_CSS:-/tmp/waybar-runtime.css}   # written by sway/scripts/burn-in.sh (tests: another file)
config=/tmp/waybar-runtime.jsonc
[ -f "$css" ] || exit 0

# Only the indented line inside the rule, never text in a comment.
armed=$'\n    animation-name: battery-low;'
snoozed=$'\n    animation-name: none; /* snoozed */'

case "$1" in
    off)
        # Is the cell pulsing right now? (Same test waybar uses.)
        bat=$(ls -d /sys/class/power_supply/BAT* 2>/dev/null | head -1)
        [ "$(cat "$bat/status" 2>/dev/null)" = Discharging ] || exit 0
        cap=$(cat "$bat/capacity" 2>/dev/null)
        crit=$(grep -oP '"critical":\s*\K[0-9]+' "$config" 2>/dev/null | head -1)
        [[ "$cap" =~ ^[0-9]+$ ]] && (( cap <= ${crit:-15} )) || exit 0
        from=$armed to=$snoozed ;;
    on)  from=$snoozed to=$armed ;;
    *)   echo "usage: $0 off|on" >&2; exit 1 ;;
esac

# Only write when something changes: every write makes waybar restyle.
# The lock is shared with click.sh, which also edits the live file.
exec 9>"${XDG_RUNTIME_DIR:-/tmp}/waybar-css.lock"
flock 9
content=$(<"$css")
[[ "$content" == *"$from"* ]] || exit 0
printf '%s\n' "${content//"$from"/"$to"}" > "$css"   # literal replace; same inode
flock -u 9

# Reloading resets the battery cell's time toggle (and re-reads the
# stylesheet just written). Clean: waybar restarts its own module scripts.
[ "$1" = off ] && pkill -USR2 -x waybar
exit 0
