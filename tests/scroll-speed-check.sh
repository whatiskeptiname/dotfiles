#!/bin/bash
# Checks sway/scripts/scroll-speed.sh, Mod+Ctrl+s: the touchpad's scrolling
# goes from normal to an eighth of the speed and back, read from sway each time, with a
# short popup that isn't kept in the notification panel. Stand-ins for
# swaymsg (a touchpad at a given speed; logs commands) and notify-send.
# Usage: tests/scroll-speed-check.sh   → "ok scroll speed" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/scroll-speed.XXXXXX")
trap 'rm -rf "${out:?}"' EXIT
mkdir -p "$out/bin"
cat > "$out/bin/swaymsg" <<STUB
#!/bin/bash
if [ "\$1" = -t ] && [ "\$2" = get_inputs ]; then
    if [ -f "$out/touchpad" ]; then
        echo '[{"type":"keyboard","scroll_factor":1.0},{"type":"touchpad","identifier":"1:2:Touchpad","scroll_factor":'"\$(cat "$out/touchpad")"'}]'
    else
        echo '[{"type":"keyboard","scroll_factor":1.0}]'
    fi
    exit 0
fi
echo "\$*" >> "$out/sway.log"
[[ "\$*" =~ scroll_factor\ ([0-9.]+) ]] && [ -f "$out/touchpad" ] && echo "\${BASH_REMATCH[1]}" > "$out/touchpad"
exit 0
STUB
cat > "$out/bin/notify-send" <<STUB
#!/bin/bash
echo "\$*" >> "$out/notify.log"
STUB
chmod +x "$out/bin/"*
s="$repo/sway/scripts/scroll-speed.sh"
run() { PATH="$out/bin:$PATH" "$s"; }

fail=0; no() { echo "FAIL: $*"; fail=1; }
echo 1.0 > "$out/touchpad"
run; [ "$(cat "$out/touchpad")" = 0.125 ] || no "from normal, the toggle didn't slow it to an eighth: $(cat "$out/touchpad")"
grep -q 'input type:touchpad scroll_factor 0.125' "$out/sway.log" || no "not set for the touchpads: $(cat "$out/sway.log")"
tail -1 "$out/notify.log" | grep -q 'Slow scrolling on' || no "no 'Slow scrolling on' popup: $(tail -1 "$out/notify.log")"
run; [ "$(cat "$out/touchpad")" = 1 ] || no "from slow, the toggle didn't go back to normal: $(cat "$out/touchpad")"
tail -1 "$out/notify.log" | grep -q 'Slow scrolling off' || no "no 'Slow scrolling off' popup: $(tail -1 "$out/notify.log")"
echo 0.5 > "$out/touchpad"
run; [ "$(cat "$out/touchpad")" = 1 ] || no "any other slow speed should go back to normal: $(cat "$out/touchpad")"
grep -v -q -E -- '(^| )-e ' "$out/notify.log" && no "a popup would stay in the notification panel: $(grep -v -E -- '(^| )-e ' "$out/notify.log")"
rm "$out/touchpad" "$out/sway.log"
run; [ -e "$out/sway.log" ] && no "with no touchpad it still changed sway: $(cat "$out/sway.log")"
tail -1 "$out/notify.log" | grep -q 'No touchpad' || no "with no touchpad, no popup saying so: $(tail -1 "$out/notify.log")"

# shellcheck disable=SC2016  # ($mod is sway's, not the shell's)
grep -q -E '^bindsym \$mod\+Control\+s exec ~/.config/sway/scripts/scroll-speed.sh' "$repo/sway/config" || no "no Mod+Ctrl+s binding in sway/config"
grep -q 'scroll_factor' "$repo/sway/config" && no "sway/config sets a scroll speed: the toggle starts from normal"
grep -q 'Mod+Ctrl+s' "$repo/docs/keybindings.md" || no "Mod+Ctrl+s isn't in docs/keybindings.md"
(( fail )) || echo "ok scroll speed"
exit $fail
