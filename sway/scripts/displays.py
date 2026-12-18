#!/usr/bin/env python3
"""Display settings for sway, laid out like Windows' Settings > Display.

  displays.py          open the window ($mod+Shift+p, the brightness menu,
                       or the notification when a screen is plugged in);
                       while it's open, close it
  displays.py --watch  stay running (started by the sway config): applies
                       "Show only on ..." when screens come and go, and
                       offers the window when a new screen is connected

The window shows the connected screens as boxes in their real arrangement.
Drag one to move it; on release it snaps against the others, edges
touching. Click one to pick it, then set its resolution, refresh rate,
scale, orientation and (where the screen has them) adaptive sync and HDR,
or turn it off. "Multiple displays" switches between extending across
every screen, duplicating screen 1 on the others (with wl-mirror) and
showing only on one. Every change applies at once and asks "Keep these
display settings?": unless kept within 7 s it goes back, as it does if the
window closes first. More changes meanwhile restart the 7 s, and going
back undoes them all, to the settings last kept.

Settings are remembered per screen (make, model and serial, so another
monitor on the same HDMI port gets its own) in ~/.local/state/displays.json,
and written as sway output lines to ~/.config/sway/outputs, which the sway
config includes. Which screens are off is applied by the watcher, not sway:
"Show only on the external screen" turns the laptop panel off only while
that screen is plugged in, and the panel comes back on when it's unplugged,
so you're never left with every screen off.
"""

import copy
import fcntl
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import threading
import time
import traceback
from pathlib import Path

HERE = Path(__file__).resolve().parent
STATE = Path.home() / ".local/state/displays.json"
OUTPUTS = Path.home() / ".config/sway/outputs"
COLORS = HERE.parent.parent / "waybar/colors/colors.dark.css"
# This boot's colours come from the bar's helper (waybar/scripts/bar_css.py,
# next to waybar's scripts); without it, the same defaults it uses.
sys.path.insert(0, str(HERE.parent.parent / "waybar/scripts"))
try:
    from bar_css import theme_colors
except ImportError:
    def theme_colors():
        return {"look": "#7dcfa8", "click": "#c49cff", "clock": "#f0c674"}
RUNTIME = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp"))
APP_ID = "dotfiles.Displays"
TABLET = HERE / "tablet.sh"
WAYVNC = Path.home() / ".config/wayvnc"  # tablet.sh's keys, password, quality
# Tablet quality: the same 1600×1068 layout at more pixels (Xiaomi Pad 8: 3200×2136).
QUALITIES = [("1600x1068", 1, "Fast · 1600 × 1068"),
             ("2400x1602", 1.5, "Balanced · 2400 × 1602"),
             ("3200x2136", 2, "Sharp · 3200 × 2136")]
KEEP_SECONDS = 7

SCALES = [1, 1.25, 1.5, 1.75, 2, 2.5, 3]
ORIENTATIONS = [("normal", "Landscape"), ("90", "Portrait"),
                ("180", "Landscape (flipped)"), ("270", "Portrait (flipped)")]
SIDEWAYS = {"90", "270", "flipped-90", "flipped-270"}


# ── sway ──────────────────────────────────────────────────────────────────

def swaymsg(*args):
    out = subprocess.run(["swaymsg", "-r", *args], capture_output=True, text=True)
    try:
        return json.loads(out.stdout)
    except ValueError:
        return []


def run(commands):
    """Run sway commands; returns the errors."""
    if not commands:
        return []
    result = swaymsg("; ".join(commands))
    return [r.get("error", "failed") for r in result if isinstance(r, dict) and not r.get("success")]


def ident(o):
    return f'{o["make"]} {o["model"]} {o["serial"]}'


def is_internal(name):
    return name.startswith(("eDP", "LVDS", "DSI"))


def load_state():
    try:
        state = json.loads(STATE.read_text())
    except (OSError, ValueError):
        state = {}
    state.setdefault("outputs", {})
    state.setdefault("disabled", [])
    return state


def entries():
    """The connected screens, laptop panel first, as editable dicts."""
    saved = load_state()["outputs"]
    result = []
    raw = sorted(swaymsg("-t", "get_outputs"), key=lambda o: (not is_internal(o["name"]), o["name"]))
    raw = [o for o in raw if not o.get("non_desktop")]
    # Two of the same monitor without serial numbers can't be told apart by
    # make/model/serial: those go by their port name instead.
    names = [ident(o) for o in raw]
    try:  # the tablet's virtual screen (tablet.sh)
        tablet = (RUNTIME / "tablet-output").read_text().strip()
    except OSError:
        tablet = None
    for o in raw:
        key = ident(o) if names.count(ident(o)) == 1 else o["name"]
        modes = sorted({(m["width"], m["height"], m["refresh"]) for m in o.get("modes", [])},
                       key=lambda m: (m[0] * m[1], m[2]), reverse=True)
        keep = saved.get(key, {})
        features = o.get("features", {})
        e = {
            "id": key, "name": o["name"], "active": o["active"],
            "internal": is_internal(o["name"]), "modes": modes,
            "label": "Built-in display" if is_internal(o["name"])
                     else "Tablet" if o["name"] == tablet
                     else " ".join(p for p in (o["make"], o["model"]) if p and p != "Unknown") or o["name"],
            "vrr": None, "hdr": None,
        }
        if o["active"] and o.get("current_mode"):
            c = o["current_mode"]
            e.update(mode=(c["width"], c["height"], c["refresh"]), scale=o["scale"],
                     transform=o["transform"], x=o["rect"]["x"], y=o["rect"]["y"])
            if features.get("adaptive_sync"):
                e["vrr"] = o.get("adaptive_sync_status") == "enabled"
            if features.get("hdr"):
                e["hdr"] = bool(o.get("hdr"))
        else:  # off: what it had last time, else its best mode at 100%
            e.update(mode=tuple(keep.get("mode") or (modes[0] if modes else (1920, 1080, 60000))),
                     scale=keep.get("scale", 1), transform=keep.get("transform", "normal"),
                     x=keep.get("x", 0), y=keep.get("y", 0))
            if features.get("adaptive_sync"):
                e["vrr"] = keep.get("vrr", False)
            if features.get("hdr"):
                e["hdr"] = keep.get("hdr", False)
        result.append(e)
    for n, e in enumerate(result, 1):
        e["number"] = n
    return result


