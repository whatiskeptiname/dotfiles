#!/usr/bin/env bash
# Continuously-looping waybar custom module: shows a small scrolling
# marquee of the current track, visible while Playing or Paused.

WIDTH=12
SEP="   "
ICON_PLAYING="󰐊"
ICON_PAUSED="󰏤"

# The cell's text and tooltip are Pango markup, so &, < and > are escaped
# (quoted replacements: bash 5.2 reads a bare & in one as the match); then
# made safe for a JSON string. Built here, not by jq: this runs 5×/s.
markup() { local s=${1//'&'/'&amp;'}; s=${s//'<'/'&lt;'}; printf '%s' "${s//'>'/'&gt;'}"; }
json() { local s=${1//\\/\\\\}; s=${s//\"/\\\"}; s=${s//$'\n'/\\n}; printf '%s' "${s//$'\t'/ }"; }
emit() {  # text, tooltip
    printf '{"text":"%s","tooltip":"%s"}\n' "$(json "$1")" "$(json "$2")"
}

status=""
text=""
offset=0
tick=0

while true; do
    # Metadata/status lookups fork playerctl — only refresh once per second,
    # scroll the window every tick for a smooth marquee in between.
    if (( tick % 5 == 0 )); then
        status=$(playerctl status 2>/dev/null)
        text=$(playerctl metadata --format '{{ artist }} - {{ title }}' 2>/dev/null)
    fi
    tick=$(( (tick + 1) % 10000 ))

    if [ "$status" != Playing ] && [ "$status" != Paused ]; then
        emit "" ""
        offset=0
        sleep 0.2
        continue
    fi

    icon="$ICON_PLAYING"
    [ "$status" = Paused ] && icon="$ICON_PAUSED"

    if [ -z "$text" ] || [ "$text" = " - " ]; then
        emit "$icon" "Click: play / pause"
        sleep 0.2
        continue
    fi

    if [ "${#text}" -le "$WIDTH" ]; then
        # Padded to WIDTH, so a short title takes the same room (the cell's
        # font is monospace).
        window="$text"
        while (( ${#window} < WIDTH )); do window+=" "; done
    else
        loop="${text}${SEP}"
        doubled="${loop}${loop}"
        window="${doubled:offset:WIDTH}"
        offset=$(( (offset + 1) % ${#loop} ))
    fi

    # The tooltip has the whole of what the cell scrolls through.
    emit "$icon $(markup "$window")" "$(markup "$text")"$'\n'"Click: play / pause"
    sleep 0.2
done
