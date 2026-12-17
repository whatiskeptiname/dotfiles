"""Tests for waybar/scripts/bar_css.py.
Run: uv run --with pytest pytest tests/test_bar_css.py
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "waybar/scripts"))

import bar_css  # noqa: E402


def test_hold_rule_matches_the_hover_lift():
    # A panel holds its cell exactly where hover puts it (style.css: rest
    # 4px/4px, hover 2px/6px), so the cell doesn't jump when the pointer
    # moves from the bar into the panel.
    rule = bar_css.hold_rule("#pulseaudio", "bar-menu")
    assert rule.startswith("#pulseaudio { ")
    assert "margin-top: 2px; margin-bottom: 6px;" in rule
    assert rule.endswith("/* held by bar-menu */")


def test_hold_rule_uses_no_removed_colours():
    # @vitals-bg is gone from style.css; referencing it breaks the stylesheet.
    assert "@vitals-bg" not in bar_css.hold_rule("#backlight", "x")


RUNTIME_LINES = (
    "@define-color look #8be4b8;\n"
    "@define-color click #d58be4;\n"
    "#custom-pomodoro { color: #e4d58b; }\n"
)
FALLBACKS = {"look": "#7dcfa8", "click": "#c49cff", "clock": "#f0c674"}


def test_theme_colors_reads_runtime_lines():
    assert bar_css.theme_colors(RUNTIME_LINES) == {
        "look": "#8be4b8", "click": "#d58be4", "clock": "#e4d58b"}


def test_theme_colors_fallbacks():
    assert bar_css.theme_colors("") == FALLBACKS


def test_theme_colors_ignores_other_rules():
    css = "#custom-pomodoro.work { color: #ffffff; }\n" + RUNTIME_LINES
    assert bar_css.theme_colors(css)["clock"] == "#e4d58b"


def test_theme_colors_against_dry_run(tmp_path):
    import re
    import subprocess
    repo = Path(__file__).resolve().parent.parent
    subprocess.run(["bash", str(repo / "sway/scripts/burn-in.sh")], check=True,
                   env={"PATH": "/usr/bin:/bin", "HOME": str(Path.home()),
                        "BURN_IN_DRY": str(tmp_path)}, capture_output=True)
    css = (tmp_path / "waybar-runtime.css").read_text()
    want = {
        "look": re.search(r"^@define-color look (#\w{6});$", css, re.M).group(1),
        "click": re.search(r"^@define-color click (#\w{6});$", css, re.M).group(1),
        "clock": re.search(r"^#custom-pomodoro \{ color: (#\w{6}); \}$", css, re.M).group(1),
    }
    assert bar_css.theme_colors(css) == want


def test_controls_on_right_when_their_pill_is_on_the_right():
    # desk-ui menu opens the sound/brightness menu under the controls pill.
    config = {"modules-left": ["group/pill-ws", "group/pill-system"],
              "modules-right": ["group/pill-media", "group/pill-controls", "group/pill-tray"]}
    assert bar_css.controls_on_right(config) is True


def test_controls_on_left_when_sides_are_flipped():
    config = {"modules-left": ["group/pill-tray", "group/pill-controls", "group/pill-media"],
              "modules-right": ["group/pill-system", "group/pill-ws"]}
    assert bar_css.controls_on_right(config) is False


def test_menu_opens_centred_under_the_pointer():
    # A 320px menu under a click at x=1000 on a 1706px-wide screen.
    assert bar_css.menu_start(1000, 320, 1706) == 840


def test_menu_stays_on_screen_near_the_edges():
    assert bar_css.menu_start(30, 320, 1706) == 10            # left edge
    assert bar_css.menu_start(1700, 320, 1706) == 1706 - 320 - 10  # right edge
