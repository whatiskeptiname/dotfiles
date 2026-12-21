"""Checks the files burn-in.sh writes in dry mode (see burn-in-check.sh).

Each argument is one run's directory. Checks that look at one run are
functions taking a Run; checks across all runs (that the shuffle really
varies) take the list. Prints "ok N runs" or the first failure, exit 1.
"""

import re
import sys
from pathlib import Path

import json5

MODULES = {
    "sway/workspaces", "custom/cpu", "memory", "custom/gpu", "disk", "battery",
    "custom/pomodoro",
    "custom/mpris-prev", "custom/mpris-now", "custom/mpris-next", "custom/cava",
    "custom/mic", "pulseaudio", "backlight", "custom/notification", "tray",
}


class Run:
    def __init__(self, path):
        self.path = Path(path)
        self.config = json5.loads((self.path / "waybar-runtime.jsonc").read_text())
        self.css = (self.path / "waybar-runtime.css").read_text()

    def placed(self):
        """Every module name on the bar, groups expanded, in order."""
        out = []

        def expand(name):
            if name.startswith("group/"):
                for m in self.config[name]["modules"]:
                    expand(m)
            else:
                out.append(name)

        for key in ("modules-left", "modules-center", "modules-right"):
            for name in self.config.get(key, []):
                expand(name)
        return out


def check_every_module_once(run):
    placed = run.placed()
    missing = MODULES - set(placed)
    extra = [m for m in set(placed) if placed.count(m) > 1 or m not in MODULES]
    assert not missing, f"missing modules: {sorted(missing)}"
    assert not extra, f"duplicated or unknown modules: {sorted(extra)}"


def check_position(run):
    assert run.config["position"] in ("top", "bottom"), run.config["position"]


def check_clock_colour_line(run):
    # desk-ui's panels (desk::panel::theme_colors) read the clock colour here.
    assert re.search(r"^#custom-pomodoro \{ color: #[0-9a-fA-F]{6}; \}$", run.css, re.M), \
        "no '#custom-pomodoro { color: #RRGGBB; }' line"


PILLS = {
    "group/pill-ws": {"sway/workspaces"},
    "group/pill-system": {"custom/cpu", "memory", "custom/gpu", "disk", "battery"},
    "group/pill-clock": {"custom/pomodoro"},
    "group/pill-media": {"custom/mpris-prev", "custom/mpris-now", "custom/mpris-next", "custom/cava"},
    "group/pill-controls": {"pulseaudio", "custom/mic", "backlight", "custom/notification"},
    "group/pill-tray": {"tray"},
}
INFO_SIDE = ["group/pill-ws", "group/pill-system"]                          # edge → clock
CONTROL_SIDE = ["group/pill-tray", "group/pill-controls", "group/pill-media"]  # edge → clock


def check_pill_groups(run):
    for name, members in PILLS.items():
        group = run.config[name]
        assert set(group["modules"]) == members, f"{name}: {group['modules']}"
        assert group.get("orientation") == "horizontal", f"{name} orientation"
    media = run.config["group/pill-media"]["modules"]
    assert media == ["custom/mpris-prev", "custom/mpris-now", "custom/mpris-next", "custom/cava"], media
    controls = run.config["group/pill-controls"]["modules"]
    assert controls[-1] == "custom/notification", controls
    i = controls.index("pulseaudio")
    assert controls[i + 1:i + 2] == ["custom/mic"], f"volume not directly left of mic: {controls}"


def check_bar_geometry(run):
    c = run.config
    got = (c.get("height"), c.get("spacing"), c.get("margin-left"), c.get("margin-right"))
    assert got == (46, 8, 10, 10), f"height/spacing/margins: {got}"


