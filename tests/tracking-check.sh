#!/bin/bash
# Checks sway/scripts/tracking.sh (Mod+Shift+t): it stops every tracker
# that runs and says so (in a notification the panel doesn't keep), starts them again on the next press, says when
# none is installed, and is bound in sway/config. Stand-in systemctl and
# notify-send; nothing real is started or stopped.
# Usage: tests/tracking-check.sh   → "ok tracking" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
d=$(mktemp -d "${TMPDIR:-/tmp}/tracking-check.XXXXXX")
trap 'rm -rf "${d:?}"' EXIT
fail=0; no() { echo "FAIL: $*"; fail=1; }

mkdir -p "$d/bin" "$d/units"
# systemctl --user is-active|start|stop|cat UNIT...: a unit runs while
# $d/units/UNIT.on exists, and is installed while UNIT.installed does.
cat > "$d/bin/systemctl" <<'EOF'
#!/bin/bash
[ "$1" = --user ] && shift
cmd=$1; shift
echo "$cmd $*" >> "$UNITS/calls"
rc=0
for u in "$@"; do
    [[ $u == -* ]] && continue
    case $cmd in
        is-active) [ -e "$UNITS/$u.on" ] || rc=3 ;;
        cat) [ -e "$UNITS/$u.installed" ] || rc=1 ;;
        start) [ -e "$UNITS/$u.installed" ] && touch "$UNITS/$u.on" || rc=5 ;;
        stop) rm -f "$UNITS/$u.on" ;;
    esac
done
exit $rc
EOF
# shellcheck disable=SC2016  # written into the stand-in as it is
printf '#!/bin/bash\necho "$*" >> "$UNITS/notes"\n' > "$d/bin/notify-send"
chmod +x "$d/bin/"*
run() { PATH="$d/bin:$PATH" UNITS="$d/units" "$repo/sway/scripts/tracking.sh" > /dev/null 2>&1; }
note() { tail -1 "$d/units/notes" 2>/dev/null; }

touch "$d/units/aw-watcher-sway.service.installed" "$d/units/aw-watcher-sway.service.on"
touch "$d/units/aw-server.service.installed" "$d/units/aw-server.service.on"
run
[ -e "$d/units/aw-watcher-sway.service.on" ] && no "first press: the watcher still runs"
[ -e "$d/units/aw-server.service.on" ] || no "first press stopped the server: the dashboard should stay up"
[[ $(note) == *"Usage tracking off"* ]] || no "first press: no 'off' notification (got '$(note)')"
grep -qs '^disable\|^mask' "$d/units/calls" && no "it disables a unit: tracking should come back at login"
run
[ -e "$d/units/aw-watcher-sway.service.on" ] || no "second press: the watcher didn't start again"
[[ $(note) == *"Usage tracking on"* ]] || no "second press: no 'on' notification (got '$(note)')"

cp "$d/units/notes" "$d/all-notes"; rm -f "$d/units/"*
run
[[ $(note) == *"No tracker"* ]] || no "nothing installed: it didn't say so (got '$(note)')"
grep -qs '^start' "$d/units/calls" && no "nothing installed: it tried to start something"
cat "$d/units/notes" >> "$d/all-notes"
# Shown, not kept: the notification panel shouldn't fill with these.
grep -qv -e '-e \|--transient' "$d/all-notes" && no "a notification isn't transient, so the panel keeps it: $(grep -v -e '-e \|--transient' "$d/all-notes" | head -1)"

# shellcheck disable=SC2016  # a literal $mod
grep -qE '^\s*bindsym \$mod\+Shift\+t exec .*sway/scripts/tracking\.sh' "$repo/sway/config" || no "Mod+Shift+t isn't bound to tracking.sh"
grep -q 'Mod+Shift+t' "$repo/docs/keybindings.md" || no "docs/keybindings.md doesn't list Mod+Shift+t"
(( fail )) || echo "ok tracking"
exit $fail
