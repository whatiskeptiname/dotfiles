"""The bar's panels (sound/mic/brightness menu, pomodoro, the notification
centre) squeeze out of the bar: they start as a sliver at the bar's edge and grow to full size, fully
opaque all along, so SwayFX's blur behind them never shows ahead of the
panel. Replayed every time they appear. While the menu waits to learn
where the pointer is, it's shrunk to a speck, so no blurred area shows.
Run: uv run --with pytest pytest tests/test_panel_animation.py
"""

import re
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
# The squeeze, as desk-ui loads it (POP_CSS in rust/src/panel.rs).
POP_CSS = re.search(r'pub const POP_CSS: &str = "(.*?)";', (REPO / "rust/src/panel.rs").read_text(), re.S).group(1)


def keyframes(css, name):
    m = re.search(r"@keyframes " + name + r" \{(.*?)\n\}", css, re.S)
    assert m, f"no @keyframes {name}"
    return m.group(1)


def test_squeezes_out_of_the_bar_edge():
    css = POP_CSS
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
    m = re.search(r"\.panel\.placing \{([^}]*)\}", POP_CSS)
    assert m and re.search(r"transform: scale\(0\.0\d+\)", m.group(1)), "the menu shows while placing"


def test_panels_use_it_each_time_they_show():
    ui = (REPO / "rust/src/bin/desk-ui/ui.rs").read_text()
    assert re.search(r"fn stylesheet\(.*?panel::POP_CSS", ui, re.S), "ui::stylesheet doesn't add the squeeze"
    for name in ("rust/src/bin/desk-ui/menu.rs", "rust/src/bin/desk-ui/pomodoro.rs"):
        src = (REPO / name).read_text()
        assert "ui::stylesheet(CSS" in src, f"{name} doesn't load the squeeze"
        assert re.search(r"replay_pop\([^)]*at_bottom", src), f"{name} doesn't replay it from the bar's edge"


def test_notification_centre_squeezes_out_the_same_way():
    # swaync's panel can't run code, so its stylesheet plays the same squeeze
    # each time it's shown (GTK replays it whenever swaync shows the panel).
    css = (REPO / "swaync/style.css").read_text()
    assert keyframes(css, "squeeze-out") == keyframes(POP_CSS, "squeeze-out"), \
        "not the menus' squeeze"
    m = re.search(r"^\.control-center \{([^}]*)\}", css, re.M)
    assert m, "no .control-center rule"
    ms = re.search(r"animation: squeeze-out (\d+)ms", m.group(1))
    assert ms and 0 < int(ms.group(1)) <= 250, "the panel doesn't squeeze out"
    assert "transform-origin: top" in m.group(1), "doesn't grow from the top, under the bar"
