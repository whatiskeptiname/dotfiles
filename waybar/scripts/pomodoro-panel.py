#!/usr/bin/env python3
"""Small pomodoro panel, opened by right-clicking custom/pomodoro on the bar.

Shows the current timer with start/pause, skip and reset, plus the durations,
which it saves to ~/.config/waybar-pomodoro.conf. All timer logic stays in
pomodoro.sh; this only calls it (`info`, `toggle`, `skip`, `stop`).

It stays running, hidden, so a right-click shows it at once (starting Python
and GTK takes ~0.4 s): sway starts it with --daemon, and `pomodoro.sh panel`
sends SIGUSR1 to show or hide it (or starts it, shown, if it isn't running).
It's drawn with GTK's cairo renderer, which maps in a few ms and keeps it off
the GPUs.

It hides on Escape or on any click outside it: the window is a
transparent layer covering the whole output (bar included), with the panel
drawn in it, so a click anywhere else lands on the window and closes it right
away, like a popup menu. (Focus loss can't be used: sway hands an on-demand
layer surface focus when it maps and takes it straight back.)
"""

import fcntl
import json
import os
import re
import signal
import subprocess
import sys
import time
from ctypes import CDLL
from pathlib import Path

# A click that arrives while this is still starting (SIGUSR1's default is to
# kill) is remembered and shown once the window exists.
PENDING = []
signal.signal(signal.SIGUSR1, lambda *_: PENDING.append(True))

# gtk4-layer-shell has to be loaded before libwayland-client, i.e. before Gtk.
CDLL("libgtk4-layer-shell.so.0")
os.environ.setdefault("GSK_RENDERER", "cairo")

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gtk4LayerShell", "1.0")
from gi.repository import Gdk, GLib, Gtk, Gtk4LayerShell as LayerShell  # noqa: E402

from bar_css import POP_CSS, hold_lifted, replay_pop, theme_colors  # noqa: E402  (next to this script)

HERE = Path(__file__).resolve().parent
SCRIPT = HERE / "pomodoro.sh"
COLORS = HERE.parent / "colors" / "colors.dark.css"
RUNTIME_CONFIG = Path("/tmp/waybar-runtime.jsonc")  # written by burn-in.sh
CONF = Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config")) / "waybar-pomodoro.conf"
RUNTIME = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp"))
PIDFILE = RUNTIME / "waybar-pomodoro-panel.pid"
LOCKFILE = RUNTIME / "waybar-pomodoro-panel.lock"

# (key in pomodoro.sh / info, label, min, max, unit)
SETTINGS = [
    ("work", "Work", 1, 180, "min"),
    ("short", "Short break", 1, 60, "min"),
    ("long", "Long break", 1, 120, "min"),
    ("long_every", "Long break every", 2, 12, "sessions"),
]
SWITCHES = [
    ("sound", "Sound"),
    ("autostart", "Start work after a break"),
]


def running_pid():
    try:
        pid = int(PIDFILE.read_text())
        if b"pomodoro-panel" in Path(f"/proc/{pid}/cmdline").read_bytes():
            return pid
    except (OSError, ValueError):
        pass
    return None


def sh(*args):
    out = subprocess.run([str(SCRIPT), *args], capture_output=True, text=True)
    return out.stdout


def palette():
    colors = {"fg": "#acb0d0", "bg": "rgba(8, 8, 11, 0.95)", "inactive": "#787c99",
              "red": "#f7768e", "green": "#41a6b5", "yellow": "#e0af68", "blue": "#7aa2f7"}
    try:
        for name, value in re.findall(r"@define-color\s+([\w-]+)\s+([^;@]+);", COLORS.read_text()):
            colors[name] = value.strip()
    except OSError:
        pass
    # This boot's colours: the clock's for the timer, so the panel matches
    # the clock; the one for things you click for buttons and switches.
    theme = theme_colors()
    colors["accent"] = theme["clock"]
    colors["click"] = theme["click"]
    return colors


