"""Tests for waybar/scripts/bar_css.py (this boot's colours, for displays.py).
Run: uv run --with pytest pytest tests/test_bar_css.py
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "waybar/scripts"))

import bar_css  # noqa: E402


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