def check_sides(run):
    left, center, right = (run.config[k] for k in ("modules-left", "modules-center", "modules-right"))
    assert center == ["group/pill-clock"], center
    sides = {
        "unflipped": (INFO_SIDE, CONTROL_SIDE[::-1]),
        "flipped": (CONTROL_SIDE, INFO_SIDE[::-1]),
    }
    match = [k for k, (l, r) in sides.items() if (left, right) == (l, r)]
    assert match, f"unexpected sides: left={left} right={right}"
    run.side = match[0]


def check_no_underlines(run):
    assert "border-bottom-color" not in run.css, "underline colours still emitted"


def check_pill_margin_follows_position(run):
    rules = re.findall(r"^#pill-ws, #pill-system, #pill-clock, #pill-media, #pill-controls, #pill-tray "
                       r"\{ margin: ([0-9px ]+); \}$", run.css, re.M)
    want = "8px 0 4px 0" if run.config["position"] == "top" else "4px 0 8px 0"
    assert rules == [want], f"pill margin rules {rules}, want [{want!r}] for {run.config['position']}"


def check_click_jump_peaks_at_the_top(run):
    m = re.search(r"@keyframes click-jump-a \{(.*?)\n\}", run.css, re.S)
    assert m, "no click-jump keyframes"
    # Somewhere in it (after the press, see check_click_is_noticeable).
    assert re.search(r"\d+%\s*\{\s*margin-top: 0;\s*margin-bottom: 8px;", m.group(1)), m.group(1)


def theme(run):
    look = re.search(r"^@define-color look (#[0-9a-fA-F]{6});$", run.css, re.M)
    click = re.search(r"^@define-color click (#[0-9a-fA-F]{6});$", run.css, re.M)
    assert look and click, "missing '@define-color look/click #RRGGBB;' lines"
    return look.group(1), click.group(1)


def check_two_colours(run):
    look, click = theme(run)
    raw = (run.path / "waybar-runtime.jsonc").read_text()
    assert "@LOOK@" not in raw and "@CLICK@" not in raw, "placeholders left in config"
    # (each cell's own shade of these: check_cells_are_distinct)


def check_muted_is_greyed_by_opacity(run):
    m = re.search(r"#pulseaudio\.muted,\s*#pulseaudio\.zero,\s*#custom-mic\.muted,\s*"
                  r"#custom-mic\.zero\s*\{([^}]*)\}", run.css)
    assert m and "opacity: 0.45" in m.group(1) and "color" not in m.group(1), \
        "muted/zero cells must use opacity (icons carry their own colour)"


def check_font(run):
    m = re.search(r"^\* \{([^}]*)\}", run.css, re.M)
    assert m, "no * rule"
    assert "font-family: 'Adwaita Sans', 'CaskaydiaCove Nerd Font Propo';" in m.group(1), m.group(1)
    assert "font-size: 13px;" in m.group(1), m.group(1)


FIG = "\u2007"  # figure space: a blank exactly one (tabular) digit wide

# Values that change and must not resize their cell: the format key and the
# padded placeholder each must use.
FIXED_WIDTH = {
    ("memory", "format"): "{used:" + FIG + ">4.1f}G",
    ("disk", "format"): "{specific_free:" + FIG + ">5.1f}G",
    ("battery", "format"): "{capacity:" + FIG + ">3}%",
    ("battery", "format-plugged"): "{capacity:" + FIG + ">3}%",
    ("backlight", "format"): "{percent:" + FIG + ">3}%",
    ("pulseaudio", "format"): "{volume:" + FIG + ">3}%",
    ("pulseaudio", "format-bluetooth"): "{volume:" + FIG + ">3}%",
}


def check_numbers_keep_their_width(run):
    m = re.search(r"^\* \{([^}]*)\}", run.css, re.M)
    assert m and 'font-feature-settings: "tnum";' in m.group(1), "digits not tabular (tnum)"
    for (module, key), want in FIXED_WIDTH.items():
        fmt = run.config[module][key]
        assert want in fmt, f"{module} {key} not padded to a fixed width: {fmt!r}"
    assert run.config["disk"].get("unit") == "GB", "disk needs a fixed unit for specific_free"
    # The scrolling song title: same number of characters each step, so a
    # monospace font keeps it one width.
    m = re.search(r"#custom-mpris-now \{([^}]*)\}", run.css)
    assert m and "CaskaydiaCove Nerd Font Mono" in m.group(1), "song title not monospace"


