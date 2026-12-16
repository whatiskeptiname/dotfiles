"""The bar's panels (sound/mic/brightness menu, pomodoro) squeeze out of the
bar: they start as a sliver at the bar's edge and grow to full size, fully
opaque all along, so SwayFX's blur behind them never shows ahead of the
panel. Replayed every time they appear. While the menu waits to learn
where the pointer is, it's shrunk to a speck, so no blurred area shows.
Run: uv run --with pytest pytest tests/test_panel_animation.py
"""

import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO / "waybar/scripts"))

import bar_css  # noqa: E402


def keyframes(css, name):
    m = re.search(r"@keyframes " + name + r" \{(.*?)\n\}", css, re.S)
    assert m, f"no @keyframes {name}"
    return m.group(1)


def test_squeezes_out_of_the_bar_edge():
    css = bar_css.POP_CSS
    body = keyframes(css, "squeeze-out")
    assert "opacity" not in body, "a fade shows the blur behind the panel before the panel"
    first = re.search(r"from \{ transform: scale\(([\d.]+), ([\d.]+)\)", body)
    assert first and float(first.group(2)) <= 0.15, "doesn't start as a sliver"
    # Grows from whichever edge the bar is on.
    assert re.search(r"\.panel\.pop\.from-top \{[^}]*transform-origin: top", css)
    assert re.search(r"\.panel\.pop\.from-bottom \{[^}]*transform-origin: bottom", css)
    ms = int(re.search(r"animation: squeeze-out (\d+)ms", css).group(1))
    assert 0 < ms <= 250


def test_placing_is_a_speck():
    m = re.search(r"\.panel\.placing \{([^}]*)\}", bar_css.POP_CSS)
    assert m and re.search(r"transform: scale\(0\.0\d+\)", m.group(1)), "the menu shows while placing"


def test_panels_use_it_each_time_they_show():
    for name in ("rust/src/bin/desk-ui/menu.rs", "waybar/scripts/pomodoro-panel.py"):
        src = (REPO / name).read_text()
        assert "POP_CSS" in src, f"{name} doesn't load the squeeze"
        assert re.search(r"replay_pop\([^)]*at_bottom", src), f"{name} doesn't replay it from the bar's edge"
