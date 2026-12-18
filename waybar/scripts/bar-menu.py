#!/usr/bin/env python3
"""Small menus for the bar's audio and brightness cells, opened by clicking:
  volume cell      (bar-menu.sh out)    pick the sound output
  mic cell         (bar-menu.sh in)     pick the mic
  brightness cell  (bar-menu.sh light)  a brightness slider, and a button
                                        for the display settings window

The device lists show every output (or mic), each port as its own entry
where a device has several (laptop speakers / headphone jack), with the
active one marked. Picking one makes it the default; WirePlumber moves
whatever is playing or recording over to it. Icons follow the bar's: the
volume cell's format-icons in the waybar config, and the kinds in mic.sh.
The slider sets the screen brightness with brightnessctl as you drag,
scroll or use the arrow keys; it never goes below 1% (0% blanks the OLED).

It stays running, hidden, so a click shows it at once: starting Python and
GTK takes ~0.3 s, too slow for a menu. SIGUSR1 toggles the output menu,
SIGUSR2 the mic menu, SIGWINCH the brightness slider (bar-menu.sh sends
them, and starts this if it isn't running). It's drawn with GTK's cairo
renderer, which maps in ~2 ms and keeps it off the GPUs.

Like pomodoro-panel.py it's a transparent layer over the whole output, so a
click anywhere outside the menu (or Escape) hides it at once. It opens on
the focused output (sway's focus follows the mouse, so that's the one you
clicked), under the icon you clicked: sway reports where the pointer is
to a new surface only once it moves, so on opening the menu asks sway to
re-check what's under the (unmoved) pointer, which tells it. Until then
it's all but invisible; if no answer comes within 0.35 s it opens near the
end of the bar that holds these icons.
"""

import fcntl
import json
import os
import re
import signal
import subprocess
import sys
import threading
import time
from ctypes import CDLL
from pathlib import Path

# Which signal opens which menu (bar-menu.sh sends them).
SIGNALS = {"out": signal.SIGUSR1, "in": signal.SIGUSR2, "light": signal.SIGWINCH}
# A click that arrives while this is still starting (SIGUSR1/2's default is
# to kill) is remembered and shown once the window exists.
PENDING = []
for _menu, _sig in SIGNALS.items():
    signal.signal(_sig, lambda *_, m=_menu: PENDING.append(m))

# gtk4-layer-shell has to be loaded before libwayland-client, i.e. before Gtk.
CDLL("libgtk4-layer-shell.so.0")
os.environ.setdefault("GSK_RENDERER", "cairo")

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gtk4LayerShell", "1.0")
from gi.repository import Gdk, GLib, Gtk, Gtk4LayerShell as LayerShell  # noqa: E402

from bar_css import POP_CSS, controls_on_right, hold_lifted, menu_start, replay_pop, theme_colors  # noqa: E402  (next to this script)
from levels import level_icon  # noqa: E402  (next to this script)

HERE = Path(__file__).resolve().parent
COLORS = HERE.parent / "colors" / "colors.dark.css"
MIC_SCRIPT = HERE / "mic.sh"
RUNTIME_CONFIG = Path(os.environ.get("WAYBAR_RUNTIME_CONFIG", "/tmp/waybar-runtime.jsonc"))  # written by burn-in.sh
# The bar cell each menu belongs to (its CSS id).
CELLS = {"out": "pulseaudio", "in": "custom-mic", "light": "backlight"}
RUNTIME = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp"))
PIDFILE = RUNTIME / "waybar-bar-menu.pid"
LOCKFILE = RUNTIME / "waybar-bar-menu.lock"
WIDTH = 320
SIDE_MARGIN = 120  # from the bar's end: about where the audio icons sit

BT = "\U000f00af"
# The keys waybar's pulseaudio module matches against port name + form factor.
PORT_KEYS = ["headphone", "speaker", "hdmi", "headset", "hands-free", "portable", "car", "hifi", "phone"]
MIC_BADGES = {"laptop": "\U000f0322", "headset": "\U000f02ce", "bluetooth": BT,
              "webcam": "\U000f05a0", "usb": "\U000f0553", "share": "\U000f1483"}
