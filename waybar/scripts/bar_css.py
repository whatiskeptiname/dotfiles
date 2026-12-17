"""Used by pomodoro-panel.py (desk-ui menu has its own, rust/src/panel.rs): keep a bar cell in its hover
look (lifted and lit, as in style.css) while the panel it opened is showing.

The panels are layers covering the whole output, bar included, so waybar
sees the pointer leave the cell and would drop it back down. This adds a
rule for the cell to the live stylesheet burn-in.sh generated, and removes
it when the panel closes; "reload_style_on_change" makes waybar restyle at
once. Written in place (same inode), under the lock click.sh and
battery-pulse.sh take for the same file.
"""

import fcntl
import json
import os
import re
import subprocess
from pathlib import Path

# Tests point this at a dry-run stylesheet (tests/nested-shot.sh).
RUNTIME_CSS = Path(os.environ.get("WAYBAR_RUNTIME_CSS", "/tmp/waybar-runtime.css"))

# This boot's colours, as burn-in.sh writes them into the stylesheet, and
# what to use when it can't be read.
THEME_LINES = {
    "look": r"^@define-color look (#[0-9a-fA-F]{6});$",
    "click": r"^@define-color click (#[0-9a-fA-F]{6});$",
    "clock": r"^#custom-pomodoro \{ color: (#[0-9a-fA-F]{6}); \}$",
}
THEME_FALLBACKS = {"look": "#7dcfa8", "click": "#c49cff", "clock": "#f0c674"}


def theme_colors(text=None):
    """{"look", "click", "clock"} colours of this boot, from the stylesheet
    text (read from RUNTIME_CSS when None); fallbacks for what's missing."""
    if text is None:
        try:
            text = RUNTIME_CSS.read_text()
        except OSError:
            text = ""
    out = {}
    for key, pattern in THEME_LINES.items():
        m = re.search(pattern, text, re.M)
        out[key] = m.group(1) if m else THEME_FALLBACKS[key]
    return out
CSS_LOCK = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "waybar-css.lock"


def focused_output():
    """The output sway has focused: where a panel opens, and (focus follows
    the mouse) the one whose bar was clicked. None if sway can't be asked."""
    try:
        out = subprocess.run(["swaymsg", "-t", "get_outputs", "-r"],
                             capture_output=True, text=True, timeout=1).stdout
        return next((o["name"] for o in json.loads(out) if o.get("focused")), None)
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return None


# The bar's panels (menus, pomodoro) squeeze out of the bar: a sliver at the
# bar's edge grows to full size with a slight overshoot. Fully opaque all
# along: SwayFX blurs behind whatever is drawn, so a fade would show the
# blurred area before the panel. While the menu waits to learn where the
# pointer is (the menus) it's a speck, so no blurred area shows then
# either (not invisible: GTK sends a window with nothing visible no
# pointer events).
POP_CSS = """
@keyframes squeeze-out {
    from { transform: scale(0.30, 0.06); }
    70%  { transform: scale(1.01, 1.03); }
    to   { transform: none; }
}
.panel.pop { animation: squeeze-out 180ms ease-out; }
.panel.pop.from-top { transform-origin: top; }
.panel.pop.from-bottom { transform-origin: bottom; }
.panel.placing { transform: scale(0.01); }
"""


def replay_pop(widget, at_bottom):
    """Play the squeeze (POP_CSS) again as the panel shows, out of the bar's
    edge (at_bottom: the bar is at the bottom). GTK starts a CSS animation
    when its class appears, so take the class off and put it back on the
    next turn of the main loop."""
    from gi.repository import GLib
    widget.remove_css_class("pop")
    widget.remove_css_class("from-top" if at_bottom else "from-bottom")
    widget.add_css_class("from-bottom" if at_bottom else "from-top")
    GLib.idle_add(lambda: widget.add_css_class("pop") or False)


def menu_start(pointer_x, menu_width, output_width, margin=10):
    """Left edge for a menu centred under the pointer, kept on screen."""
    left = round(pointer_x - menu_width / 2)
    return max(margin, min(left, output_width - menu_width - margin))


def controls_on_right(config):
    """Whether the controls pill (volume, mic, brightness) is on the right
    of the bar, in the config burn-in.sh generated (it flips per boot)."""
    return "group/pill-controls" in config.get("modules-right", [])


def hold_rule(selector, owner):
    """The rule holding a cell where hover puts it (style.css: rest 4px/4px,
    hover 2px/6px, with the hover highlight), tagged with its owner."""
    return (f"{selector} {{ margin-top: 2px; margin-bottom: 6px; "
            f"background-color: @hover-bg; }} /* held by {owner} */")


def hold_lifted(cell, owner):
    """Hold #cell lifted for owner (a panel's name), or release owner's hold
    (cell None). Only on the focused output's bar: waybar tags each bar's
    window with its output's name, and the other monitor's bar shouldn't
    move. Each owner has its own rule, so one panel never releases
    another's."""
    mark = f"/* held by {owner} */"
    output = focused_output() if cell else None
    selector = f"window#waybar.{output} #{cell}" if output else f"#{cell}"
    try:
        with open(CSS_LOCK, "w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            text = RUNTIME_CSS.read_text()
            kept = "\n".join(l for l in text.split("\n") if not l.endswith(mark))
            if cell:
                kept = kept.rstrip("\n") + "\n" + hold_rule(selector, owner) + "\n"
            if kept != text:
                with open(RUNTIME_CSS, "r+") as f:
                    f.write(kept)
                    f.truncate()
    except OSError:
        pass
