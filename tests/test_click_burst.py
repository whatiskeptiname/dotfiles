"""click.sh's animation rule across a burst of clicks on one cell.

GTK only replays a CSS animation when its name changes, so each click in
a burst must swap the cell's rule to the other of two identical copies
(click-jump-a / -b): leaving the rule as it was played the bounce for the
first click only (quick clicks on the clock swap date and time at once,
so a bounce that stops after one looks like the click wasn't taken).
Runs click.sh on a scratch stylesheet; no bar is touched.
"""
import os
import re
import subprocess
import time
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
CLICK = REPO / "waybar/scripts/click.sh"
STYLE = REPO / "waybar/style.css"


def click(tmp, *args):
    env = dict(os.environ, XDG_RUNTIME_DIR=str(tmp), WAYBAR_RUNTIME_CSS=str(tmp / "bar.css"),
               SWAYSOCK=str(tmp / "no-sway"))
    subprocess.run([str(CLICK), *args], env=env, check=True, timeout=5)


def rules(tmp, kind):
    return re.findall(r"#custom-pomodoro \{ animation: (\S+) .*/\* " + kind + r" \*/",
                      (tmp / "bar.css").read_text())


def test_each_click_in_a_burst_replays_the_bounce(tmp_path):
    (tmp_path / "bar.css").write_text("#x {}\n")
    click(tmp_path, "custom-pomodoro", "true")
    first = rules(tmp_path, "click-jump")
    time.sleep(0.15)
    click(tmp_path, "custom-pomodoro", "true")
    second = rules(tmp_path, "click-jump")
    assert len(first) == 1 and len(second) == 1, (first, second)
    assert first != second, f"the second click left the rule as it was: {second}"
    time.sleep(0.9)
    assert rules(tmp_path, "click-jump") == [], "the rule stayed after the burst"


def test_the_two_bounces_are_identical():
    css = STYLE.read_text()
    a = re.search(r"@keyframes click-jump-a \{(.*?)\n\}", css, re.S)
    b = re.search(r"@keyframes click-jump-b \{(.*?)\n\}", css, re.S)
    assert a and b, "click-jump-a and -b keyframes in style.css"
    assert a.group(1) == b.group(1)
