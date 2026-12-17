"""The shadows around the panels (volume/mic/brightness menus, pomodoro),
the notifications and windows stay small. SwayFX blurs the shadow of a
layer panel as well (anything not fully transparent), so a big shadow is
a big frosted halo.
Run: uv run --with pytest pytest tests/test_shadows.py
"""

import re
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
FILES = ["rust/src/bin/desk-ui/menu.rs", "rust/src/bin/desk-ui/pomodoro.rs",
         "swaync/style.css", "swayosd/style.css"]
REACH = 5  # px: how far a shadow may reach past its box (offset + blur)


def shadows(text):
    """Every shadow layer in box-shadow / --notification-shadow values."""
    for value in re.findall(r"(?:box-shadow|--notification-shadow):\s*([^;]+);", text):
        if value.strip() == "none":
            continue
        for layer in re.split(r",\s*(?![^()]*\))", value):
            px = [float(n) for n in re.findall(r"(-?[\d.]+)px", layer)]
            yield layer.strip(), px


def test_panel_and_notification_shadows_are_small():
    for name in FILES:
        path = REPO / name
        if not path.exists():
            continue
        for layer, px in shadows(path.read_text()):
            x, y, blur = (px + [0, 0, 0])[:3]
            assert abs(y) + blur <= REACH and abs(x) + blur <= REACH, f"{name}: {layer}"


def test_window_shadow_is_small():
    fx = (REPO / "sway/scripts/fx.sh").read_text()
    radius = int(re.search(r"shadow_blur_radius (\d+)", fx).group(1))
    assert radius <= 6, f"SwayFX window shadow radius {radius}"
    # Faint: at most a quarter black.
    alpha = int(re.search(r"shadow_color '#[0-9a-fA-F]{6}([0-9a-fA-F]{2})'", fx).group(1), 16)
    assert alpha <= 0x40, f"SwayFX window shadow alpha {alpha / 255:.2f}"
    # Barely offset: 2px away from the bar.
    for dy in re.findall(r"shadow_offset 0 (-?\d+)", fx):
        assert abs(int(dy)) <= 2, f"SwayFX window shadow offset {dy}"
