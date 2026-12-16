"""The brightness menu's sun follows the level the way the bar's cell does:
the bar's format-icons, picked with waybar's own formula (percent divided
by 100 / number of icons, integer, capped at the last), so the menu and
the bar always show the same sun.
Run: uv run --with pytest pytest tests/test_level_icon.py
"""

import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "waybar/scripts"))

from levels import level_icon  # noqa: E402

SUNS = ["low", "mid", "high"]


def test_three_steps_like_waybar():
    assert [level_icon(SUNS, p) for p in (1, 32, 33, 65, 66, 99, 100)] == \
        ["low", "low", "mid", "mid", "high", "high", "high"]


def test_one_icon_or_none():
    assert level_icon(["sun"], 70) == "sun"
    assert level_icon("sun", 70) == "sun"
    assert level_icon([], 70) == ""
