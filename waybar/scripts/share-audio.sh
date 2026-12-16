#!/usr/bin/env bash
# share-audio.sh on|off|status — let a call hear chosen apps along with you.
#
# Screen sharing on sway (xdg-desktop-portal-wlr) carries video only, so the
# sound goes through the microphone instead. "on" builds, in PipeWire:
#
#   apps you pick ──► share_sink ("Share in calls") ──► your speakers/headphones
#                         │
#                         ▼
#   your real mic ──► share_mix ──► share_mic ("Mic + computer audio")
#
# and makes share_mic the default mic, so a call (any app) hears both. Only
# apps moved to share_sink are heard, never the call itself, so the others
# don't hear themselves back. The mic menu (desk-ui menu) drives this: the "Share computer
# audio" switch in the mic menu, and per-app switches in the output menu.
#
# "off" restores the mic that was in use and removes it all; apps still on
# share_sink fall back to the default output. Nothing persists: a PipeWire
# restart or logout turns it off.

SINK=share_sink MIX=share_mix MIC=share_mic
state=${XDG_RUNTIME_DIR:-/tmp}/share-audio.state   # real mic, then module ids

running() { pactl list short sinks 2>/dev/null | grep -q "[[:space:]]$SINK[[:space:]]"; }

load() { pactl load-module "$@" || { echo "share-audio: failed: $*" >&2; return 1; }; }

case $1 in
on)
    running && exit 0
    real=$(pactl get-default-source)
    [ "$real" = "$MIC" ] && real=
    ids=()
    ids+=("$(load module-null-sink sink_name=$SINK \
        "sink_properties='device.description=\"Share in calls\"'")") || exit 1
    ids+=("$(load module-null-sink sink_name=$MIX \
        "sink_properties='device.description=\"Share mix (internal)\"'")")
    ids+=("$(load module-remap-source master=$MIX.monitor source_name=$MIC \
        "source_properties='device.description=\"Mic + computer audio\"'")")
    # Shared apps into the mix, and to you (the default output).
    ids+=("$(load module-loopback source=$SINK.monitor sink=$MIX latency_msec=20 \
        source_dont_move=true sink_dont_move=true)")
    ids+=("$(load module-loopback source=$SINK.monitor latency_msec=20 source_dont_move=true)")
    # Your voice into the mix.
    [ -n "$real" ] && ids+=("$(load module-loopback source="$real" sink=$MIX latency_msec=20 \
        source_dont_move=true sink_dont_move=true)")
    printf '%s\n' "$real" "${ids[@]}" > "$state"
    pactl set-default-source $MIC
    ;;
off)
    [ -f "$state" ] || { running || exit 0; }
    mapfile -t lines < "$state" 2>/dev/null
    real=${lines[0]}
    [ "$(pactl get-default-source)" = "$MIC" ] && [ -n "$real" ] && pactl set-default-source "$real"
    for ((i = ${#lines[@]} - 1; i >= 1; i--)); do pactl unload-module "${lines[i]}" 2>/dev/null; done
    rm -f "$state"
    # Anything left over (state lost): unload by name.
    pactl list short modules | awk -v s="$SINK" -v m="$MIX" -v c="$MIC" \
        '$0 ~ s || $0 ~ m || $0 ~ c {print $1}' | sort -rn | xargs -r -n1 pactl unload-module
    ;;
status)
    running && echo on || echo off
    ;;
*)
    echo "usage: $0 on|off|status" >&2; exit 1 ;;
esac