def check_focused_workspace_tint(run):
    m = re.search(r"#workspaces button\.focused \{([^}]*)\}", run.css)
    assert m and "alpha(@look, 0.25)" in m.group(1), "focused workspace chip not tinted with look"


def check_launcher_theme(run):
    look, click = theme(run)
    rasi = (run.path / "ui-theme.rasi").read_text()
    # click-tint: the click colour at 28% (rasi can't fade a variable).
    assert rasi == f"* {{ look: {look}; click: {click}; click-tint: {click}47; }}\n", repr(rasi)


def check_notification_theme(run):
    look, click = theme(run)
    css = (run.path / "swaync-runtime.css").read_text()
    head = css.split("\n")[:2]
    assert head == [f"@define-color look {look};", f"@define-color click {click};"], head
    assert "border-radius: 16px" in css, "notification cards not rounded 16px"


def check_osd_theme(run):
    # The volume/brightness/mic popups (SwayOSD): this boot's colours, the
    # menus' card and slider.
    look, click = theme(run)
    path = run.path / "swayosd-runtime.css"
    assert path.exists(), "no swayosd-runtime.css"
    css = path.read_text()
    head = css.split("\n")[:2]
    assert head == [f"@define-color look {look};", f"@define-color click {click};"], head
    assert "background: @click;" in css, "OSD slider not in the click colour"
    assert "border-radius: 16px" in css, "OSD card not rounded like the menus"


def check_no_tooltip_shows_markup(run):
    # A built-in module without tooltip-format shows its format as the
    # tooltip, markup and all ("<span color=...>").
    for name in run.placed():
        mod = run.config.get(name, {})
        if name.startswith("custom/") or mod.get("tooltip") is False:
            continue
        if "<" in str(mod.get("format", "")):
            assert "tooltip-format" in mod, f"{name}: tooltip would show raw markup"
            assert "<" not in mod["tooltip-format"], f"{name}: markup in tooltip-format"


def hue_light(colour):
    import colorsys
    r, g, b = (int(colour[i:i + 2], 16) / 255 for i in (1, 3, 5))
    h, l, _s = colorsys.rgb_to_hls(r, g, b)
    return h * 360, l


def near(colour, family, degrees=20):
    (h1, l1), (h2, l2) = hue_light(colour), hue_light(family)
    return min(abs(h1 - h2), 360 - abs(h1 - h2)) <= degrees and abs(l1 - l2) <= 0.05


def icon_colour(fmt):
    m = re.search(r"<span color='(#[0-9a-fA-F]{6})'", fmt)
    assert m, f"no icon colour in {fmt!r}"
    return m.group(1)


SYSTEM_CELLS = ["custom/cpu", "custom/gpu", "memory", "disk", "battery"]
CONTROL_CELLS = ["pulseaudio", "backlight"]  # + the mic (mic.sh) and notifications (CSS)