# share-audio.sh's devices: share_sink is where apps heard in calls play,
# share_mix is internal, share_mic is your mic plus those apps.
SHARE_SCRIPT = HERE / "share-audio.sh"
DISPLAYS = HERE.parents[1] / "sway/scripts/displays.py"  # the display settings window
SHARE_SINK, SHARE_MIX, SHARE_MIC = "share_sink", "share_mix", "share_mic"
SHARE = "\U000f1483"
MIC = "\U000f036c"
VOLUME_ICONS = ["\U000f057f", "\U000f0580", "\U000f057e"]  # low, medium, high


def pactl(*args):
    return subprocess.run(["pactl", *args], capture_output=True, text=True).stdout.strip()


def strip_jsonc(text):
    """Drop // comments (outside strings) so json can parse the config."""
    out, i, n, in_str = [], 0, len(text), False
    while i < n:
        c = text[i]
        if in_str:
            out.append(c)
            if c == "\\":
                out.append(text[i + 1])
                i += 1
            elif c == '"':
                in_str = False
        elif c == '"':
            in_str = True
            out.append(c)
        elif text.startswith("//", i):
            i = text.find("\n", i)
            if i < 0:
                break
            continue
        else:
            out.append(c)
        i += 1
    return re.sub(r",(\s*[}\]])", r"\1", "".join(out))  # trailing commas


def bar_config():
    try:
        return json.loads(strip_jsonc(RUNTIME_CONFIG.read_text()))
    except (OSError, json.JSONDecodeError):
        return {}


def output_icon(icons, name, port, form_factor):
    """The icon waybar's volume cell would show for this output and port."""
    def pick(value):
        return value[-1] if isinstance(value, list) else value
    if name in icons:
        return pick(icons[name])
    key = (port + form_factor).lower()
    for k in PORT_KEYS:
        if k in key and k in icons:
            return pick(icons[k])
    return pick(icons.get("default", "\U000f057e"))


def mic_kinds():
    """The [source-name]=kind overrides listed in mic.sh."""
    try:
        return dict(re.findall(r"^\s*\[([^\]]+)\]=(\w+)", MIC_SCRIPT.read_text(), re.M))
    except OSError:
        return {}


def mic_kind(kinds, src, port):
    """Same rules as mic.sh."""
    props = src.get("properties", {})
    bus, ff = props.get("device.bus", ""), props.get("device.form_factor", "")
    if src["name"] in kinds:
        return kinds[src["name"]]
    if bus == "bluetooth" or src["name"].startswith("bluez"):
        return "bluetooth"
    if ff in ("headset", "hands-free", "headphone"):
        return "headset"
    if ff == "webcam" or re.search("webcam|camera", src.get("description", ""), re.I):
        return "webcam"
    if re.search("headset|headphone", port):
        return "headset"
    if ff == "internal" or "internal" in port:
        return "laptop"
    if bus == "usb":
        return "usb"
    if port == "analog-input-mic":
        return "headset"
    return "laptop"


def volume_percent(dev):
    """A device's volume in percent: its loudest channel (pactl -f json)."""
    levels = [int(str(ch.get("value_percent", "0")).rstrip("%") or 0)
              for ch in dev.get("volume", {}).values()]
    return max(levels, default=0)


