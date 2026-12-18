#!/bin/bash
# (Re)starts the volume/brightness/mic popups (swayosd-server) with this
# boot's stylesheet, which burn-in.sh has just written. The server reads its
# style only when it starts; it keeps no state, so restarting it on every
# sway reload costs nothing. Stops only swayosd-server processes, by pid.
css=${1:-/tmp/swayosd-runtime.css}
for p in /proc/[0-9]*; do
    [[ $(cat "$p/comm" 2>/dev/null) == swayosd-server ]] && kill "${p#/proc/}" 2>/dev/null
done
for _ in $(seq 20); do   # up to 1 s for it to let go of its D-Bus name
    running=
    for p in /proc/[0-9]*; do
        [[ $(cat "$p/comm" 2>/dev/null) == swayosd-server ]] && { running=1; break; }
    done
    [[ -z $running ]] && break
    sleep 0.05
done
setsid -f swayosd-server -s "$css" > /dev/null 2>&1
