"""Shared by bar-menu.py and pomodoro-panel.py: keep a bar cell in its hover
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
import subprocess
from pathlib import Path

RUNTIME_CSS = Path("/tmp/waybar-runtime.css")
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
                kept = kept.rstrip("\n") + (
                    f"\n{selector} {{ margin-top: 3px; margin-bottom: 3px; "
                    f"background-color: mix(@vitals-bg, @fg, 0.16); }} {mark}\n")
            if kept != text:
                with open(RUNTIME_CSS, "r+") as f:
                    f.write(kept)
                    f.truncate()
    except OSError:
        pass
