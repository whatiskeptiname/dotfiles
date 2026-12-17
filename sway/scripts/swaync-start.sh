#!/bin/bash
# Gives the notification daemon this boot's style (burn-in.sh has just
# written /tmp/swaync-runtime.css, which ~/.config/swaync/style.css links
# to). If swaync is already running, which it usually is, since anything
# asking for notifications (the bar's bell) makes D-Bus start it, it
# reloads the stylesheet and keeps its notifications. Otherwise it starts
# one. "Running" means its name is taken on this session's bus; asking
# swaync-client would start one through D-Bus itself.
owned=$(gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
        --method org.freedesktop.DBus.NameHasOwner org.erikreider.swaync.cc 2>/dev/null)
if [[ $owned == "(true,)" ]]; then
    swaync-client --reload-css > /dev/null 2>&1
else
    # Off the NVIDIA card: ~100 MB less memory (swaync/systemd/no-nvidia.conf
    # does this when systemd starts it).
    amd=/usr/share/vulkan/icd.d/radeon_icd.x86_64.json
    [[ -f $amd ]] && export VK_DRIVER_FILES=$amd
    setsid -f swaync > /dev/null 2>&1
fi
