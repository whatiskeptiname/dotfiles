"""This boot's colours, as burn-in.sh writes them into the bar's stylesheet,
for sway/scripts/displays.py (the panels in desk-ui read them with
rust/src/panel.rs). Goes when displays.py moves to desk-ui.
"""

import os
import re
from pathlib import Path

# Tests point this at a dry-run stylesheet.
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
