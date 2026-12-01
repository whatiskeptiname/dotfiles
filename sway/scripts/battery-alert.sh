#!/bin/bash
# Low-battery alerts. Nothing else in this setup sends one (upower doesn't
# notify by itself).
#
# While discharging, warns at each of LEVELS as the charge falls past it, so
# you get repeated, more urgent reminders instead of a single one. Each alert
# replaces the previous one instead of stacking. Alerts are sent with
# critical urgency because that's what swaync still shows during Do Not
# Disturb (normal ones are held back). swaync keeps critical notifications
# until dismissed (it ignores their timeout); plugging in clears the alert.
#
# At SLEEP_AT the laptop suspends by itself (hibernation isn't available
# here: no disk swap). It warns first: a countdown notification for GRACE
# seconds, cancelled by plugging in. If woken while still that low on
# battery, it counts down again. swayidle locks the screen before sleep.
#
# At OFF_AT it shuts down instead, after the same countdown. Sleep doesn't
# save a nearly empty battery: below 10% the battery's own low-charge signal
# keeps waking the laptop, and sleep still drains it. Running all the way to
# 0% also resets the firmware's battery settings, including the 80% charge
# cap (charge_types Long_Life), so stopping at OFF_AT protects both.
#
# The bar also changes: the battery cell pulses red while it's critical and
# discharging (#battery.critical.discharging in waybar/style.css). Clicking
# it stops the pulse; plugging in re-arms it (waybar/scripts/battery-pulse.sh).
#
# Started once per session from sway/config with `exec` (not `exec_always`):
# exec'd processes survive `swaymsg reload`. The flock also guards against a
# second copy started by hand.

exec 9>"${XDG_RUNTIME_DIR:-/tmp}/battery-alert.lock"
flock -n 9 || exit 0

LEVELS=(20 15 10 7)       # %, highest first
URGENT=10                 # at or below: "plug in now" wording and icon
SLEEP_AT=5                # %: suspend at or below this, after the countdown
OFF_AT=3                  # %: shut down at or below this, after the countdown
GRACE=60                  # seconds of countdown warning before suspending
POLL=30                   # seconds between checks
SUSPEND="systemctl suspend"
POWEROFF="systemctl poweroff"
SOUND=/usr/share/sounds/freedesktop/stereo/dialog-warning.oga

bat=$(ls -d /sys/class/power_supply/BAT* 2>/dev/null | head -1)
[ -n "$bat" ] || exit 0

ICON_LOW=battery-low-symbolic
ICON_CAUTION=battery-caution-symbolic

alerted=101   # lowest level already alerted for this discharge; 101 = none yet
id=           # swaync id of the current alert, to replace or close it

alert() {  # icon title body: show or replace the alert, with a sound
    id=$(notify-send -p -u critical -a Battery -i "$1" ${id:+-r "$id"} "$2" "$3")
    pw-play "$SOUND" &>/dev/null &
}

# Read a battery attribute without forking (this runs every second during a
# countdown).
battery() { local v=; read -r v < "$bat/$1" 2>/dev/null; printf -v "$2" %s "$v"; }
discharging() { local s; battery status s; [ "$s" = Discharging ]; }

# countdown VERB NOW_BODY COMMAND: count down GRACE seconds with a live
# notification ("sleeping in 42 s"), then run COMMAND. Returns 1 early,
# without running it, if the charger is plugged in.
countdown() {
    local verb=$1 now_body=$2 cmd=$3 left=$GRACE
    local body="Plug in to stay on. Save your work."
    alert "$ICON_CAUTION" "Battery critical: ${cap}% — $verb in ${left} s" "$body"
    while (( left > 0 )); do
        sleep 1 9>&-
        discharging || return 1
        left=$((left - 1))
        # Update every 10 s, and each second for the last 5, sound at 10 s.
        if (( left % 10 == 0 || left <= 5 )) && (( left > 0 )); then
            id=$(notify-send -p -u critical -a Battery -i "$ICON_CAUTION" ${id:+-r "$id"} \
                "Battery critical: ${cap}% — $verb in ${left} s" "$body")
            (( left == 10 )) && pw-play "$SOUND" &>/dev/null &
        fi
    done
    id=$(notify-send -p -u critical -a Battery -i "$ICON_CAUTION" ${id:+-r "$id"} \
        "Battery critical: $verb now" "$now_body")
    $cmd
}

was=Discharging   # so the first check off battery re-arms the pulse once
while :; do
    battery capacity cap
    battery status status
    prev=$was was=$status

    if [ "$status" != Discharging ]; then
        # Charging, full or held by the charge limit: reset, clear the alert,
        # and re-arm the bar pulse if it was stopped by a click (it can only
        # be stopped on battery, so once per plug-in is enough).
        alerted=101
        if [ -n "$id" ]; then swaync-client --close "$id" >/dev/null 2>&1; id=; fi
        [ "$prev" = Discharging ] && "$HOME/.config/waybar/scripts/battery-pulse.sh" on
    elif [[ "$cap" =~ ^[0-9]+$ ]]; then
        # The lowest level the charge is at or below, if any.
        hit=
        for l in "${LEVELS[@]}"; do (( cap <= l )) && hit=$l; done
        if (( cap <= OFF_AT )); then
            # Plugged in mid-countdown: check again now, to clear the alert.
            countdown "shutting down" "Plug in before turning it back on." "$POWEROFF" || continue
        elif (( cap <= SLEEP_AT )); then
            countdown sleeping "Plug in, then wake the laptop." "$SUSPEND" || continue
        elif [ -n "$hit" ] && (( hit < alerted )); then
            alerted=$hit
            if (( cap <= URGENT )); then
                alert "$ICON_CAUTION" "Battery low: ${cap}%" \
                    "Plug in now. The laptop sleeps at ${SLEEP_AT}% and shuts down at ${OFF_AT}%."
            else
                alert "$ICON_LOW" "Battery low: ${cap}%" "Plug in soon."
            fi
        fi
    fi
    sleep "$POLL" 9>&-   # don't hand the lock to sleep: it would outlive a kill
done