def size(e):
    """Logical size: what the layout (and the arrangement view) uses."""
    w, h = e["mode"][:2]
    if e["transform"] in SIDEWAYS:
        w, h = h, w
    return int(w / e["scale"]), int(h / e["scale"])


def command(e):
    if not e["active"]:
        return f'output "{e["id"]}" disable'
    w, h, r = e["mode"]
    at = f"@{r / 1000:.3f}Hz" if r else ""
    cmd = (f'output "{e["id"]}" enable mode {w}x{h}{at} pos {e["x"]} {e["y"]}'
           f' scale {e["scale"]:g} transform {e["transform"]}')
    if e["vrr"] is not None:
        cmd += " adaptive_sync " + ("on" if e["vrr"] else "off")
    if e["hdr"] is not None:
        cmd += " hdr " + ("on" if e["hdr"] else "off")
    return cmd


def apply(screens):
    # Turn screens on before any off, so there's always one showing.
    on = [command(e) for e in screens if e["active"]]
    off = [command(e) for e in screens if not e["active"]]
    return run(on + off)


def save(screens, duplicate=None):
    state = load_state()
    if duplicate is not None:
        state["duplicate"] = duplicate
    connected = {e["id"] for e in screens}
    for e in screens:
        state["outputs"][e["id"]] = {k: e[k] for k in ("mode", "scale", "transform", "x", "y", "vrr", "hdr")}
    state["disabled"] = sorted((set(state["disabled"]) - connected)
                               | {e["id"] for e in screens if not e["active"]})
    STATE.parent.mkdir(parents=True, exist_ok=True)
    STATE.write_text(json.dumps(state, indent=1) + "\n")

    lines = ["# Written by ~/.config/sway/scripts/displays.py, the display settings",
             "# window ($mod+Shift+p). Changes made here are replaced the next time",
             "# you change a setting there. Which screens are off isn't kept here:",
             "# displays.py --watch applies that as screens are plugged in.", ""]
    for key, s in sorted(state["outputs"].items()):
        e = dict(s, id=key, active=True, mode=tuple(s["mode"]))
        lines.append(command(e).replace(" enable", "", 1))
    OUTPUTS.parent.mkdir(parents=True, exist_ok=True)
    OUTPUTS.write_text("\n".join(lines) + "\n")


# ── duplicating ───────────────────────────────────────────────────────────
# sway can't show one output on two screens, so "Duplicate" runs wl-mirror:
# a fullscreen window on each other screen showing a live copy of screen 1.

def mirrors():
    """The wl-mirror copies running now: {target output: (pid, source output)}."""
    found = {}
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            args = Path(f"/proc/{pid}/cmdline").read_bytes().decode().split("\0")[:-1]
        except (OSError, UnicodeDecodeError):
            continue
        if args and os.path.basename(args[0]) == "wl-mirror" and "--fullscreen-output" in args:
            found[args[args.index("--fullscreen-output") + 1]] = (int(pid), args[-1])
    return found


