#!/bin/bash
# Checks the bar's menus each have a level slider: volume (the output menu),
# mic level (the mic menu) and brightness. Each starts at the device's level
# and sets it when moved; moving a muted mic's slider unmutes it. Drives the
# real menu (waybar/scripts/bar-menu.py) in the hidden test session, with
# stand-in pactl and brightnessctl that only record what they're asked, so
# the real volume, mic and screen are never touched.
# Usage: tests/menu-levels-check.sh   → "ok menu levels" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/menu-levels.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT
BURN_IN_POSITION=top "$here/dry-run.sh" "$out/dry" > /dev/null
mkdir "$out/bin"

# Speaker at 40%, mic at 55% and muted; set-* commands are only recorded.
cat > "$out/bin/pactl" <<PACTL
#!/bin/bash
case "\$*" in
  "-f json list sinks")
    echo '[{"name":"fake.sink","description":"Fake Speakers","mute":false,"properties":{},"ports":[],"active_port":null,"volume":{"front-left":{"value_percent":"40%"},"front-right":{"value_percent":"40%"}}}]' ;;
  "-f json list sources")
    echo '[{"name":"fake.mic","description":"Fake Mic","mute":true,"properties":{},"ports":[],"active_port":null,"volume":{"mono":{"value_percent":"55%"}}}]' ;;
  "get-default-sink") echo fake.sink ;;
  "get-default-source") echo fake.mic ;;
  "-f json list sink-inputs") echo '[]' ;;
  set-*) echo "\$*" >> "$out/log" ;;
esac
PACTL
cat > "$out/bin/brightnessctl" <<BRIGHT
#!/bin/bash
for a; do [[ \$a == set ]] && { echo "brightnessctl \$*" >> "$out/log"; exit 0; }; done
echo "amdgpu_bl1,backlight,80,80%,100"
BRIGHT
chmod +x "$out/bin/"*

cat > "$out/drive.py" <<DRIVE
import importlib.util
import sys
sys.path.insert(0, "$repo/waybar/scripts")   # bar_css, levels: next to the menu
spec =importlib.util.spec_from_file_location("bar_menu", "$repo/waybar/scripts/bar-menu.py")
menu = importlib.util.module_from_spec(spec)
spec.loader.exec_module(menu)
from gi.repository import GLib, Gtk

app = Gtk.Application(application_id=None)
report = open("$out/report", "w")
steps = [("out", 30), ("in", 20), ("light", 50)]


def activate(app):
    app.hold()
    panel = menu.Panel(app)

    def step(i):
        if i == len(steps):
            app.release()
            app.quit()
            return False
        direction, to = steps[i]
        panel.show_menu(direction)
        scale = getattr(panel, "scale", None)
        start = int(scale.get_value()) if scale and scale.get_root() else "none"
        print(direction, "start", start, file=report, flush=True)
        if start != "none":
            scale.set_value(to)
        GLib.timeout_add(300, step, i + 1)
        return False

    GLib.timeout_add(500, step, 0)


app.connect("activate", activate)
app.run([])
DRIVE

SHOT_WAIT=0.2 SHOT_SETUP="PATH='$out/bin':\$PATH WAYBAR_RUNTIME_CONFIG='$out/dry/waybar-runtime.jsonc' \
    timeout 20 python3 '$out/drive.py' > '$out/drive.log' 2>&1" \
    "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

fail=0
want() {
    grep -qxF "$1" "$2" 2>/dev/null \
        || { echo "FAIL: no '$1' in $(basename "$2"): $(tr '\n' ';' < "$2" 2>/dev/null)"; fail=1; }
}
want "out start 40" "$out/report"
want "in start 55" "$out/report"
want "light start 80" "$out/report"
want "set-sink-volume @DEFAULT_SINK@ 30%" "$out/log"
want "set-source-volume @DEFAULT_SOURCE@ 20%" "$out/log"
want "set-source-mute @DEFAULT_SOURCE@ 0" "$out/log"
want "brightnessctl -q -c backlight set 50%" "$out/log"
(( fail )) && { tail -5 "$out/drive.log" 2>/dev/null; exit 1; }
echo "ok menu levels"