def bar_geometry():
    """(at_bottom, height) of the bar, from the config burn-in.sh generated."""
    try:
        text = RUNTIME_CONFIG.read_text()
    except OSError:
        return False, 30
    height = re.search(r'"height":\s*(\d+)', text)
    return '"position": "bottom"' in text, int(height.group(1)) if height else 30


CSS = """
window { background: transparent; }
.panel {
    background: rgba(22, 18, 38, 0.85);
    color: #ececf4;
    border-radius: 16px;
    border: 1px solid rgba(255, 255, 255, 0.10);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.25);
    padding: 14px 18px;
    font-family: 'Adwaita Sans', 'CaskaydiaCove Nerd Font Propo';
    font-weight: 600;
}
.phase { font-size: 13px; color: {inactive}; }
.time { font-size: 40px; color: {accent}; }
.time.work { color: {red}; }
.time.break { color: {green}; }
.time.paused { color: {inactive}; }
.time.ready { color: {yellow}; }
.dots { font-size: 16px; letter-spacing: 4px; color: {accent}; }
button {
    background: rgba(255, 255, 255, 0.06);
    color: {fg};
    border: none;
    border-radius: 10px;
    padding: 4px 12px;
    box-shadow: none;
    font-weight: 700;
}
button:hover { background: rgba(255, 255, 255, 0.12); }
button.primary { background: {click}; color: #161226; }
.setting { font-size: 12px; }
.unit { font-size: 11px; color: {inactive}; }
.hint { font-size: 10px; color: {inactive}; }
spinbutton { background: rgba(255, 255, 255, 0.06); border: none; border-radius: 8px; color: {fg}; }
spinbutton button { padding: 0 6px; background: transparent; }
switch { background: rgba(255, 255, 255, 0.12); border: none; }
switch:checked { background: {click}; }
switch slider { background: {fg}; }
separator { background: rgba(255, 255, 255, 0.08); margin: 4px 0; }
"""


