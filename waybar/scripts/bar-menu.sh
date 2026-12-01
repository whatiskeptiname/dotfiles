#!/usr/bin/env bash
# bar-menu.sh out|in|light — toggle the output menu, the mic menu or the
# brightness slider (bar-menu.py) from the bar. The menu process stays
# running so it opens instantly; this only signals it, and starts it if it
# isn't running yet.
pidfile=${XDG_RUNTIME_DIR:-/tmp}/waybar-bar-menu.pid
case $1 in
    out)   sig=USR1 ;;
    in)    sig=USR2 ;;
    light) sig=WINCH ;;
    *)     echo "usage: $0 out|in|light" >&2; exit 1 ;;
esac
pid=$(cat "$pidfile" 2>/dev/null)
if [ -n "$pid" ] && grep -qs bar-menu "/proc/$pid/cmdline"; then
    kill -"$sig" "$pid" && exit 0
fi
setsid -f "$(dirname "$(readlink -f "$0")")/bar-menu.py" "$1" >/dev/null 2>&1
