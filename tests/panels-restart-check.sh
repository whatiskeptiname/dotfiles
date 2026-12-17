#!/bin/bash
# Checks sway/scripts/panels-start.sh (run on every sway start and reload)
# replaces the running menu and pomodoro panel programs with fresh ones, so
# a reload picks up changes to them, and starts them when none are running.
# It starts with stand-ins for the old Python panels (bar-menu.py,
# pomodoro-panel.py, as a session started on another branch leaves them)
# holding their locks: those must be stopped too, or desk-ui can't start
# and clicks on the bar's cells open nothing.
# In the hidden test session (its own XDG_RUNTIME_DIR, so its own pidfiles).
# Usage: tests/panels-restart-check.sh   → "ok panels restart" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/panels-restart.XXXXXX")
trap 'rm -rf "$out"' EXIT
cp /tmp/waybar-runtime.css "$out/bar.css" 2>/dev/null || : > "$out/bar.css"
for n in bar-menu pomodoro-panel; do
    cat > "$out/$n.py" <<OLD
#!/bin/bash
# The old panel: holds the lock and its pidfile until stopped.
exec 9> "\$XDG_RUNTIME_DIR/waybar-$n.lock"; flock -x 9
echo \$\$ > "\$XDG_RUNTIME_DIR/waybar-$n.pid"
sleep 60 9>&- & wait
OLD
    chmod +x "$out/$n.py"
done

WAYBAR_RUNTIME_CSS="$out/bar.css" SHOT_WAIT=0.2 SHOT_SETUP="
    pids() { for n in bar-menu pomodoro-panel; do echo -n \"\$(cat \$XDG_RUNTIME_DIR/waybar-\$n.pid 2>/dev/null || echo none) \"; done; }
    setsid -f '$out/bar-menu.py'; setsid -f '$out/pomodoro-panel.py'; sleep 0.5; echo \"old \$(pids)\" > '$out/log'
    '$repo/sway/scripts/panels-start.sh'; sleep 2.5; echo \"first \$(pids)\" >> '$out/log'
    for n in bar-menu pomodoro-panel; do m=\$(cat \$XDG_RUNTIME_DIR/waybar-\$n.pid); grep -qs desk-ui /proc/\$m/cmdline && echo \$n-is-desk-ui >> '$out/log'; done
    '$repo/sway/scripts/panels-start.sh'; sleep 2.5; echo \"second \$(pids)\" >> '$out/log'
    for p in \$(pids); do [ \"\$p\" != none ] && kill -0 \$p 2>/dev/null && echo alive \$p; done >> '$out/log'
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

read -r _ m1 p1 < <(grep '^first' "$out/log")
read -r _ m2 p2 < <(grep '^second' "$out/log")
alive=$(grep -c '^alive' "$out/log")
if [[ ${m1:-none} == none || ${p1:-none} == none ]]; then echo "FAIL: not started: $(cat "$out/log")"; exit 1; fi
for n in bar-menu pomodoro-panel; do
    grep -q "^$n-is-desk-ui" "$out/log" || { echo "FAIL: the old $n held on, so desk-ui didn't start: $(tr '\n' ';' < "$out/log")"; exit 1; }
done
if [[ $m1 == "$m2" || $p1 == "$p2" ]]; then echo "FAIL: not replaced on the second run: $(cat "$out/log")"; exit 1; fi
if (( alive != 2 )); then echo "FAIL: the new ones aren't running: $(cat "$out/log")"; exit 1; fi
echo "ok panels restart"
