#!/bin/bash
# panels-start.sh — start the bar's menu (bar-menu.py: output/mic menus,
# brightness slider) and the pomodoro panel, kept running so they open
# instantly. Sway runs this on every start and reload: a running copy is
# stopped first, so a reload (Mod+Shift+c) picks up changes to them. The
# pomodoro timer lives in pomodoro.sh's state file, so it keeps running.
scripts=$(dirname "$(readlink -f "$0")")/../../waybar/scripts
run=${XDG_RUNTIME_DIR:-/tmp}

for name in bar-menu pomodoro-panel; do
    pid=$(cat "$run/waybar-$name.pid" 2>/dev/null)
    if [[ -n $pid ]] && grep -qs "$name.py" "/proc/$pid/cmdline"; then
        kill -TERM "$pid" 2>/dev/null
        for _ in {1..40}; do kill -0 "$pid" 2>/dev/null || break; sleep 0.05; done
    fi
    setsid -f "$scripts/$name.py" --daemon > /dev/null 2>&1
done