def sync_mirrors(screens):
    """Start or stop wl-mirror to match the Duplicate setting. The window and
    the watcher both call this, so it's locked against starting one twice."""
    with open(RUNTIME / "displays-mirror.lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        on = [e for e in screens if e["active"]]
        want = {}
        if load_state().get("duplicate") and len(on) > 1 and shutil.which("wl-mirror"):
            want = {e["name"]: on[0]["name"] for e in on[1:]}
        running = mirrors()
        for target, (pid, source) in running.items():
            if want.get(target) != source:
                try:
                    os.kill(pid, signal.SIGTERM)
                except OSError:
                    pass
        started = False
        for target, source in want.items():
            if running.get(target, (0, None))[1] != source:
                # setsid -f: it outlives the window and isn't left a zombie.
                subprocess.run(["setsid", "-f", "wl-mirror", "--fullscreen-output", target, source],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                started = True
        for _ in range(20 if started else 0):  # until it shows up, for the next caller
            if set(want) <= set(mirrors()):
                break
            time.sleep(0.05)


# ── arranging ─────────────────────────────────────────────────────────────

def overlaps(a, b):
    return a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3]


def snap(x, y, w, h, others):
    """Where to put a w×h screen dropped at x, y: the nearest spot touching
    another screen along an edge, without covering any of them. Top, bottom
    and centre lines pull it into line when they're close."""
    if not others:
        return 0, 0
    pull = 0.08 * max(w, h)
    candidates = []
    for ox, oy, ow, oh in others:
        for cx in (ox - w, ox + ow):  # left or right of it
            edge = min(64, h, oh)  # share at least this much edge, not just a corner
            cy = min(max(y, oy - h + edge), oy + oh - edge)
            for line in (oy, oy + oh - h, oy + (oh - h) // 2):
                if abs(cy - line) < pull:
                    cy = line
                    break
            candidates.append((cx, cy))
        for cy in (oy - h, oy + oh):  # above or below it
            edge = min(64, w, ow)
            cx = min(max(x, ox - w + edge), ox + ow - edge)
            for line in (ox, ox + ow - w, ox + (ow - w) // 2):
                if abs(cx - line) < pull:
                    cx = line
                    break
            candidates.append((cx, cy))
    free = [c for c in candidates if not any(overlaps((*c, w, h), o) for o in others)]
    if not free:
        return max(o[0] + o[2] for o in others), min(o[1] for o in others)
    return min(free, key=lambda c: (c[0] - x) ** 2 + (c[1] - y) ** 2)


def tidy(screens, moved=None):
    """Re-snap the moved screen (or any that now overlap after a size change)
    and shift everything so the layout starts at 0,0."""
    on = [e for e in screens if e["active"]]
    for e in on:
        others = [(o["x"], o["y"], *size(o)) for o in on if o is not e]
        rect = (e["x"], e["y"], *size(e))
        touching = any(overlaps((rect[0] - 1, rect[1] - 1, rect[2] + 2, rect[3] + 2), o) for o in others)
        if e is moved or any(overlaps(rect, o) for o in others) or (others and not touching):
            e["x"], e["y"] = snap(*rect, others)
    if on:
        dx, dy = min(e["x"] for e in on), min(e["y"] for e in on)
        for e in on:
            e["x"] -= dx
            e["y"] -= dy


# ── watcher ───────────────────────────────────────────────────────────────

def enforce(screens):
    """Turn screens on or off as last chosen, but never all of them."""
    disabled = set(load_state()["disabled"])
    want_on = [e for e in screens if e["id"] not in disabled]
    if not want_on and screens:
        want_on = [next((e for e in screens if e["internal"]), screens[0])]
    commands = []
    for e in screens:
        on = e in want_on
        if on != e["active"]:
            e["active"] = on
            commands.append(command(e))
    commands.sort(key=lambda c: c.endswith(" disable"))
    run(commands)


def offer(e):
    """Notification for a newly connected screen; its button opens the window."""
    w, h, r = e["mode"]
    body = f"{e['label']} ({e['name']}), {w}×{h} at {round(r / 1000)} Hz" if e["active"] \
        else f"{e['label']} ({e['name']}) is off"
    try:
        out = subprocess.run(["notify-send", "-a", "Displays", "-i", "video-display",
                              "-A", "open=Display settings", "Display connected", body],
                             capture_output=True, text=True, timeout=600).stdout
    except (OSError, subprocess.TimeoutExpired):
        return
    if out.strip() == "open":
        subprocess.Popen([sys.executable, str(Path(__file__).resolve())], start_new_session=True)


def watch():
    lock = open(RUNTIME / "displays-watch.lock", "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        return  # already running
    screens = entries()
    enforce(screens)
    sync_mirrors(screens)
    known = {e["id"] for e in screens}
    events = subprocess.Popen(["swaymsg", "-r", "-m", "-t", "subscribe", '["output"]'],
                              stdout=subprocess.PIPE, text=True)
    signal.signal(signal.SIGTERM, lambda *_: (events.kill(), sys.exit()))
    for _ in events.stdout:
        time.sleep(0.3)  # a plug-in comes as a burst of events
        screens = entries()
        enforce(screens)
        sync_mirrors(screens)
        now = {e["id"] for e in screens}
        try:  # the tablet's virtual screen (tablet.sh) has its own notification
            tablet = (RUNTIME / "tablet-output").read_text().strip()
        except OSError:
            tablet = None
        for e in screens:
            if e["id"] not in known and not e["internal"] and e["name"] != tablet:
                threading.Thread(target=offer, args=(e,), daemon=True).start()
        known = now


if "--watch" in sys.argv:
    watch()
    sys.exit()


# ── tablet screen (tablet.sh) ─────────────────────────────────────────────

def tablet_output():
    """The tablet's virtual screen while its stream runs, else None."""
    try:
        pid = int((RUNTIME / "tablet-wayvnc.pid").read_text())
        if Path(f"/proc/{pid}").exists():
            return (RUNTIME / "tablet-output").read_text().strip() or None
    except (OSError, ValueError):
        pass
    return None


def tablet_viewers(port=5900):
    """Who is watching the tablet stream now: the remote addresses connected
    to its port, from the kernel's TCP table (cheap enough to poll). IPv4
    only, as wayvnc listens (tablet.sh). Over USB, adb connects from 127.0.0.1."""
    try:
        lines = open("/proc/net/tcp").read().splitlines()[1:]
    except OSError:
        return []
    found = []
    for line in lines:
        local, remote, state = line.split()[1:4]
        if state == "01" and int(local.split(":")[1], 16) == port:  # 01: established
            found.append(socket.inet_ntoa(bytes.fromhex(remote.split(":")[0])[::-1]))
    return found


def tablet_usb():
    """The tablet over USB, from tablet.sh's watcher: "linked", "allow" (USB
    debugging not yet allowed on it), "stuck" (adb offline: needs a replug),
    or None (nothing plugged in)."""
    try:
        states = [line.split()[-1] for line in (RUNTIME / "tablet-usb").read_text().splitlines() if line.strip()]
    except OSError:
        return None
    return ("linked" if "device" in states else "allow" if "unauthorized" in states
            else "stuck" if "offline" in states else None)


def tablet_password():
    try:
        for line in (WAYVNC / "config").read_text().splitlines():
            if line.startswith("password="):
                return line[len("password="):]
    except OSError:
        pass
    return ""


def set_tablet_password(password):
    subprocess.run([str(TABLET), "setup"], timeout=30)  # keys and config on first use
    config = WAYVNC / "config"
    lines = [f"password={password}" if line.startswith("password=") else line
             for line in config.read_text().splitlines()]
    tmp = config.with_suffix(".tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as f:
        f.write("\n".join(lines) + "\n")
    tmp.replace(config)


def tablet_quality():
    values = {}
    try:
        for line in (WAYVNC / "tablet").read_text().splitlines():
            key, _, value = line.partition("=")
            values[key.strip()] = value.strip()
    except OSError:
        pass
    mode = values.get("MODE", QUALITIES[0][0])
    return next((i for i, q in enumerate(QUALITIES) if q[0] == mode), 0)


def local_address():
    """This laptop's address on the network (no packet is sent)."""
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.connect(("1.1.1.1", 9))
            return s.getsockname()[0]
    except OSError:
        return "this laptop's address"


# ── window ────────────────────────────────────────────────────────────────

# gtk4-layer-shell (for Identify's numbers) has to load before libwayland.
from ctypes import CDLL  # noqa: E402

CDLL("libgtk4-layer-shell.so.0")
os.environ.setdefault("GSK_RENDERER", "cairo")  # a plain window: no need to wake a GPU

import cairo  # noqa: E402
import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gtk4LayerShell", "1.0")
from gi.repository import Gdk, Gio, GLib, Gtk, Gtk4LayerShell as LayerShell  # noqa: E402


def palette():
    colors = {"fg": "#acb0d0", "inactive": "#787c99", "blue": "#7aa2f7"}
    try:
        for name, value in re.findall(r"@define-color\s+([\w-]+)\s+([^;@]+);", COLORS.read_text()):
            colors[name] = value.strip()
    except OSError:
        pass
    colors["accent"] = theme_colors()["click"]   # this boot's colour for things you click
    return colors


CSS = """
window.displays { background: rgba(22, 18, 38, 0.92); color: #ececf4; }
.displays * { font-family: 'Adwaita Sans', 'CaskaydiaCove Nerd Font Propo'; }
.heading { font-size: 20px; font-weight: 700; }
.hint { font-size: 12px; color: {inactive}; }
.section { font-size: 14px; font-weight: 700; margin-top: 6px; }
.row-label { font-size: 13px; }
.arrange { background: rgba(255, 255, 255, 0.04); border-radius: 12px; }
.banner { background: alpha({accent}, 0.22); border-radius: 10px; padding: 10px 14px; }
.error { color: #f7768e; font-size: 12px; }
button.suggested { background: {accent}; color: #161226; font-weight: 700; border-radius: 10px; }
.footer { padding: 10px 20px 14px 20px; border-top: 1px solid rgba(255, 255, 255, 0.08); }
.footer button { min-width: 84px; }
switch:checked { background: {accent}; }
window.identify-window { background: transparent; }
.identify { background: rgba(22, 18, 38, 0.92); color: #ececf4; border-radius: 24px;
            border: 2px solid {accent}; padding: 10px 56px;
            font-family: 'Adwaita Sans'; font-size: 140px; font-weight: 700; }
.identify-name { font-size: 18px; color: {inactive}; }
"""


def rgb(hexcolor):
    h = hexcolor.lstrip("#")
    return tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))


def rate(r):
    if not r:
        return "Automatic"
    return f"{r / 1000:.2f}".rstrip("0").rstrip(".") + " Hz"


class Window(Gtk.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app, title="Display settings", css_classes=["displays"])
        self.set_default_size(640, 700)
        self.colors = palette()
        Gtk.Settings.get_default().set_property("gtk-application-prefer-dark-theme", True)
        provider = Gtk.CssProvider()
        css = CSS
        for name, value in self.colors.items():
            css = css.replace("{" + name + "}", value)
        provider.load_from_string(css)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), provider,
                                                  Gtk.STYLE_PROVIDER_PRIORITY_USER)

        self.screens = entries()
        self.duplicate = bool(load_state().get("duplicate"))
        self.confirmed = copy.deepcopy((self.screens, self.duplicate))  # what Revert goes back to
        self.opened = copy.deepcopy(self.confirmed)  # what Cancel goes back to
        self.selected = next((e["id"] for e in self.screens if e["active"]), None)
        self.drag = None
        self.countdown = None
        self.view = None  # canvas transform, frozen while dragging

        outer = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER, vexpand=True)
        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        root.append(outer)
        # Always in view, below what scrolls: Cancel puts back the settings
        # the window opened with and closes it; Done keeps them and closes.
        footer = Gtk.Box(spacing=10, css_classes=["footer"])
        footer.append(Gtk.Box(hexpand=True))
        cancel = Gtk.Button(label="Cancel")
        cancel.connect("clicked", lambda *_: self.cancel())
        done = Gtk.Button(label="Done", css_classes=["suggested"])
        done.connect("clicked", lambda *_: self.done())
        footer.append(cancel)
        footer.append(done)
        root.append(footer)
        self.set_child(root)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10,
                      margin_top=18, margin_bottom=18, margin_start=20, margin_end=20)
        # Drag any empty part (background, headings, text) to move the
        # window, not just sway's title bar. Controls keep their own drags.
        handle = Gtk.WindowHandle(child=box)
        outer.set_child(handle)
        box.append(Gtk.Label(label="Display", xalign=0, css_classes=["heading"]))
        box.append(Gtk.Label(label="Drag the screens to arrange them. Click one to change its settings.",
                             xalign=0, wrap=True, css_classes=["hint"]))

        self.canvas = Gtk.DrawingArea(css_classes=["arrange"], content_height=230, hexpand=True)
        self.canvas.set_draw_func(self.draw)
        drag = Gtk.GestureDrag()
        drag.connect("drag-begin", self.on_drag_begin)
        drag.connect("drag-update", self.on_drag_update)
        drag.connect("drag-end", self.on_drag_end)
        self.canvas.add_controller(drag)
        box.append(self.canvas)

        row = Gtk.Box(spacing=10)
        identify = Gtk.Button(label="Identify")
        identify.connect("clicked", lambda *_: self.identify())
        row.append(identify)
        row.append(Gtk.Box(hexpand=True))
        self.multi_label = Gtk.Label(label="Multiple displays", css_classes=["row-label"])
        row.append(self.multi_label)
        self.multi_slot = Gtk.Box()
        row.append(self.multi_slot)
        box.append(row)

        self.mirror_hint = Gtk.Label(xalign=0, wrap=True, css_classes=["hint"], visible=False)
        box.append(self.mirror_hint)

        self.banner = Gtk.Revealer(transition_type=Gtk.RevealerTransitionType.SLIDE_DOWN)
        bbox = Gtk.Box(spacing=10, css_classes=["banner"])
        self.banner_text = Gtk.Label(xalign=0, hexpand=True, wrap=True)
        bbox.append(self.banner_text)
        revert = Gtk.Button(label="Revert")
        revert.connect("clicked", lambda *_: self.revert())
        keep = Gtk.Button(label="Keep changes", css_classes=["suggested"])
        keep.connect("clicked", lambda *_: self.keep())
        bbox.append(revert)
        bbox.append(keep)
        self.banner.set_child(bbox)
        box.append(self.banner)

        self.error = Gtk.Label(xalign=0, wrap=True, css_classes=["error"], visible=False)
        box.append(self.error)
        box.append(Gtk.Separator())
        self.settings = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        box.append(self.settings)
        box.append(Gtk.Separator())
        self.tablet = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        box.append(self.tablet)
        self.build_tablet()

        keys = Gtk.EventControllerKey()
        keys.connect("key-pressed", self.on_key)
        self.add_controller(keys)
        # Where the pointer is on the window (None: elsewhere), so a change
        # that shifts the screens can put it back there (keep_pointer). Kept
        # from motion events: on Wayland GDK can't be asked. Capture phase: it
        # sees moves during a drag on the arrangement too.
        self.pointer = None
        motion = Gtk.EventControllerMotion(propagation_phase=Gtk.PropagationPhase.CAPTURE)
        motion.connect("enter", lambda _c, x, y: setattr(self, "pointer", (x, y)))
        motion.connect("motion", lambda _c, x, y: setattr(self, "pointer", (x, y)))
        motion.connect("leave", lambda _c: setattr(self, "pointer", None))
        self.add_controller(motion)
        self.connect("close-request", self.on_close)
        self.subscribe()
        self.rebuild()

    # ── model ──
    def current(self):
        return next((e for e in self.screens if e["id"] == self.selected), None)

    def refresh(self):
        """Re-read sway (a screen came or went, or a change landed)."""
        self.refresh_pending = None
        if self.drag:
            return False
        fresh = entries()
        if {e["id"] for e in fresh} != {e["id"] for e in self.screens}:
            self.stop_countdown()  # plugged/unplugged: start over from what's there
            self.confirmed = copy.deepcopy((fresh, self.duplicate))
            self.opened = copy.deepcopy(self.confirmed)
        self.screens = fresh
        self.update_tablet()  # the stream may have stopped or started
        if self.current() is None:
            self.selected = next((e["id"] for e in fresh if e["active"]), fresh[0]["id"] if fresh else None)
        self.rebuild()
        return False

    def subscribe(self):
        self.refresh_pending = None
        self.events = Gio.Subprocess.new(["swaymsg", "-r", "-m", "-t", "subscribe", '["output", "workspace"]'],
                                         Gio.SubprocessFlags.STDOUT_PIPE)
        self.lines = Gio.DataInputStream.new(self.events.get_stdout_pipe())
        self.lines.read_line_async(GLib.PRIORITY_DEFAULT, None, self.on_event)

    def on_event(self, stream, result):
        try:
            line, _ = stream.read_line_finish_utf8(result)
        except GLib.Error:
            return
        if line is None:
            return
        try:
            event = json.loads(line)
        except ValueError:
            event = {}
        if "current" in event:  # a workspace event, not an output one
            if event.get("change") == "focus":
                self.follow((event.get("current") or {}).get("output"))
            stream.read_line_async(GLib.PRIORITY_DEFAULT, None, self.on_event)
            return
        if self.refresh_pending:
            GLib.source_remove(self.refresh_pending)
        self.refresh_pending = GLib.timeout_add(250, self.refresh)
        stream.read_line_async(GLib.PRIORITY_DEFAULT, None, self.on_event)

    def keep_pointer(self, at):
        """Moving screens shifts sway's layout under a pointer that stays at
        the same layout point, so it lands on another screen or window. Put it
        back where it was on this window (the window moves with its screen)."""
        if at is None:
            return
        tree = swaymsg("-t", "get_tree")
        stack = [tree] if isinstance(tree, dict) else []
        while stack:
            node = stack.pop()
            if node.get("app_id") == APP_ID:
                r, w = node["rect"], node["window_rect"]
                run([f"seat - cursor set {round(r['x'] + w['x'] + at[0])} {round(r['y'] + w['y'] + at[1])}"])
                return
            stack += node.get("nodes", []) + node.get("floating_nodes", [])

    def change(self):
        """Apply self.screens, then ask for it to be kept."""
        at = self.pointer
        save(self.screens, self.duplicate)  # first: the watcher reads it when sway reports the change
        errors = apply(self.screens)
        if self.duplicate and not shutil.which("wl-mirror"):
            errors.append("Duplicate needs wl-mirror: sudo dnf install wl-mirror")
        sync_mirrors(self.screens)
        self.error.set_visible(bool(errors))
        self.error.set_text("sway: " + "; ".join(errors) if errors else "")
        on = [e for e in self.screens if e["active"]]
        if self.duplicate and len(on) > 1:
            # The copy covers the other screens: keep this window on screen 1,
            # where you can see it (and the Keep button).
            run([f'[app_id="{APP_ID}"] move container to output "{on[0]["name"]}"',
                 f'[app_id="{APP_ID}"] focus'])
        self.keep_pointer(at)
        if not errors:
            self.start_countdown()
        elif not self.countdown:
            self.confirmed = copy.deepcopy((self.screens, self.duplicate))
        self.rebuild()

    def follow(self, output):
        """While a change waits for Keep, come along to the screen you switch
        to (sticky already keeps it on every workspace of its own), so the
        buttons stay in front of you. Not to the tablet's screen, which may
        not be watched."""
        if not self.countdown or not output or output == tablet_output():
            return
        if self.duplicate:  # the others show a copy of screen 1 over everything
            return
        run([f'[app_id="{APP_ID}"] move container to output "{output}"'])

    def start_countdown(self):
        self.stop_countdown()
        self.left = KEEP_SECONDS
        self.tick()
        self.countdown = GLib.timeout_add_seconds(1, self.tick)
        self.banner.set_reveal_child(True)

    def tick(self):
        if self.left <= 0:
            self.countdown = None
            self.revert()
            return False
        self.banner_text.set_markup(f"<b>Keep these display settings?</b>\n"
                                    f"Going back to the previous ones in {self.left} s.")
        self.left -= 1
        return True

    def stop_countdown(self):
        if self.countdown:
            GLib.source_remove(self.countdown)
        self.countdown = None
        self.banner.set_reveal_child(False)

    def keep(self):
        self.stop_countdown()
        self.confirmed = copy.deepcopy((self.screens, self.duplicate))

    def revert(self):
        at = self.pointer
        self.stop_countdown()
        self.screens, self.duplicate = copy.deepcopy(self.confirmed)
        save(self.screens, self.duplicate)
        apply(self.screens)
        sync_mirrors(self.screens)
        self.keep_pointer(at)
        self.rebuild()

    def cancel(self):
        """Put back the settings the window opened with, if anything changed
        since, and close."""
        self.stop_countdown()
        if (self.screens, self.duplicate) != self.opened:
            self.confirmed = copy.deepcopy(self.opened)
            self.revert()
        self.close()

    def done(self):
        """Keep the settings (a change waiting for Keep too) and close."""
        if self.countdown:
            self.keep()
        self.close()

    def on_close(self, *_):
        if self.countdown:
            self.revert()
        self.events.force_exit()
        return False

    def on_key(self, _ctl, keyval, _code, _state):
        if keyval == Gdk.KEY_Escape:
            self.close()
            return True
        return False

    # ── settings ──
    def rebuild(self):
        self.canvas.queue_draw()
        while (child := self.multi_slot.get_first_child()) is not None:
            self.multi_slot.remove(child)
        many = len(self.screens) > 1
        self.multi_label.set_visible(many)
        if many:
            first = self.screens[0]
            options = ["Extend these displays", f"Duplicate {first['number']}: {first['label']}"] \
                + [f"Show only on {e['number']}: {e['label']}" for e in self.screens]
            on = [e for e in self.screens if e["active"]]
            if len(on) > 1:
                pick = 1 if self.duplicate else 0
            else:
                pick = 2 + self.screens.index(on[0]) if on else 0
            self.multi_slot.append(self.dropdown(options, pick, self.on_multi))
        on = [e for e in self.screens if e["active"]]
        self.mirror_hint.set_visible(self.duplicate and len(on) > 1)
        if self.duplicate and len(on) > 1:
            many = len(on) > 2
            self.mirror_hint.set_text(
                f"Screen{'s' if many else ''} {', '.join(str(e['number']) for e in on[1:])}"
                f" show{'' if many else 's'} a copy of screen {on[0]['number']} ({on[0]['label']}),"
                " scaled to fit, with black bars if the shapes differ.")

        while (child := self.settings.get_first_child()) is not None:
            self.settings.remove(child)
        e = self.current()
        if e is None:
            self.settings.append(Gtk.Label(label="No screens found", css_classes=["hint"]))
            return
        self.settings.append(Gtk.Label(label=f"{e['number']}   {e['label']}", xalign=0,
                                       css_classes=["section"]))
        self.settings.append(Gtk.Label(label=f"{e['name']} · {e['id']}", xalign=0,
                                       css_classes=["hint"], selectable=True))

        last_on = e["active"] and sum(o["active"] for o in self.screens) == 1
        toggle = Gtk.Switch(active=e["active"], valign=Gtk.Align.CENTER, sensitive=not last_on)
        toggle.connect("notify::active", lambda s, _: self.set(e, "active", s.get_active()))
        self.add_row("Use this display", toggle,
                     "The only screen on can't be turned off" if last_on else None)
        if not e["active"]:
            return

        sizes = []
        for w, h, _ in e["modes"]:
            if (w, h) not in sizes:
                sizes.append((w, h))
        if e["mode"][:2] not in sizes:
            sizes.insert(0, e["mode"][:2])
        labels = [f"{w} × {h}" + ("  (Recommended)" if i == 0 else "") for i, (w, h) in enumerate(sizes)]
        self.add_row("Resolution", self.dropdown(
            labels, sizes.index(e["mode"][:2]), lambda i: self.set_size(e, sizes[i])))

        rates = sorted({r for w, h, r in e["modes"] if (w, h) == e["mode"][:2]} | {e["mode"][2]}, reverse=True)
        self.add_row("Refresh rate", self.dropdown(
            [rate(r) for r in rates], rates.index(e["mode"][2]),
            lambda i: self.set(e, "mode", (*e["mode"][:2], rates[i]))))

        scales = sorted(set(SCALES) | {e["scale"]})
        self.add_row("Scale", self.dropdown(
            [f"{s * 100:g}%" for s in scales], scales.index(e["scale"]),
            lambda i: self.set(e, "scale", scales[i])))

        turns = list(ORIENTATIONS)
        if e["transform"] not in dict(turns):
            turns.append((e["transform"], e["transform"].replace("-", " ").capitalize()))
        self.add_row("Orientation", self.dropdown(
            [label for _, label in turns], [t for t, _ in turns].index(e["transform"]),
            lambda i: self.set(e, "transform", turns[i][0])))

        if e["vrr"] is not None:
            vrr = Gtk.Switch(active=e["vrr"], valign=Gtk.Align.CENTER)
            vrr.connect("notify::active", lambda s, _: self.set(e, "vrr", s.get_active()))
            self.add_row("Adaptive sync", vrr, "Variable refresh rate (FreeSync / G-Sync)")
        if e["hdr"] is not None:
            hdr = Gtk.Switch(active=e["hdr"], valign=Gtk.Align.CENTER)
            hdr.connect("notify::active", lambda s, _: self.set(e, "hdr", s.get_active()))
            self.add_row("HDR", hdr)

    def dropdown(self, labels, selected, callback):
        dd = Gtk.DropDown.new_from_strings(labels)
        dd.set_selected(selected)
        dd.connect("notify::selected", lambda d, _: d.get_selected() != selected
                   and callback(d.get_selected()))
        return dd

    def add_row(self, label, widget, hint=None, into=None):
        row = Gtk.Box(spacing=12)
        text = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True, valign=Gtk.Align.CENTER)
        text.append(Gtk.Label(label=label, xalign=0, css_classes=["row-label"]))
        hint_label = None
        if hint is not None:  # (returned: "" makes one to fill in later)
            hint_label = Gtk.Label(label=hint, xalign=0, css_classes=["hint"])
            text.append(hint_label)
        row.append(text)
        if isinstance(widget, Gtk.DropDown):
            widget.set_size_request(240, -1)
        row.append(widget)
        (into or self.settings).append(row)
        return hint_label

    # ── tablet screen ──
    def build_tablet(self):
        t = self.tablet
        t.append(Gtk.Label(label="Tablet screen", xalign=0, css_classes=["section"]))
        t.append(Gtk.Label(label="An Android tablet as an extra screen over Wi-Fi or a USB cable, "
                                 "through a VNC app such as AVNC.",
                           xalign=0, wrap=True, css_classes=["hint"]))
        self.tablet_syncing = False
        self.tablet_switch = Gtk.Switch(valign=Gtk.Align.CENTER)
        self.tablet_switch.connect("notify::active", self.on_tablet_switch)
        self.add_row("Use the tablet as a screen", self.tablet_switch, into=t)
        self.tablet_link = Gtk.Label(xalign=1)
        self.add_row("Connected", self.tablet_link, "How the tablet is watching right now", into=t)
        self.tablet_link_text = None
        # Polled: a connection doesn't tell sway or a file. Every 2 s, until closed.
        GLib.timeout_add_seconds(2, self.update_tablet_link)

        self.tablet_address = Gtk.Label(selectable=True, xalign=1)
        self.add_row("Over Wi-Fi", self.tablet_address, "Address, port and username in AVNC", into=t)
        self.tablet_usb = Gtk.Label(label="127.0.0.1 : 5900   user tablet", selectable=True, xalign=1)
        self.tablet_usb_hint = self.add_row("Over USB", self.tablet_usb, "", into=t)
        # tablet.sh's USB watcher writes what's plugged in: show it as it changes.
        self.usb_monitor = Gio.File.new_for_path(str(RUNTIME / "tablet-usb")).monitor_file(Gio.FileMonitorFlags.WATCH_MOVES, None)
        self.usb_monitor.connect("changed", lambda *_: self.update_tablet())

        entry = Gtk.Box(spacing=6)
        self.tablet_password = Gtk.PasswordEntry(show_peek_icon=True, hexpand=True,
                                                 placeholder_text="Choose a password")
        self.tablet_password.set_text(tablet_password())
        self.tablet_password.connect("activate", lambda *_: self.save_tablet_password())
        save = Gtk.Button(label="Save")
        save.connect("clicked", lambda *_: self.save_tablet_password())
        entry.append(self.tablet_password)
        entry.append(save)
        entry.set_size_request(240, -1)
        self.add_row("Password", entry, "At least 6 characters. The eye shows it", into=t)
        self.tablet_message = Gtk.Label(xalign=0, wrap=True, css_classes=["hint"], visible=False)
        t.append(self.tablet_message)

        quality = Gtk.DropDown.new_from_strings([label for _, _, label in QUALITIES])
        quality.set_selected(tablet_quality())
        quality.connect("notify::selected", lambda d, _: self.set_tablet_quality(d.get_selected()))
        self.add_row("Quality", quality,
                     "The same layout with more pixels: sharper, but more Wi-Fi and CPU", into=t)
        self.update_tablet()

    def update_tablet(self):
        on = tablet_output() is not None
        self.tablet_syncing = True
        self.tablet_switch.set_active(on)
        self.tablet_syncing = False
        self.tablet_switch.set_sensitive(True)
        self.tablet_address.set_text(f"{local_address()} : 5900   user tablet")
        usb = tablet_usb() if on else None
        self.update_tablet_link()
        self.tablet_usb_hint.set_text(
            "Linked through the cable: connect in AVNC" if usb == "linked" else
            "Tap Allow on the tablet (Allow USB debugging?)" if usb == "allow" else
            "Stuck: replug, or try another cable (some charge but drop data)" if usb == "stuck" else
            "Plug the tablet in with USB debugging on (Developer options)" if on else
            "Plug the tablet in with USB debugging on, and turn the screen on")

    def update_tablet_link(self):
        if tablet_output() is None:
            text = "No (the tablet screen is off)"
        else:
            ways = sorted({"USB" if a == "127.0.0.1" else f"Wi-Fi ({a})" for a in tablet_viewers()})
            text = " and ".join(ways) if ways else "Not yet: connect in AVNC"
        if text != self.tablet_link_text:  # (only redraw when it changes)
            self.tablet_link_text = text
            self.tablet_link.set_text(text)
        return True

    def on_tablet_switch(self, switch, _param):
        if self.tablet_syncing:
            return
        switch.set_sensitive(False)  # until tablet.sh is done
        proc = Gio.Subprocess.new([str(TABLET), "on" if switch.get_active() else "off"],
                                  Gio.SubprocessFlags.NONE)
        proc.wait_async(None, lambda p, r: (p.wait_finish(r), self.update_tablet()))

    def show_tablet_message(self, text, error=False):
        self.tablet_message.set_text(text)
        self.tablet_message.set_css_classes(["error"] if error else ["hint"])
        self.tablet_message.set_visible(True)

    def save_tablet_password(self):
        password = self.tablet_password.get_text()
        if len(password) < 6:
            self.show_tablet_message("The password needs at least 6 characters.", error=True)
            return
        if password != password.strip() or "\n" in password:
            self.show_tablet_message("No spaces at the start or end, please.", error=True)
            return
        set_tablet_password(password)
        if tablet_output():
            # A new stream with the new password; the screen and its windows stay.
            Gio.Subprocess.new([str(TABLET), "restart"], Gio.SubprocessFlags.NONE)
            self.show_tablet_message("Saved. Connect the tablet again with the new password.")
        else:
            self.show_tablet_message("Saved.")

    def set_tablet_quality(self, index):
        mode, scale, _ = QUALITIES[index]
        WAYVNC.mkdir(mode=0o700, exist_ok=True)
        (WAYVNC / "tablet").write_text(
            "# Written by sway/scripts/displays.py: the tablet screen's quality\n"
            f"MODE={mode}\nSCALE={scale:g}\n")
        name = tablet_output()
        if name:  # on now: change it in place (the stream follows the new size)
            run([f'output "{name}" mode --custom {mode}@60Hz scale {scale:g}'])

    # Settings change on idle: rebuilding the page from inside a dropdown's
    # or switch's own signal would pull it out from under GTK.
    def set(self, e, key, value):
        GLib.idle_add(self.do_set, e["id"], key, value)

    def set_size(self, e, wh):
        rates = sorted((r for w, h, r in e["modes"] if (w, h) == wh), reverse=True)
        # Keep the refresh rate if this size has it, else the fastest.
        r = e["mode"][2] if e["mode"][2] in rates else (rates[0] if rates else 60000)
        self.set(e, "mode", (*wh, r))

    def do_set(self, key_id, key, value):
        e = next((o for o in self.screens if o["id"] == key_id), None)
        if e is None:
            return False
        e[key] = value
        if key == "active" and value:  # coming back: put it beside the others
            others = [o for o in self.screens if o["active"] and o is not e]
            if others:
                e["x"] = max(o["x"] + size(o)[0] for o in others)
                e["y"] = min(o["y"] for o in others)
        tidy(self.screens, moved=e if key == "active" else None)
        self.change()
        return False

    def on_multi(self, index):
        """0: extend, 1: duplicate screen 1 on the rest, 2 on: show only on one."""
        def do():
            only = index - 1 if index >= 2 else 0  # screen number, 0 for all
            self.duplicate = index == 1
            for n, e in enumerate(self.screens, 1):
                was = e["active"]
                e["active"] = not only or n == only
                if e["active"] and not was:
                    others = [o for o in self.screens if o["active"] and o is not e]
                    if others:
                        e["x"] = max(o["x"] + size(o)[0] for o in others)
                        e["y"] = min(o["y"] for o in others)
            if only:
                self.selected = self.screens[only - 1]["id"]
            tidy(self.screens)
            self.change()
            return False
        GLib.idle_add(do)

    # ── arrangement view ──
    def layout(self, width, height):
        boxes = []
        on = [e for e in self.screens if e["active"]]
        for e in on:
            boxes.append((e, e["x"], e["y"], *size(e)))
        # Screens that are off sit greyed to the right of the rest.
        x = max((b[1] + b[3] for b in boxes), default=0) + 200
        for e in self.screens:
            if not e["active"]:
                w, h = size(e)
                boxes.append((e, x, 0, w, h))
                x += w + 200
        if self.view is None or not self.drag:
            x0 = min(b[1] for b in boxes)
            y0 = min(b[2] for b in boxes)
            x1 = max(b[1] + b[3] for b in boxes)
            y1 = max(b[2] + b[4] for b in boxes)
            pad = 28
            k = min((width - 2 * pad) / max(x1 - x0, 1), (height - 2 * pad) / max(y1 - y0, 1))
            ox = (width - (x1 - x0) * k) / 2 - x0 * k
            oy = (height - (y1 - y0) * k) / 2 - y0 * k
            self.view = (k, ox, oy)
        return boxes

    def draw(self, _area, cr, width, height):
        if not self.screens:
            return
        boxes = self.layout(width, height)
        k, ox, oy = self.view
        accent, fg, dim = rgb(self.colors["accent"]), rgb(self.colors["fg"]), rgb(self.colors["inactive"])
        cr.select_font_face("CaskaydiaCove Nerd Font Propo", cairo.FONT_SLANT_NORMAL, cairo.FONT_WEIGHT_BOLD)
        for e, x, y, w, h in boxes:
            if self.drag and self.drag["id"] == e["id"]:
                x, y = self.drag["x"], self.drag["y"]
            rx, ry, rw, rh = ox + x * k + 2, oy + y * k + 2, w * k - 4, h * k - 4
            radius = min(8, rw / 4, rh / 4)
            cr.new_sub_path()
            cr.arc(rx + rw - radius, ry + radius, radius, -1.5708, 0)
            cr.arc(rx + rw - radius, ry + rh - radius, radius, 0, 1.5708)
            cr.arc(rx + radius, ry + rh - radius, radius, 1.5708, 3.1416)
            cr.arc(rx + radius, ry + radius, radius, 3.1416, 4.7124)
            cr.close_path()
            chosen = e["id"] == self.selected
            if not e["active"]:
                cr.set_source_rgba(*dim, 0.12)
            elif chosen:
                cr.set_source_rgba(*accent, 0.9)
            else:
                cr.set_source_rgba(*fg, 0.16)
            cr.fill_preserve()
            cr.set_line_width(2)
            if not e["active"]:
                cr.set_dash([5, 4])
            cr.set_source_rgba(*(accent if chosen else dim), 1)
            cr.stroke()
            cr.set_dash([])
            ink = (0.05, 0.05, 0.07) if chosen and e["active"] else (fg if e["active"] else dim)
            cr.set_source_rgb(*ink)
            number = str(e["number"])
            cr.set_font_size(min(rh * 0.42, 44))
            ext = cr.text_extents(number)
            cr.move_to(rx + (rw - ext.width) / 2 - ext.x_bearing, ry + rh / 2 + ext.height / 2 - 6)
            cr.show_text(number)
            cr.set_font_size(11)
            name = e["name"] + ("" if e["active"] else " (off)")
            ext = cr.text_extents(name)
            if ext.width < rw - 8:
                cr.move_to(rx + (rw - ext.width) / 2, ry + rh - 8)
                cr.show_text(name)

    def hit(self, px, py):
        if not self.view:
            return None
        k, ox, oy = self.view
        for e, x, y, w, h in reversed(self.layout(self.canvas.get_width(), self.canvas.get_height())):
            if ox + x * k <= px <= ox + (x + w) * k and oy + y * k <= py <= oy + (y + h) * k:
                return e
        return None

    def on_drag_begin(self, gesture, px, py):
        # Drags in here are the canvas's, also between the boxes: a near miss
        # on a screen mustn't move the window (the WindowHandle around it).
        gesture.set_state(Gtk.EventSequenceState.CLAIMED)
        e = self.hit(px, py)
        if e is None:
            return
        if e["id"] != self.selected:
            self.selected = e["id"]
            self.rebuild()
        if e["active"] and sum(o["active"] for o in self.screens) > 1:
            self.drag = {"id": e["id"], "x": e["x"], "y": e["y"], "x0": e["x"], "y0": e["y"]}

    def on_drag_update(self, _gesture, dx, dy):
        if self.drag:
            k = self.view[0]
            self.drag["x"] = self.drag["x0"] + dx / k
            self.drag["y"] = self.drag["y0"] + dy / k
            self.canvas.queue_draw()

    def on_drag_end(self, _gesture, dx, dy):
        if not self.drag:
            return
        d, self.drag = self.drag, None
        if abs(dx) < 3 and abs(dy) < 3:  # a click
            self.canvas.queue_draw()
            return
        e = self.current()
        e["x"], e["y"] = int(d["x"]), int(d["y"])
        tidy(self.screens, moved=e)
        self.change()

    # ── identify ──
    def identify(self):
        monitors = Gdk.Display.get_default().get_monitors()
        for i in range(monitors.get_n_items()):
            m = monitors.get_item(i)
            e = next((o for o in self.screens if o["name"] == m.get_connector()), None)
            if e is None or not e["active"]:
                continue
            win = Gtk.Window()
            LayerShell.init_for_window(win)
            LayerShell.set_namespace(win, "identify")
            LayerShell.set_layer(win, LayerShell.Layer.OVERLAY)
            LayerShell.set_monitor(win, m)
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, css_classes=["identify"])
            box.append(Gtk.Label(label=str(e["number"])))
            box.append(Gtk.Label(label=e["label"], css_classes=["identify-name"]))
            win.set_child(box)
            win.set_css_classes(["identify-window"])
            win.present()
            GLib.timeout_add(2500, lambda w=win: w.destroy() or False)


