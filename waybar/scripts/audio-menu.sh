#!/usr/bin/env bash
# audio-menu.sh out|in — toggle the output or mic menu (audio-panel.py) from
# the bar. The menu stays running so it opens instantly; this only signals
# it, and starts it if it isn't running yet.
pidfile=${XDG_RUNTIME_DIR:-/tmp}/waybar-audio-panel.pid
case $1 in
    out) sig=USR1 ;;
    in)  sig=USR2 ;;
    *)   echo "usage: $0 out|in" >&2; exit 1 ;;
esac
pid=$(cat "$pidfile" 2>/dev/null)
if [ -n "$pid" ] && grep -qs audio-panel "/proc/$pid/cmdline"; then
    kill -"$sig" "$pid" && exit 0
fi
setsid -f "$(dirname "$(readlink -f "$0")")/audio-panel.py" "$1" >/dev/null 2>&1
