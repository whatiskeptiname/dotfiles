#!/bin/bash
# Mod+Shift+t: usage tracking off, or back on. Stops every tracker that's
# running (today ActivityWatch's watcher, `desk aw-watcher`), or starts
# them again, and says which in a notification. Only stopped, never
# disabled: the next login starts them as usual. The ActivityWatch server
# keeps running, so the dashboard still shows what was recorded.
# Add a tracker: put its systemd user unit in TRACKERS.

TRACKERS=(aw-watcher-sway.service)

installed=()
for u in "${TRACKERS[@]}"; do
    systemctl --user cat "$u" > /dev/null 2>&1 && installed+=("$u")
done
# Whether any of them runs (then the press turns tracking off).
any_running() {
    local u
    for u in "${installed[@]}"; do systemctl --user is-active --quiet "$u" && return 0; done
    return 1
}
# Transient: shown, but not kept in the notification panel.
notify() { notify-send -e -a "Usage tracking" -i "$1" -h string:synchronous:tracking "$2" "$3" 2>/dev/null; }

if (( ${#installed[@]} == 0 )); then
    notify dialog-information "No tracker installed" "./install.sh --with activitywatch sets one up"
elif any_running; then
    systemctl --user stop "${installed[@]}"
    notify view-private "Usage tracking off" "Nothing is recorded until Mod+Shift+t or the next login"
else
    systemctl --user start "${installed[@]}"
    notify view-visible "Usage tracking on" "App time is recorded again"
fi