class App(Gtk.Application):
    def __init__(self):
        super().__init__(application_id=APP_ID)
        self.window = None

    def do_activate(self):
        # Mod+Shift+p while it's open closes it (undoing a change still
        # waiting for Keep, as closing always does).
        if self.window is not None and self.window.get_visible():
            self.window.close()
            return
        if self.window is None:
            try:
                self.window = Window(self)
            except Exception:
                # A half-built window would keep this instance alive, and
                # every later Mod+Shift+p would come back to it and fail
                # again: quit, so the next one starts afresh.
                traceback.print_exc()
                for w in self.get_windows():
                    w.destroy()
                self.quit()
                return
        self.window.present()
        # Open it on the screen in use, but never the tablet's: that one may
        # not be watched (or connected).
        outputs = [o for o in swaymsg("-t", "get_outputs") if o.get("active")]
        tablet = tablet_output()
        target = next((o["name"] for o in outputs if o.get("focused") and o["name"] != tablet), None) \
            or next((o["name"] for o in outputs if o["name"] != tablet), None)
        if not target:
            return
        tries = [20]

        def move():  # a new window reaches sway a moment after present()
            # Sticky (also a rule in sway/config): it stays in view on every
            # workspace, so a change waiting for Keep isn't left out of sight.
            errors = run([f'[app_id="{APP_ID}"] floating enable',
                          f'[app_id="{APP_ID}"] sticky enable',
                          f'[app_id="{APP_ID}"] move container to output "{target}"',
                          f'[app_id="{APP_ID}"] focus'])
            tries[0] -= 1
            return bool(errors) and tries[0] > 0
        GLib.timeout_add(50, move)


if __name__ == "__main__":
    GLib.set_prgname(APP_ID)  # sway's app_id, for the floating rule
    sys.exit(App().run([sys.argv[0]]))
