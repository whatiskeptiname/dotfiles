"""The bar's panels (sound/mic/brightness menu, pomodoro) pop in: a short
fade and scale from 96%, replayed every time they appear.
Run: uv run --with pytest pytest tests/test_panel_animation.py
"""

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "waybar/scripts"))

import bar_css  # noqa: E402


def test_pop_in_is_short_and_subtle():
    css = bar_css.POP_CSS
    assert "@keyframes pop-in" in css
    assert "opacity: 0" in css and "scale(0.96)" in css
    ms = int(re.search(r"animation: pop-in (\d+)ms", css).group(1))
    assert 0 < ms <= 200


def test_panels_use_it_each_time_they_show():
    for name in ("bar-menu.py", "pomodoro-panel.py"):
        src = (REPO / "waybar/scripts" / name).read_text()
        assert "POP_CSS" in src, f"{name} doesn't load the pop-in"
        assert "replay_pop(" in src, f"{name} doesn't replay it on showing"
