#!/bin/bash
# (Re)starts the volume/brightness/mic popups (swayosd-server) with this
# boot's stylesheet, which burn-in.sh has just written. The server reads its
# style only when it starts; it keeps no state, so restarting it on every
# sway reload costs nothing. Stops this session's swayosd-server only (not
# the hidden test session's or a second login's), and waits up to 1 s for
# it to let go of its D-Bus name. Beside an NVIDIA card the popup gets only
# the other GPU's Vulkan driver (vk-driver.sh), so it leaves that card asleep.
here=$(dirname "$(readlink -f "$0")")
css=${1:-/tmp/swayosd-runtime.css}
mine=()
for p in $(pgrep -u "$UID" -x swayosd-server); do
    { tr '\0' '\n' < "/proc/$p/environ"; } 2>/dev/null \
        | grep -qxF "XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR" && mine+=("$p")
done
(( ${#mine[@]} )) && kill "${mine[@]}" 2>/dev/null
for _ in $(seq 20); do
    left=0
    for p in "${mine[@]}"; do [[ -d /proc/$p ]] && left=1; done
    (( left )) || break
    sleep 0.05
done
vk=$("$here/vk-driver.sh") && export VK_DRIVER_FILES=$vk
setsid -f swayosd-server -s "$css" > /dev/null 2>&1
