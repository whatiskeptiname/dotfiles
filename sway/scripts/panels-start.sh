#!/bin/bash
# panels-start.sh — start the bar's menu (desk-ui menu: volume, mic and
# brightness menus) and the pomodoro panel (desk-ui pomodoro), kept running
# so they open instantly. Sway runs this on every start and reload: a running copy is
# stopped first, so a reload (Mod+Shift+c) picks up changes to them. The
# pomodoro timer lives in pomodoro.sh's state file, so it keeps running.
repo=$(cd "$(dirname "$(readlink -f "$0")")/../.." && pwd)
run=${XDG_RUNTIME_DIR:-/tmp}

# pidfile name ; what its command line holds (a regex) ; how to start it.
# Each also matches the old Python program (bar-menu.py, pomodoro-panel.py),
# left running by a session started on another branch: it holds the lock,
# so desk-ui couldn't start while it runs.
panels="bar-menu;desk-ui.menu|bar-menu\.py;$repo/rust/target/release/desk-ui menu --daemon
pomodoro-panel;desk-ui.pomodoro|pomodoro-panel\.py;$repo/rust/target/release/desk-ui pomodoro --daemon"

while IFS=';' read -r name holds start; do
    pid=$(cat "$run/waybar-$name.pid" 2>/dev/null)
    if [[ -n $pid ]] && grep -qsaE "$holds" "/proc/$pid/cmdline"; then
        kill -TERM "$pid" 2>/dev/null
        for _ in {1..40}; do kill -0 "$pid" 2>/dev/null || break; sleep 0.05; done
    fi
    # shellcheck disable=SC2086  # $start is the command and its arguments
    setsid -f $start > /dev/null 2>&1
done <<< "$panels"