class Panel(Gtk.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app, title="Pomodoro")
        self.loading = False

        LayerShell.init_for_window(self)
        LayerShell.set_namespace(self, "pomodoro-panel")
        LayerShell.set_layer(self, LayerShell.Layer.OVERLAY)
        # Exclusive, so Escape and typing in the fields work: sway takes an
        # on-demand surface's focus straight back.
        LayerShell.set_keyboard_mode(self, LayerShell.KeyboardMode.EXCLUSIVE)
        # Cover the whole output, bar included (-1 ignores its exclusive
        # zone), so every click outside the panel reaches us. The panel sits
        # centered just past the bar, whichever edge burn-in.sh put it on.
        for e in (LayerShell.Edge.TOP, LayerShell.Edge.BOTTOM,
                  LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT):
            LayerShell.set_anchor(self, e, True)
        LayerShell.set_exclusive_zone(self, -1)

        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(), self.provider, Gtk.STYLE_PROVIDER_PRIORITY_USER)

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        box.add_css_class("panel")
        box.set_size_request(280, -1)
        box.set_halign(Gtk.Align.CENTER)
        self.panel = box
        self.set_child(box)

        self.phase = Gtk.Label(css_classes=["phase"])
        self.time = Gtk.Label(css_classes=["time"])
        self.dots = Gtk.Label(css_classes=["dots"])
        for w in (self.phase, self.time, self.dots):
            box.append(w)

        buttons = Gtk.Box(spacing=6, halign=Gtk.Align.CENTER, margin_top=4)
        self.primary = Gtk.Button(css_classes=["primary"])
        self.primary.connect("clicked", lambda *_: self.act("toggle"))
        self.skip = Gtk.Button(label="󰒭 Skip", tooltip_text="End this phase now")
        self.skip.connect("clicked", lambda *_: self.act("skip"))
        self.reset = Gtk.Button(label="󰑓 Reset", tooltip_text="Stop and go back to the clock")
        self.reset.connect("clicked", lambda *_: self.act("stop"))
        for b in (self.primary, self.skip, self.reset):
            buttons.append(b)
        box.append(buttons)

        box.append(Gtk.Separator())

        grid = Gtk.Grid(column_spacing=8, row_spacing=6)
        self.spins = {}
        for row, (key, label, lo, hi, unit) in enumerate(SETTINGS):
            grid.attach(Gtk.Label(label=label, xalign=0, hexpand=True, css_classes=["setting"]), 0, row, 1, 1)
            spin = Gtk.SpinButton.new_with_range(lo, hi, 1)
            spin.connect("value-changed", self.save)
            grid.attach(spin, 1, row, 1, 1)
            grid.attach(Gtk.Label(label=unit, xalign=0, css_classes=["unit"]), 2, row, 1, 1)
            self.spins[key] = spin
        self.switches = {}
        for i, (key, label) in enumerate(SWITCHES, start=len(SETTINGS)):
            grid.attach(Gtk.Label(label=label, xalign=0, css_classes=["setting"]), 0, i, 2, 1)
            sw = Gtk.Switch(halign=Gtk.Align.END, valign=Gtk.Align.CENTER)
            sw.connect("notify::active", self.save)
            grid.attach(sw, 2, i, 1, 1)
            self.switches[key] = sw
        box.append(grid)
        box.append(Gtk.Label(label="New durations apply from the next phase",
                             css_classes=["hint"], margin_top=2))

        keys = Gtk.EventControllerKey()
        keys.connect("key-pressed", self.on_key)
        self.add_controller(keys)
        clicks = Gtk.GestureClick(button=0)  # any button
        clicks.connect("pressed", self.on_press)
        self.add_controller(clicks)
        # The pointer leaving the window means it went to another monitor.
        # The pointer leaving means it went to another monitor, but only once
        # it has been in: GTK also reports a leave when the layer appears
        # while the pointer is elsewhere, which would close it at once.
        motion = Gtk.EventControllerMotion()
        self.entered = False
        motion.connect("enter", lambda *_: setattr(self, "entered", True))
        motion.connect("leave", lambda *_: self.entered and self.hide_panel())
        self.add_controller(motion)
        self.connect("close-request", lambda *_: self.hide_panel() or True)
        # Keep the clock lifted while this is open (see bar_css.py).
        self.connect("map", lambda *_: hold_lifted("custom-pomodoro", "pomodoro-panel"))
        self.connect("unmap", lambda *_: hold_lifted(None, "pomodoro-panel"))
        self.ticker = None

    def toggle(self):
        if self.get_visible():
            self.hide_panel()
        else:
            self.show_panel()
        return True  # keep the signal handler

    def show_panel(self):
        # burn-in.sh may have moved the bar and changed the accent since.
        css = CSS
        for name, value in palette().items():
            css = css.replace("{" + name + "}", value)
        self.provider.load_from_string(css + POP_CSS)
        at_bottom, bar_height = bar_geometry()
        box = self.panel
        if at_bottom:
            box.set_valign(Gtk.Align.END)
            box.set_margin_top(0)
            box.set_margin_bottom(bar_height + 6)
        else:
            box.set_valign(Gtk.Align.START)
            box.set_margin_bottom(0)
            box.set_margin_top(bar_height + 6)

        info = self.refresh()
        self.loading = True
        for key, spin in self.spins.items():
            spin.set_value(info.get(key, spin.get_value()))
        for key, sw in self.switches.items():
            sw.set_active(bool(info.get(key, 0)))
        self.loading = False
        # The countdown ticks only while it's shown.
        if self.ticker is None:
            self.ticker = GLib.timeout_add(1000, lambda: self.refresh() is not None)
        self.entered = False
        self.present()
        replay_pop(self.panel, at_bottom)

    def hide_panel(self):
        for spin in self.spins.values():
            spin.update()  # commit a half-typed value
        if self.ticker is not None:
            GLib.source_remove(self.ticker)
            self.ticker = None
        self.set_visible(False)

    def refresh(self):
        try:
            info = json.loads(sh("info"))
        except json.JSONDecodeError:
            return {}
        phase, status = info["phase"], info["status"]
        secs = info["remaining"]
        self.time.set_text(f"{secs // 60:02d}:{secs % 60:02d}")

        names = {"work": f"Work session {info['count'] + 1}", "short": "Short break",
                 "long": "Long break", "idle": "Ready to focus"}
        text = names[phase]
        if status == "paused":
            text += " · paused"
        elif status == "ready":
            text = f"Break over · next: {names['work']}"
        self.phase.set_text(text)

        kind = {"running": "work" if phase == "work" else "break",
                "paused": "paused", "ready": "ready"}.get(status, "")
        self.time.set_css_classes(["time"] + ([kind] if kind else []))

        every = info["long_every"]
        filled = info["count"] % every
        if phase == "long":
            filled = every
        self.dots.set_text("●" * filled + "○" * (every - filled))

        self.primary.set_label({"running": "󰏤 Pause", "paused": "󰐊 Resume"}.get(status, "󰐊 Start"))
        self.skip.set_sensitive(phase != "idle")
        self.reset.set_sensitive(phase != "idle")
        return info

    def act(self, cmd):
        sh(cmd)
        self.refresh()

    def save(self, *_):
        if self.loading:
            return
        lines = [f"{k.upper()}={int(s.get_value())}" for k, s in self.spins.items()]
        lines += [f"{k.upper()}={int(s.get_active())}" for k, s in self.switches.items()]
        tmp = CONF.with_suffix(".tmp")
        tmp.write_text("# Written by waybar/scripts/pomodoro-panel.py\n" + "\n".join(lines) + "\n")
        tmp.replace(CONF)
        self.refresh()  # idle countdown shows the new work length
        subprocess.Popen(["pkill", "-RTMIN+9", "-x", "waybar"])

    def on_key(self, _ctl, keyval, *_):
        if keyval == Gdk.KEY_Escape:
            self.hide_panel()
            return True
        return False

    def on_press(self, _gesture, _n, x, y):
        hit = self.pick(x, y, Gtk.PickFlags.DEFAULT)
        if hit is None or not (hit == self.panel or hit.is_ancestor(self.panel)):
            self.hide_panel()