def check_cells_are_distinct(run):
    # Each cell its own shade of its side's colour: a few degrees of hue
    # apart, the same lightness, so the side still reads as one family.
    look, click = theme(run)
    system = [icon_colour(run.config[m]["format"]) for m in SYSTEM_CELLS]
    assert len(set(system)) == len(system), f"system cells share colours: {system}"
    assert all(near(c, look) for c in system), f"system colours stray from {look}: {system}"
    note = re.search(r"#custom-notification \{ color: (#[0-9a-fA-F]{6}); \}", run.css)
    assert note, "notification icon colour not set per cell"
    controls = [icon_colour(run.config[m]["format"]) for m in CONTROL_CELLS] + [note.group(1)]
    assert len(set(controls)) == len(controls), f"control cells share colours: {controls}"
    assert all(near(c, click) for c in controls), f"control colours stray from {click}: {controls}"
    # ...and each sits on its own faint tile inside the pill.
    m = re.search(r"/\* Tiles \*/\n([^{]+)\{([^}]*)\}", run.css)
    assert m, "no cell tile rule"
    sel, body = m.group(1), m.group(2)
    for cell in ("#custom-cpu", "#memory", "#custom-gpu", "#disk", "#battery",
                 "#pulseaudio", "#custom-mic", "#backlight", "#custom-notification"):
        assert cell in sel, f"{cell} has no tile"
    assert "background-color: rgba(255, 255, 255, 0.05)" in body and "margin: 4px 2px" in body, body


def check_other_monitor_workspaces_marked(run):
    # With 2+ monitors, workspaces on an external monitor are little
    # monitors on every bar (waybar: all-outputs, .current_output, and each
    # bar's window carries its output's name): on the laptop screen's bar
    # the other monitors' workspaces, on another monitor's bar its own. A
    # hairline screen around the number (on its label) on a stand drawn
    # under it (two gradients in the button's background: neck and base),
    # instead of a plain box. The one showing on that monitor is in the
    # accent. Dry runs take eDP-1 as the laptop's screen.
    assert run.config["sway/workspaces"].get("all-outputs") is True, "bar doesn't list every monitor's workspaces"
    def rule(sel):
        m = re.search(re.escape(sel) + r" \{([^}]*)\}", run.css)
        assert m, f"no rule for {sel}"
        return m.group(1)
    def external(state="", sub=""):
        on_laptop = f"window#waybar.eDP-1 #workspaces button{state}:not(.current_output){sub}"
        on_other = f"window#waybar:not(.eDP-1) #workspaces button{state}.current_output{sub}"
        m = re.search(re.escape(on_laptop) + r",\s*" + re.escape(on_other) + r" \{([^}]*)\}", run.css)
        assert m, f"button{state}{sub}: no rule marking external workspaces on both bars"
        return m.group(1)
    assert "@BUILTIN@" not in run.css, "burn-in.sh left @BUILTIN@ in the CSS"
    button = external()
    assert "box-shadow: none" in button, "still a plain box around the whole chip"
    assert button.count("linear-gradient") == 2 and "center bottom" in button \
        and "no-repeat" in button, "no stand under the screen"
    # A small stand: the neck at most 3px tall, the base at most 6px wide,
    # leaving the screen nearly the height of the other chips.
    sizes = re.search(r"background-size: (\d+)px (\d+)px, (\d+)px (\d+)px", button)
    assert sizes and int(sizes.group(2)) <= 3 and int(sizes.group(3)) <= 6, "the stand is too big"
    pad = re.search(r"padding: (\d+)(?:px)? 0 (\d+)px 0", button)
    assert pad and int(pad.group(1)) == 0 and int(pad.group(2)) <= 3, "the screen is shorter than the other chips"
    screen = external(sub=" label")
    # Shaped like the other chips: the same corner radius.
    chip = rule("#workspaces button")
    radius = re.search(r"border-radius: (\d+)px", chip).group(1)
    assert f"border-radius: {radius}px" in screen, f"the screen's corners aren't the chips' {radius}px"
    assert "inset 0 0 0 1px" in screen, "no screen outline around the number"
    assert "min-width" in screen, "the screen isn't as wide as the other chips"
    showing = external(".visible", " label")
    assert "@look" in showing, "the workspace showing on another monitor isn't outlined in the accent"
    # Filled like this monitor's active chip only while that monitor has
    # the focus (the pointer is there), as this monitor's chip is.
    assert "background-color" not in showing, "filled even while the focus is on this monitor"
    fill = re.search(r"background(?:-color)?: (alpha\(@look, [\d.]+\))", rule("#workspaces button.focused"))
    focused = external(".focused", " label")
    assert fill and f"background-color: {fill.group(1)}" in focused, \
        "the focused workspace on another monitor isn't filled like the active chip"
    # Hover, press and focus fill the screen, not the box around the stand.
    for state in (":hover", ".focused"):
        assert "background-color" in external(state, " label"), f"{state} doesn't fill the screen"
    # Nothing left relative to the bar alone.
    assert not re.search(r"(^|,)\s*#workspaces button[^,{]*:not\(\.current_output\)", run.css, re.M), \
        "a rule still marks workspaces by the bar they're shown on"