def entries(direction):
    """([(label, icon, device, port or None, active)], muted, sharing, level)
    for outputs or mics; muted and level (percent) are the default device's,
    sharing whether share-audio.sh is on."""
    kind = "sinks" if direction == "out" else "sources"
    # Both pactl calls at once: each spends ~7 ms connecting.
    listing = subprocess.Popen(["pactl", "-f", "json", "list", kind],
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    default = pactl("get-default-sink" if direction == "out" else "get-default-source")
    try:
        devices = json.loads(listing.communicate()[0])
    except json.JSONDecodeError:
        devices = []
    icons = bar_config().get("pulseaudio", {}).get("format-icons", {})
    kinds = mic_kinds()
    result = []
    muted = any(dev.get("mute") for dev in devices if dev["name"] == default)
    level = next((volume_percent(dev) for dev in devices if dev["name"] == default), 0)
    names = {dev["name"] for dev in devices}
    sharing = (SHARE_SINK if direction == "out" else SHARE_MIC) in names
    for dev in devices:
        props = dev.get("properties", {})
        if dev["name"].endswith(".monitor") or props.get("device.class") == "monitor":
            continue
        if dev["name"] in (SHARE_SINK, SHARE_MIX):  # chosen per app instead, below
            continue
        ports = [p for p in dev.get("ports", []) if p.get("availability") != "not available"]
        port_names = {p["name"]: p.get("description", "") for p in dev.get("ports", [])}
        choices = [p["name"] for p in ports] if len(ports) > 1 else [dev.get("active_port") or ""]
        name = re.sub(r" (Analog|Digital)? ?(Stereo|Mono|Surround [\d.]+)\b.*$", "",
                      dev.get("description", dev["name"]))
        for port in choices:
            # Built-in sound: the port says more ("Speakers", "Headphones",
            # "Internal Microphone") than the controller's name does.
            if props.get("device.bus") == "pci" and port_names.get(port):
                label = port_names[port]
            else:
                label = name
            if direction == "out":
                icon = output_icon(icons, dev["name"], port, props.get("device.form_factor", ""))
                if dev["name"].startswith("bluez"):
                    icon += BT
            else:
                badge = MIC_BADGES.get(mic_kind(kinds, dev, port), "")
                icon = f'{MIC}<span font_size="60%" rise="-4pt">{badge}</span>'
            active = dev["name"] == default and (len(choices) == 1 or port == dev.get("active_port"))
            result.append((label, icon, dev["name"], port if len(choices) > 1 else None, active))
    return result, muted, sharing, level


def shared_streams():
    """[(stream index, label, heard in calls)] for what's playing now, minus
    share-audio.sh's own loopbacks."""
    sinks = subprocess.Popen(["pactl", "list", "short", "sinks"],
                             stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    out = subprocess.run(["pactl", "-f", "json", "list", "sink-inputs"],
                         capture_output=True, text=True).stdout
    share = next((line.split("\t")[0] for line in sinks.communicate()[0].splitlines()
                  if line.split("\t")[1:2] == [SHARE_SINK]), None)
    try:
        streams = json.loads(out)
    except json.JSONDecodeError:
        return []
    result = []
    for st in streams:
        props = st.get("properties", {})
        if props.get("node.name", "").startswith(("output.loopback", "input.loopback")):
            continue
        app = props.get("application.name") or props.get("application.process.binary") or "App"
        media = props.get("media.name", "")
        label = app if media in ("", "Playback", "playback", "audio stream") else f"{app} · {media}"
        result.append((st["index"], label, str(st.get("sink")) == share))
    return result


# Audio changes run off the GTK thread, one at a time, so a click never waits
# on pactl and the menu never freezes (sharing loads ~8 modules).
AUDIO_LOCK = threading.Lock()


def in_background(work, then=None):
    def run():
        with AUDIO_LOCK:
            work()
        if then:
            GLib.idle_add(lambda: then() and False)
    threading.Thread(target=run, daemon=True).start()


def set_sharing(on):
    subprocess.run([str(SHARE_SCRIPT), "on" if on else "off"],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=10)


def brightness():
    """The screen's brightness in percent (brightnessctl -m: dev,class,raw,pct%,max)."""
    out = subprocess.run(["brightnessctl", "-m", "-c", "backlight"],
                         capture_output=True, text=True).stdout.split(",")
    try:
        return int(out[3].rstrip("%\n"))
    except (IndexError, ValueError):
        return 50


def select(direction, device, port):
    kind = "sink" if direction == "out" else "source"
    if direction == "in" and device != SHARE_MIC:
        # Another mic while sharing: stop sharing first (it restores the
        # mic it replaced, then this picks the one asked for).
        if SHARE_MIC in pactl("list", "short", "sources"):
            set_sharing(False)
    if port:
        pactl(f"set-{kind}-port", device, port)
    pactl(f"set-default-{kind}", device)


def palette():
    colors = {"fg": "#acb0d0", "bg": "rgba(8, 8, 11, 0.95)", "inactive": "#787c99", "blue": "#7aa2f7"}
    try:
        for name, value in re.findall(r"@define-color\s+([\w-]+)\s+([^;@]+);", COLORS.read_text()):
            colors[name] = value.strip()
    except OSError:
        pass
    # This boot's colour for things you click: selected rows, switches, sliders.
    colors["accent"] = theme_colors()["click"]
    return colors


CSS = """
window { background: transparent; }
.panel {
    background: rgba(22, 18, 38, 0.85);
    color: #ececf4;
    border-radius: 16px;
    border: 1px solid rgba(255, 255, 255, 0.10);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.25);
    padding: 10px;
    font-family: 'Adwaita Sans', 'CaskaydiaCove Nerd Font Propo';
    font-weight: 600;
}
.title { font-size: 12px; color: {inactive}; margin: 0 6px 4px 6px; }
button {
    background: transparent;
    color: {fg};
    border: none;
    border-radius: 10px;
    padding: 6px 8px;
    box-shadow: none;
}
button:hover { background: rgba(255, 255, 255, 0.08); }
button.active { background: alpha({accent}, 0.22); }
.icon { font-size: 18px; min-width: 30px; }
switch { background: rgba(255, 255, 255, 0.12); border: none; }
switch:checked { background: {accent}; }
switch slider { background: {fg}; }
scale { min-width: 160px; }   /* stretches to fill; small enough that the menu stays WIDTH */
scale trough { min-height: 6px; border-radius: 3px; background: rgba(255, 255, 255, 0.12); }
scale highlight { border-radius: 3px; background: {accent}; }
scale slider { min-width: 16px; min-height: 16px; margin: -6px; border-radius: 8px;
               background: {fg}; box-shadow: none; border: none; }
.value { font-size: 12px; min-width: 40px; }
.name { font-size: 12px; }
.check { color: {accent}; }
.footer { font-size: 11px; color: {inactive}; }
separator { background: rgba(255, 255, 255, 0.08); margin: 4px 0; }
"""


class Panel(Gtk.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app, title="Audio")
        self.direction = "out"
        self.at_bottom = False  # where the bar is (show_menu)

        LayerShell.init_for_window(self)
        LayerShell.set_namespace(self, "bar-menu")
        LayerShell.set_layer(self, LayerShell.Layer.OVERLAY)
        # Exclusive, so Escape works: sway takes an on-demand surface's focus
        # straight back. Only while shown; hidden, the surface is unmapped.
        LayerShell.set_keyboard_mode(self, LayerShell.KeyboardMode.EXCLUSIVE)
        for e in (LayerShell.Edge.TOP, LayerShell.Edge.BOTTOM,
                  LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT):
            LayerShell.set_anchor(self, e, True)
        LayerShell.set_exclusive_zone(self, -1)

        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(), self.provider, Gtk.STYLE_PROVIDER_PRIORITY_USER)

        self.panel = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2,
                             css_classes=["panel"], halign=Gtk.Align.START)
        self.panel.set_size_request(WIDTH, -1)
        self.set_child(self.panel)

        keys = Gtk.EventControllerKey()
        keys.connect("key-pressed", self.on_key)
        self.add_controller(keys)
        clicks = Gtk.GestureClick(button=0)
        clicks.connect("pressed", self.on_press)
        self.add_controller(clicks)
        motion = Gtk.EventControllerMotion()
        # The pointer leaving means it went to another monitor, but only once
        # it has been in: GTK also reports a leave when the layer appears
        # while the pointer is elsewhere, which would close it at once.
        self.entered = False
        self.placing = False   # opened, waiting for the pointer's position
        self.pointer_x = None  # where the pointer was last seen on this layer
        motion.connect("enter", self.on_enter)
        motion.connect("motion", lambda _c, x, _y: setattr(self, "pointer_x", x))
        motion.connect("leave", lambda *_: self.entered and self.set_visible(False))
        self.connect("unmap", lambda *_: hold_lifted(None, "bar-menu"))
        self.add_controller(motion)

    def toggle(self, direction):
        if self.get_visible() and direction == self.direction:
            self.set_visible(False)
        else:
            self.show_menu(direction)
        return True  # keep the signal handler

    def show_menu(self, direction):
        self.direction = direction
        config = bar_config()  # burn-in.sh may have moved the bar since
        css = CSS
        for name, value in palette().items():
            css = css.replace("{" + name + "}", value)
        self.provider.load_from_string(css + POP_CSS)

        box = self.panel
        bar_height = int(config.get("height", 30))
        self.at_bottom = config.get("position") == "bottom"
        if self.at_bottom:
            box.set_valign(Gtk.Align.END)
            box.set_margin_top(0)
            box.set_margin_bottom(bar_height + 6)
        else:
            box.set_valign(Gtk.Align.START)
            box.set_margin_bottom(0)
            box.set_margin_top(bar_height + 6)

        while (child := box.get_first_child()) is not None:
            box.remove(child)
        box.append(Gtk.Label(label={"out": "Sound output", "in": "Microphone",
                                    "light": "Brightness"}[direction],
                             xalign=0, css_classes=["title"]))
        if direction == "light":
            self.build_slider(box)
        else:
            self.build_devices(box, direction)

        # Under the icon clicked (see the module docstring). Already open
        # (switching menus), the pointer's position is known: place it now.
        hold_lifted(CELLS[direction], "bar-menu")
        if self.get_visible() and self.pointer_x is not None:
            self.place(self.pointer_x)
            replay_pop(self.panel, self.at_bottom)
        else:
            self.place(None, config)
            # A faint speck until placed (POP_CSS's .placing), so no blurred
            # area shows; not invisible: GTK gives a window whose only
            # content is at opacity 0 no pointer events at all.
            self.panel.remove_css_class("pop")
            self.panel.add_css_class("placing")
            self.panel.set_opacity(0.01)
            self.placing = True
            self.entered = False
            self.pointer_x = None
            self.present()
            # Asked again every 30 ms: until sway has the new surface in
            # place, there's nothing under the pointer to tell.
            GLib.timeout_add(30, self.ask_pointer)
            GLib.timeout_add(350, self.stop_placing)
        self.scale.grab_focus()  # arrow keys adjust the level right away

    def build_level(self, box, level, lowest, icon_for, apply):
        """The level slider every menu has: an icon (icon_for(level), so it
        follows the slider), the slider (lowest to 100) and "N%". Dragging,
        scrolling or the arrow keys call apply(level), at most every 30 ms."""
        row = Gtk.Box(spacing=10, margin_start=6, margin_end=6, margin_top=4, margin_bottom=6)
        self.level_icon_for = icon_for
        self.apply_level_to = apply
        self.level_glyph = Gtk.Label(label=icon_for(level), css_classes=["icon"])
        row.append(self.level_glyph)
        self.scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, lowest, 100, 1)
        self.scale.set_value(min(level, 100))
        self.scale.set_draw_value(False)
        self.scale.set_hexpand(True)
        self.value = Gtk.Label(label=f"{level}%", xalign=1, css_classes=["value"])
        self.wanted = None
        self.scale.connect("value-changed", self.on_slide)
        row.append(self.scale)
        row.append(self.value)
        box.append(row)

    def build_slider(self, box):
        """The brightness menu: its slider (never below 1%: 0% blanks the
        OLED), then Display settings. The sun is the one the bar's cell
        shows for the level."""
        self.suns = bar_config().get("backlight", {}).get("format-icons", ["\U000f0599"])
        self.build_level(box, brightness(), 1, lambda level: level_icon(self.suns, level),
                         lambda level: subprocess.Popen(
                             ["brightnessctl", "-q", "-c", "backlight", "set", f"{level}%"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        box.append(Gtk.Separator())
        row = Gtk.Box(spacing=8)
        row.append(Gtk.Label(label="\U000f0379", css_classes=["icon"]))
        row.append(Gtk.Label(label="Display settings", xalign=0, hexpand=True, css_classes=["name"]))
        button = Gtk.Button(child=row)
        button.connect("clicked", self.on_displays)
        box.append(button)

    def on_displays(self, _button):
        self.set_visible(False)
        subprocess.Popen([str(DISPLAYS)], start_new_session=True,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def on_slide(self, scale):
        level = int(round(scale.get_value()))
        self.value.set_text(f"{level}%")
        if self.direction != "light" and level > 0 and self.mute.get_active():
            self.mute.set_active(False)   # turning it up unmutes (on_mute)
        self.level_glyph.set_text(self.level_icon_for(level))
        # Dragging fires this per pixel: apply the latest value at most
        # every 30 ms, without waiting on pactl / brightnessctl.
        if self.wanted is None:
            GLib.timeout_add(30, self.apply_level)
        self.wanted = level

    def apply_level(self):
        self.apply_level_to(self.wanted)
        self.wanted = None
        return False

    def build_devices(self, box, direction):
        items, muted, sharing, level = entries(direction)
        kind = "sink" if direction == "out" else "source"
        target = "@DEFAULT_SINK@" if kind == "sink" else "@DEFAULT_SOURCE@"
        self.muted_now = muted
        self.build_level(box, level, 0, self.audio_icon,
                         lambda level: subprocess.Popen(
                             ["pactl", f"set-{kind}-volume", target, f"{level}%"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        box.append(Gtk.Separator())
        if not items:
            box.append(Gtk.Label(label="No devices", css_classes=["footer"]))
        for label, icon, device, port, active in items:
            row = Gtk.Box(spacing=8)
            glyph = Gtk.Label(xalign=0.5, css_classes=["icon"])
            glyph.set_markup(icon)
            row.append(glyph)
            row.append(Gtk.Label(label=label, xalign=0, hexpand=True, css_classes=["name"],
                                 ellipsize=3, max_width_chars=34))  # 3 = Pango END
            row.append(Gtk.Label(label="\U000f012c" if active else "", css_classes=["check"]))
            button = Gtk.Button(child=row)
            if active:
                button.add_css_class("active")
            button.connect("clicked", self.on_pick, device, port)
            box.append(button)
        box.append(Gtk.Separator())

        # Mute switch for the active device; the menu stays open.
        row = Gtk.Box(spacing=8, margin_start=8, margin_end=8, margin_top=2, margin_bottom=2)
        self.mute_icon = Gtk.Label(css_classes=["icon"])
        row.append(self.mute_icon)
        row.append(Gtk.Label(label="Mute", xalign=0, hexpand=True, css_classes=["name"]))
        self.mute = Gtk.Switch(active=muted, valign=Gtk.Align.CENTER)
        self.mute.connect("notify::active", self.on_mute)
        row.append(self.mute)
        box.append(row)
        self.show_mute_icon(muted)

        if direction == "in":
            # Turn sharing on or off (share-audio.sh); the list then shows
            # (or drops) the "Mic + computer audio" mic.
            row = Gtk.Box(spacing=8, margin_start=8, margin_end=8, margin_top=2, margin_bottom=2)
            row.append(Gtk.Label(label=SHARE, css_classes=["icon"]))
            row.append(Gtk.Label(label="Share computer audio", xalign=0, hexpand=True,
                                 css_classes=["name"]))
            switch = Gtk.Switch(active=sharing, valign=Gtk.Align.CENTER)
            switch.connect("notify::active", self.on_share)
            row.append(switch)
            box.append(row)
        elif sharing:
            # Which apps the call hears: each one's stream on share_sink or not.
            box.append(Gtk.Separator())
            box.append(Gtk.Label(label="Heard in calls", xalign=0, css_classes=["title"]))
            streams = shared_streams()
            if not streams:
                box.append(Gtk.Label(label="Nothing playing", xalign=0, margin_start=8,
                                     css_classes=["footer"]))
            for index, label, shared in streams:
                row = Gtk.Box(spacing=8, margin_start=8, margin_end=8, margin_top=2, margin_bottom=2)
                row.append(Gtk.Label(label=SHARE if shared else "\U000f057e", css_classes=["icon"]))
                row.append(Gtk.Label(label=label, xalign=0, hexpand=True, css_classes=["name"],
                                     ellipsize=3, max_width_chars=30))
                switch = Gtk.Switch(active=shared, valign=Gtk.Align.CENTER)
                switch.connect("notify::active", self.on_stream_share, index, row.get_first_child())
                row.append(switch)
                box.append(row)

        settings = Gtk.Button(child=Gtk.Label(label="\U000f0493  Sound settings", xalign=0,
                                              css_classes=["footer"]))
        settings.connect("clicked", self.on_settings)
        box.append(settings)

    def audio_icon(self, level):
        """The volume slider's icon: the speaker's waves (as on the bar's
        cell) or a mic; crossed out while muted."""
        if self.direction == "out":
            return "\U000f075f" if self.muted_now else level_icon(VOLUME_ICONS, level)
        return "\U000f036d" if self.muted_now else MIC

    def show_mute_icon(self, muted):
        if self.direction == "out":
            self.mute_icon.set_text("\U000f075f" if muted else "\U000f057e")
        else:
            self.mute_icon.set_text("\U000f036d" if muted else "\U000f036c")

    def on_mute(self, switch, _param):
        kind = "sink" if self.direction == "out" else "source"
        target = "@DEFAULT_SINK@" if kind == "sink" else "@DEFAULT_SOURCE@"
        muted = switch.get_active()
        subprocess.Popen(["pactl", f"set-{kind}-mute", target, "1" if muted else "0"],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.show_mute_icon(muted)
        self.muted_now = muted
        self.level_glyph.set_text(self.audio_icon(int(round(self.scale.get_value()))))

    def on_share(self, switch, _param):
        on = switch.get_active()
        # Then list the new mic, if the menu is still open on it.
        in_background(lambda: set_sharing(on),
                      lambda: self.get_visible() and self.direction == "in" and self.show_menu("in"))

    def on_stream_share(self, switch, _param, index, icon):
        on = switch.get_active()
        subprocess.Popen(["pactl", "move-sink-input", str(index), SHARE_SINK if on else "@DEFAULT_SINK@"],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        icon.set_text(SHARE if on else "\U000f057e")

    def on_pick(self, _button, device, port):
        self.set_visible(False)
        direction = self.direction
        in_background(lambda: select(direction, device, port))

    def on_settings(self, *_):
        tab = "3" if self.direction == "out" else "4"
        subprocess.Popen(["pavucontrol", f"--tab={tab}"], start_new_session=True,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.set_visible(False)

    def place(self, x, config=None):
        """Centre the menu under x, or with x None, near the end of the bar
        that holds the audio icons (the fallback)."""
        box = self.panel
        if x is None:
            box.set_halign(Gtk.Align.END if controls_on_right(config or bar_config()) else Gtk.Align.START)
            box.set_margin_start(SIDE_MARGIN)
            box.set_margin_end(SIDE_MARGIN)
        else:
            box.set_halign(Gtk.Align.START)
            box.set_margin_start(menu_start(x, WIDTH, self.get_width()))
            box.set_margin_end(0)

    def ask_pointer(self):
        """Make sway re-check what's under the pointer without moving it, so
        this layer gets an enter event with the position (on_enter).
        Repeats while still placing."""
        if not self.placing:
            return False
        subprocess.Popen(["swaymsg", "seat - cursor move 0 0"],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return True

    def on_enter(self, _ctl, x, _y):
        self.entered = True
        self.pointer_x = x
        if self.placing:
            self.place(x)
            self.stop_placing()

    def stop_placing(self):
        if self.placing:
            self.placing = False
            self.panel.remove_css_class("placing")
            self.panel.set_opacity(1)
            replay_pop(self.panel, self.at_bottom)  # in place: squeeze out
        return False

    def on_key(self, _ctl, keyval, *_):
        if keyval == Gdk.KEY_Escape:
            self.set_visible(False)
            return True
        return False

    def on_press(self, _gesture, _n, x, y):
        hit = self.pick(x, y, Gtk.PickFlags.DEFAULT)
        if hit is None or not (hit == self.panel or hit.is_ancestor(self.panel)):
            self.set_visible(False)


def running_pid():
    """The pid of the running menu process, if any."""
    try:
        pid = int(PIDFILE.read_text())
        if b"bar-menu" in Path(f"/proc/{pid}/cmdline").read_bytes():
            return pid
    except (OSError, ValueError):
        pass
    return None


def main():
    arg = sys.argv[1] if len(sys.argv) > 1 else "--daemon"
    if arg == "--list":  # debugging: print what the menus would show
        print("light", brightness(), "%")
        for d in ("out", "in"):
            items, muted, sharing, level = entries(d)
            print(d, f"level {level}%")
            print(d, "sharing" if sharing else "not sharing")
            print(d, "muted" if muted else "not muted")
            for label, icon, device, port, active in items:
                print(d, "*" if active else " ", icon, label, "|", device, port or "")
        return 0
    if arg not in (*SIGNALS, "--daemon"):
        print("usage: bar-menu.py [out|in|light|--daemon|--list]", file=sys.stderr)
        return 1
    # One copy only. If another holds the lock it's running or starting:
    # wait for its pidfile (written once it can take signals), then signal it.
    lock = open(LOCKFILE, "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        if arg != "--daemon":
            for _ in range(100):
                pid = running_pid()
                if pid:
                    os.kill(pid, SIGNALS[arg])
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
        for menu, sig in SIGNALS.items():
            add_signal(GLib.PRIORITY_DEFAULT, sig, lambda m=menu: panel.toggle(m))
        PIDFILE.write_text(str(os.getpid()))  # now clicks can reach us
        wanted = PENDING[-1:] or ([arg] if arg != "--daemon" else [])
        if wanted:
            panel.show_menu(wanted[0])

    app.connect("activate", activate)
    add_signal(GLib.PRIORITY_DEFAULT, signal.SIGTERM, lambda: app.quit() or False)
    try:
        return app.run([])
    finally:
        hold_lifted(None, "bar-menu")
        try:
            if PIDFILE.read_text() == str(os.getpid()):
                PIDFILE.unlink()
        except OSError:
            pass


if __name__ == "__main__":
    sys.exit(main())
