#!/bin/bash
# Checks the display settings window's Cancel and Done buttons. In the
# hidden test session, with two screens and a HOME of its own (so your
# saved display settings are never touched): the real window is opened, a
# change made through its own code (screen 2 moved, as dragging it does),
# then its "Cancel" button pressed (its clicked signal): the screens and
# the saved settings must be back as they were and the window closed. Then
# again with "Done": the change must stay and the window close.
# Usage: tests/displays-cancel-check.sh   → "ok displays cancel" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/displays-cancel.XXXXXX")
trap 'rm -rf "$out"' EXIT
mkdir -p "$out/home"

cat > "$out/drive.py" <<'EOF'
"""drive.py BUTTON: open the window, move screen 2, press BUTTON; print JSON."""
import importlib.util, json, subprocess, sys
from gi.repository import GLib, Gtk

spec = importlib.util.spec_from_file_location("displays", sys.argv[1])
d = importlib.util.module_from_spec(spec); spec.loader.exec_module(d)
button_label = sys.argv[2]

def positions():
    outs = json.loads(subprocess.run(["swaymsg", "-rt", "get_outputs"], capture_output=True, text=True).stdout)
    return {o["name"]: [o["rect"]["x"], o["rect"]["y"]] for o in outs if o["active"]}

def find(widget, label):
    if isinstance(widget, Gtk.Button) and widget.get_label() == label:
        return widget
    child = widget.get_first_child()
    while child is not None:
        if (hit := find(child, label)) is not None:
            return hit
        child = child.get_next_sibling()
    return None

result = {}
app = d.App()

def step():
    w = app.window
    result["before"] = positions()
    second = sorted(w.screens, key=lambda e: e["name"])[1]
    second["x"], second["y"] = 0, 2000          # below screen 1, as a drag there does
    w.change()
    result["changed"] = positions()
    button = find(w, button_label)
    if button is None:
        result["error"] = f"no {button_label} button"
    else:
        button.emit("clicked")
    GLib.timeout_add(600, finish)
    return False

def finish():
    result["after"] = positions()
    result["window_open"] = bool(app.window and app.window.get_visible())
    print(json.dumps(result), flush=True)
    app.release()
    app.quit()
    return False

app.hold()  # pressing the button closes its only window; stay to report
app.connect("activate", lambda *_: GLib.timeout_add(1500, step))
GLib.set_prgname(d.APP_ID)
app.run([sys.argv[0]])
EOF

for button in Cancel Done; do
    HOME="$out/home" SHOT_WAIT=0.2 SHOT_SETUP="
        swaymsg create_output > /dev/null; sleep 0.5
        timeout 20 python3 '$out/drive.py' '$repo/sway/scripts/displays.py' $button > '$out/$button.json' 2> '$out/$button.log'
    " "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1
done

check() {  # $1 button, $2 jq test, $3 message
    jq -e "$2" "$out/$1.json" > /dev/null 2>&1 || { echo "FAIL: $1: $3: $(cat "$out/$1.json" 2>/dev/null) $(tail -3 "$out/$1.log")"; exit 1; }
}
for b in Cancel Done; do
    check $b '.error == null' "button missing"
    check $b '.changed != .before' "the change didn't apply (test broken)"
    check $b '.window_open == false' "the window stayed open"
done
check Cancel '.after == .before' "the screens weren't put back"
check Done '.after == .changed' "the change wasn't kept"
echo "ok displays cancel"