def main():
    daemon = "--daemon" in sys.argv[1:]
    # One copy only. If another holds the lock it's running or starting:
    # wait for its pidfile (written once it can take signals), then signal it.
    lock = open(LOCKFILE, "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        if not daemon:
            for _ in range(100):
                pid = running_pid()
                if pid:
                    os.kill(pid, signal.SIGUSR1)
                    break
                time.sleep(0.02)
        return 0

    try:
        gi.require_version("GLibUnix", "2.0")
        from gi.repository import GLibUnix
        add_signal = GLibUnix.signal_add
    except (ImportError, ValueError):
        add_signal = GLib.unix_signal_add

    app = Gtk.Application(application_id=None)

    def activate(app):
        app.hold()  # stay running while hidden
        panel = Panel(app)
        add_signal(GLib.PRIORITY_DEFAULT, signal.SIGUSR1, panel.toggle)
        PIDFILE.write_text(str(os.getpid()))  # now clicks can reach us
        if not daemon or PENDING:
            panel.show_panel()

    app.connect("activate", activate)
    add_signal(GLib.PRIORITY_DEFAULT, signal.SIGTERM, lambda: app.quit() or False)
    try:
        return app.run([])
    finally:
        hold_lifted(None, "pomodoro-panel")
        try:
            if PIDFILE.read_text() == str(os.getpid()):
                PIDFILE.unlink()
        except OSError:
            pass


if __name__ == "__main__":
    sys.exit(main())