def check_click_is_noticeable(run):
    # A left click on a cell (click.sh's click-jump) presses it into the bar,
    # below where it rests (4px/4px), and sends a ripple in the accent out
    # from its edge: a box-shadow ring, which takes no space.
    m = re.search(r"@keyframes click-jump-a \{(.*?)\n\}", run.css, re.S)
    assert m, "no click-jump animation"
    body = m.group(1)
    tops = [int(n) for n in re.findall(r"margin-top: (\d+)px", body)]
    assert tops and max(tops) > 4, "the click doesn't press the cell into the bar"
    # Pressed from the very first frame: waybar takes ~0.1 s to restyle after
    # click.sh's write, so the press mustn't wait any longer than that.
    first = re.search(r"0%\s*\{\s*margin-top: (\d+)px", body)
    assert first and int(first.group(1)) > 4, "the press only shows partway through"
    assert re.search(r"box-shadow: 0 0 0 \d+px alpha\(@click", body), "no ripple in the accent"


def check_brightness_icon_shows_the_level(run):
    # Like the speaker's waves: a hollow sun when dim, longer rays in the
    # middle, a solid sun when bright (waybar picks by percent, so scrolling
    # changes it). Suns, not md-brightness_*: those look like gears at this
    # size. All 1200 units wide in the font, so the cell keeps its size.
    icons = run.config["backlight"].get("format-icons")
    assert icons == ["\U000F0599", "\ue30d", "\U000F05A8"], f"brightness icons {icons!r}"
    assert "{icon}" in run.config["backlight"]["format"], "brightness cell shows no icon"


def check_both_sides_occur(runs):
    seen = {r.side for r in runs}
    assert seen == {"unflipped", "flipped"}, f"only {seen} in {len(runs)} runs"


def check_system_order_varies(runs):
    orders = {tuple(r.config["group/pill-system"]["modules"]) for r in runs}
    assert len(orders) >= 2, f"system pill order never changed: {orders}"


PER_RUN = [check_every_module_once, check_position, check_clock_colour_line,
           check_pill_groups, check_bar_geometry, check_sides,
           check_no_underlines, check_pill_margin_follows_position, check_click_jump_peaks_at_the_top,
           check_two_colours, check_muted_is_greyed_by_opacity, check_font, check_focused_workspace_tint,
           check_launcher_theme, check_notification_theme, check_numbers_keep_their_width, check_osd_theme, check_no_tooltip_shows_markup, check_cells_are_distinct, check_other_monitor_workspaces_marked, check_click_is_noticeable,
           check_brightness_icon_shows_the_level]
ACROSS_RUNS = [check_both_sides_occur, check_system_order_varies]


def main(paths):
    runs = []
    for p in paths:
        step = "load"
        try:
            run = Run(p)
            for check in PER_RUN:
                step = check.__name__
                check(run)
        except (AssertionError, KeyError, ValueError, OSError) as e:
            print(f"FAIL: {Path(p).name}: {step}: {e}")
            return 1
        runs.append(run)
    for check in ACROSS_RUNS:
        try:
            check(runs)
        except AssertionError as e:
            print(f"FAIL: {check.__name__}: {e}")
            return 1
    print(f"ok {len(runs)} runs")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
