#!/usr/bin/python3
"""Checks that the cells whose content changes with their value keep one
width: volume (level icons, muted), mic (muted), brightness and battery
(level icons, plugged/full). Each state's text is built from the formats
burn-in.sh generates (mic: from mic.sh, fed a fake pactl) and measured with
Pango in the bar's font, tabular digits on, as GTK draws it. Nothing is
muted for real.

Usage: tests/cell-width-check.py   → "ok cell widths" or FAIL (exit 1)
System python3: needs gi (Pango), like tests/fake-mpris.py.
"""
import json, os, re, stat, subprocess, sys, tempfile
from pathlib import Path

import gi
gi.require_version("Pango", "1.0"); gi.require_version("PangoCairo", "1.0")
from gi.repository import Pango, PangoCairo

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
FONT = "Adwaita Sans, CaskaydiaCove Nerd Font Propo Semi-Bold 13px"   # style.css #waybar
CTX = PangoCairo.FontMap.get_default().create_context()


def width(markup):
    layout = Pango.Layout.new(CTX)
    layout.set_font_description(Pango.FontDescription.from_string(FONT))
    layout.set_markup(f"<span font_features='tnum'>{markup}</span>", -1)
    return layout.get_pixel_extents()[1].width


def load_config(tmp):
    subprocess.run([HERE / "dry-run.sh", tmp], check=True, stdout=subprocess.DEVNULL,
                   env=dict(os.environ, BURN_IN_POSITION="top"))
    # The config is JSON5 (comments, trailing commas): parsed through uv,
    # like tests/burn-in-check.sh does.
    out = subprocess.run(["uv", "run", "--quiet", "--with", "json5", "python", "-c",
                          "import json, json5, sys; print(json.dumps(json5.load(open(sys.argv[1]))))",
                          Path(tmp) / "waybar-runtime.jsonc"], check=True, capture_output=True, text=True).stdout
    return json.loads(out)


def icons(spec):
    if isinstance(spec, str):
        return [spec]
    if isinstance(spec, list):
        return spec
    return [i for v in spec.values() for i in icons(v)]


def mic_text(muted, level):
    """mic.sh's cell for a laptop mic, from a fake pactl."""
    with tempfile.TemporaryDirectory() as d:
        src = [{"name": "mic0", "description": "Internal Mic", "mute": muted,
                "properties": {"device.form_factor": "internal"}, "active_port": "analog-input-internal-mic",
                "volume": {"mono": {"value_percent": f"{level}%"}}}]
        Path(d, "sources.json").write_text(json.dumps(src))
        fake = Path(d, "pactl")
        fake.write_text(f'#!/bin/bash\ncase "$*" in\n  get-default-source) echo mic0;;\n'
                        f'  "-f json list sources") cat {d}/sources.json;;\n  subscribe) sleep 5;;\nesac\n')
        fake.chmod(fake.stat().st_mode | stat.S_IXUSR)
        out = subprocess.run(["timeout", "1", REPO / "waybar/scripts/mic.sh"], capture_output=True, text=True,
                             env=dict(os.environ, PATH=f"{d}:{os.environ['PATH']}")).stdout
        return json.loads(out.splitlines()[0])["text"]


def main():
    with tempfile.TemporaryDirectory() as tmp:
        cfg = load_config(tmp + "/dry")
    cells = {}
    pa = cfg["pulseaudio"]
    cells["volume"] = [pa[f].format(icon=i, volume=v) for f in ("format", "format-muted")
                       for i in icons(pa["format-icons"]) for v in (0, 5, 50, 100)]
    bl = cfg["backlight"]
    cells["brightness"] = [bl["format"].format(icon=i, percent=v) for i in icons(bl["format-icons"]) for v in (0, 5, 100)]
    bat = cfg["battery"]
    cells["battery"] = [bat[f].format(icon=i, capacity=v)
                        for f in ("format", "format-not-charging", "format-plugged", "format-full", "format-unknown")
                        for i in icons(bat["format-icons"]) for v in (5, 50, 100)]
    cells["mic"] = [mic_text(m, v) for m in (False, True) for v in (0, 5, 100)]
    bad = False
    for name, states in cells.items():
        widths = {}
        for s in states:
            widths.setdefault(width(s), s)
        if len(widths) > 1:
            bad = True
            print(f"FAIL: {name} cell changes width: " +
                  ", ".join(f"{w}px {re.sub('<[^>]+>', '', s)!r}" for w, s in sorted(widths.items())))
    if bad:
        sys.exit(1)
    print("ok cell widths")


main()
