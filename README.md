# dotfiles

Sway + Waybar setup on Fedora (Wayland).

![The desktop: the bar, three terminals](./images/desktop.png)

| | |
|---|---|
| ![Volume menu](./images/volume.png)<br>Volume menu: a click on the bar's speaker | ![Pomodoro panel](./images/pomodoro.png)<br>Pomodoro panel: a right-click on the clock |
| ![Window switcher](./images/switcher.png)<br>Window switcher (`Mod+Tab`) | ![Notifications](./images/notifications.png)<br>Notifications (`Mod+n`) |

<img src="./images/displays.png" alt="Display settings" width="420"><br>
Display settings (`Mod+Shift+p`)

`tests/readme-shots.sh` takes these again, in a hidden session with made-up data.


---

## Apps & Tools

### Core
| App | Purpose |
|-----|---------|
| `sway` | Wayland tiling window manager |
| `waybar` | Status bar |
| `swaylock` | Lock screen |
| `swayidle` | Idle management (auto-lock + display off) |
| `rofi` | App launcher, window switcher, power menu |
| `jq` | Parses `swaymsg`'s window tree for the window switcher (`Mod+Tab`); builds the JSON for the waybar script modules |
| `gtk4-layer-shell` | desk-ui's windows: the bar's menus and pomodoro panel (small popups by the bar), and Display settings |
| `kitty` | Terminal emulator |
| `starship` | Clean, minimal cross-shell prompt |

### Apps
| App | Purpose |
|-----|---------|
| `google-chrome` | Browser (Mod+c) |
| `code` | VS Code (Mod+p) |
| `thunar` | File manager (Mod+o) |

### Media & System
| App | Purpose |
|-----|---------|
| `wireplumber` / `wpctl` | Audio control (PipeWire) |
| `pulseaudio-utils` / `pactl` | Mic mute toggle on the waybar mic icon |
| `pavucontrol` | GUI mixer — clicking the waybar volume icon opens its Output Devices tab |
| `brightnessctl` | Brightness control |
| `swayosd` | On-screen display for volume/brightness/mic |
| `wayvnc` | Streams the tablet's virtual screen (display settings → Tablet screen) |
| `android-tools` / `adb` | The tablet screen over a USB cable (`adb reverse`) |
| `wl-mirror` | "Duplicate" in the display settings (`Mod+Shift+p`): a live copy of the laptop screen on the others |
| `swaync` | Notification center daemon |
| `libnotify` / `notify-send` | Popups for focus mode (DND), pomodoro phase changes and low battery |
| `pipewire-utils` / `pw-play` | Plays the charger, low-battery and pomodoro sounds |
| `sound-theme-freedesktop` | The sound files those use (`/usr/share/sounds/freedesktop/stereo/`) |
| `playerctl` | MPRIS media control — its `playerctld` daemon (autostarted by sway) stands for the player you used last, which the waybar music cell (`desk media`) follows |
| `cava` | Audio spectrum analyzer — feeds the waybar music cell's visualizer |

### Screenshot
| App | Purpose |
|-----|---------|
| `grim` | Wayland screen capture |
| `slurp` | Region selection |
| `swappy` | Screenshot annotation & save |
| `gthumb` | Simple photo viewer & editor (crop, resize, color adjust) |

### Tray
| App | Purpose |
|-----|---------|
| `copyq` | Clipboard manager |
| `nm-applet` | WiFi tray icon |
| `blueman-applet` | Bluetooth tray icon |

### Usage Tracking
| App | Purpose |
|-----|---------|
| `activitywatch` | Local time-tracking server + dashboard (`http://localhost:5600`) |

### Fonts
- **CaskaydiaCove Nerd Font** — UI font (bar, borders, icons)

---

## Installation

### 1. Install dependencies

```bash
sudo dnf install sway waybar swaylock swayidle rofi kitty thunar jq libnotify \
  wireplumber brightnessctl pulseaudio-utils pavucontrol grim slurp swappy \
  copyq network-manager-applet blueman playerctl \
  pipewire-utils sound-theme-freedesktop gtk4-layer-shell \
  xdg-desktop-portal-wlr xdg-desktop-portal-gtk
```

Build `desk` and `desk-ui`, the Rust programs behind the bar's cells, its
menus and panels, usage tracking and Display settings (`rust/`; the bar and
sway run them through the `waybar/scripts/desk` and `desk-ui` links). Build
again after changing `rust/`:
```bash
sudo dnf install rust cargo gtk4-devel gtk4-layer-shell-devel pulseaudio-libs-devel
cargo build --release --manifest-path rust/Cargo.toml
```

Install swayosd (Wayland OSD for volume/brightness):
```bash
sudo dnf copr enable mochaa/swayosd
sudo dnf install swayosd
```

Install swaync (notification center):
```bash
sudo dnf install swaynotificationcenter
```

Optional: SwayFX, a drop-in build of sway that adds rounded window corners,
soft shadows (falling away from the bar, as if lit from it, so they flip
when the bar does), dimmed unfocused windows, a short (160 ms) animation as
windows open and close, and blur behind the bar and menus. The bar's menus
and the pomodoro panel squeeze out of the bar on their own (a sliver at the
bar's edge grows to full size, GTK CSS), fully opaque all along so the blur
behind them never shows ahead of them; rofi has no animations.
The config works on both; `sway/scripts/fx.sh` sends the extra settings only
when SwayFX is running. It replaces sway, and takes effect at the next login:
```bash
sudo dnf copr enable swayfx/swayfx
sudo dnf swap sway swayfx
```
To go back to plain sway: `sudo dnf swap swayfx sway`.

Install cava (audio spectrum visualizer, feeds the waybar mpris cell):
```bash
sudo dnf install cava
```

Install starship (clean, minimal shell prompt):
```bash
sudo dnf copr enable atim/starship
sudo dnf install starship
```

Enable it by adding this line to the end of `~/.bashrc`:
```bash
eval "$(starship init bash)"
```

Install Google Chrome and VS Code via their official `.rpm` repos.

### 2. Clone the repo

```bash
git clone https://github.com/whatiskeptiname/dotfiles.git ~/Documents/self/dotfiles
```

### 3. Create config directories

```bash
mkdir -p ~/.config/sway/scripts
mkdir -p ~/.config/waybar
```

### 4. Symlink sway configs

```bash
ln -s ~/Documents/self/dotfiles/sway/config                    ~/.config/sway/config
ln -s ~/Documents/self/dotfiles/sway/environment               ~/.config/sway/environment
ln -s ~/Documents/self/dotfiles/sway/scripts/burn-in.sh          ~/.config/sway/scripts/burn-in.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/charger-sound.sh    ~/.config/sway/scripts/charger-sound.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/battery-alert.sh    ~/.config/sway/scripts/battery-alert.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/idle.sh             ~/.config/sway/scripts/idle.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/lock.sh             ~/.config/sway/scripts/lock.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/powermenu.sh        ~/.config/sway/scripts/powermenu.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/notify-osd.sh       ~/.config/sway/scripts/notify-osd.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/window-switcher.sh  ~/.config/sway/scripts/window-switcher.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/tablet.sh           ~/.config/sway/scripts/tablet.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/panels-start.sh     ~/.config/sway/scripts/panels-start.sh
ln -s ~/Documents/self/dotfiles/sway/scripts/brightness.sh       ~/.config/sway/scripts/brightness.sh
# The brightness popup's suns (sway/scripts/brightness.sh)
mkdir -p ~/.local/share/icons/hicolor/scalable/status
ln -s ~/Documents/self/dotfiles/icons/dotfiles-brightness-*-symbolic.svg ~/.local/share/icons/hicolor/scalable/status/
chmod +x ~/Documents/self/dotfiles/sway/scripts/*.sh
```

> **No `~/.config/sway/config.d/` needed.** Fedora's stock `/etc/sway/config`
> layers in `/usr/share/sway/config.d/*.conf` (including a `90-bar.conf` that
> starts its own waybar), and an empty same-named file in `~/.config/sway/config.d/`
> is the usual way to disable one. This `sway/config` replaces the stock config
> entirely and has no `include` line, so none of those drop-ins load — waybar is
> started only by `burn-in.sh`.

### 5. Symlink waybar configs

```bash
ln -s ~/Documents/self/dotfiles/waybar/config.jsonc ~/.config/waybar/config.jsonc
ln -s ~/Documents/self/dotfiles/waybar/style.css    ~/.config/waybar/style.css
ln -s ~/Documents/self/dotfiles/waybar/colors       ~/.config/waybar/colors
ln -s ~/Documents/self/dotfiles/waybar/scripts      ~/.config/waybar/scripts
```

`colors/` and `scripts/` are linked as whole directories, so new waybar scripts
need no extra symlink.

Launcher (rofi) and notifications (swaync), in the same style as the bar:

```bash
mkdir -p ~/.config/rofi
ln -s ~/Documents/self/dotfiles/rofi/config.rasi    ~/.config/rofi/config.rasi
ln -s ~/Documents/self/dotfiles/rofi/spotlight.rasi ~/.config/rofi/spotlight.rasi
mkdir -p ~/.config/swaync
ln -s ~/Documents/self/dotfiles/swaync/config.json  ~/.config/swaync/config.json
ln -s /tmp/swaync-runtime.css                       ~/.config/swaync/style.css
# With an NVIDIA card beside the AMD one: keeps swaync off it (~100 MB less memory)
mkdir -p ~/.config/systemd/user/swaync.service.d
ln -s ~/Documents/self/dotfiles/swaync/systemd/no-nvidia.conf ~/.config/systemd/user/swaync.service.d/no-nvidia.conf
systemctl --user daemon-reload
```

Their colours follow the bar's, which change every boot: `burn-in.sh` writes
them to `~/.cache/ui-theme.rasi` for rofi, and builds swaync's stylesheet
(`/tmp/swaync-runtime.css`, from `swaync/style.css`; the `style.css` link
above points at it). swaync is started on demand through D-Bus, or by
`burn-in.sh` (`sway/scripts/swaync-start.sh`) if nothing has started it yet;
on later reloads it only reloads its stylesheet, so notifications are kept.
`sway/config` doesn't start swaync.

The volume/brightness/mic popups (swayosd) match the menus too: `burn-in.sh`
builds `/tmp/swayosd-runtime.css` from `swayosd/style.css` and restarts
`swayosd-server` with it (`sway/scripts/osd-start.sh`); no link needed.
The window switcher's look is `rofi/switcher.rasi` (over `spotlight.rasi`),
found next to `window-switcher.sh`.

### 6. Symlink starship config

```bash
ln -s ~/Documents/self/dotfiles/starship/starship.toml ~/.config/starship.toml
```

### 7. Make scripts executable

```bash
chmod +x ~/Documents/self/dotfiles/sway/scripts/*.sh
chmod +x ~/Documents/self/dotfiles/waybar/scripts/*.sh
```

### 8. Fix wallpaper path

Edit `sway/config` and update to your username:
```
output * bg /home/<user>/Documents/self/dotfiles/wallpapers/purple.jpg fill
```

### 9. Disable dunst (if installed)

swaync handles all notifications. If dunst is running it will conflict:
```bash
pkill dunst
# Check it's not in autostart:
ls ~/.config/autostart/
```

### 10. Set up usage tracking (optional)

Download the ActivityWatch Linux `.zip` from the
[releases page](https://github.com/ActivityWatch/activitywatch/releases) and unpack it
so the server lands at `~/.local/opt/activitywatch/aw-server-rust/aw-server-rust`.
Only that server is used — the bundled `aw-qt` and its X11 watchers don't work on Wayland.

```bash
mkdir -p ~/.local/opt && unzip activitywatch-*-linux-x86_64.zip -d ~/.local/opt
chmod +x ~/.local/opt/activitywatch/aw-server-rust/aw-server-rust

mkdir -p ~/.config/systemd/user
ln -s ~/Documents/self/dotfiles/activitywatch/systemd/aw-server.service       ~/.config/systemd/user/aw-server.service
ln -s ~/Documents/self/dotfiles/activitywatch/systemd/aw-watcher-sway.service ~/.config/systemd/user/aw-watcher-sway.service
systemctl --user daemon-reload
systemctl --user enable --now aw-server.service aw-watcher-sway.service
```

Both units hang off `sway-session.target`, so they start and stop with sway. The
watcher is `desk aw-watcher`, built in step 1 and found through the bar's scripts
folder (step 5).
For per-website / per-video time, also install the **ActivityWatch Web Watcher**
extension from the Chrome Web Store.

### 11. Claude Code notifications (optional)

```bash
mkdir -p ~/.claude/hooks
ln -s ~/Documents/self/dotfiles/claude/hooks/claude-notify.sh ~/.claude/hooks/claude-notify.sh
# Merge the hooks and preferences into your settings, keeping everything else:
[ -f ~/.claude/settings.json ] || echo '{}' > ~/.claude/settings.json
jq -s '.[0] * .[1]' ~/.claude/settings.json ~/Documents/self/dotfiles/claude/settings.example.json \
  > /tmp/claude-settings.json && mv /tmp/claude-settings.json ~/.claude/settings.json
```

`claude/settings.example.json` holds only the shareable part of the settings.
The real `~/.claude/settings.json` isn't symlinked: it also holds private,
per-machine data (work context for auto mode), which stays out of this repo.

### 12. Start sway

Log out and select **Sway** from your display manager, or run `sway` from a TTY.

---

## Keybindings

| Key | Action |
|-----|--------|
| `Mod+Return` | Terminal (kitty) |
| `Mod+d` | App launcher (rofi) |
| `Mod+Tab` | Window switcher: most recent first, the previous window preselected (rofi) |
| `Mod+c` | Google Chrome |
| `Mod+p` | VS Code |
| `Mod+o` | File manager (Thunar) |
| `Mod+n` | Toggle notification center (swaync) |
| `Mod+Shift+n` | Toggle focus mode (mute all notifications / DND) |
| `Mod+Shift+p` | Display settings: arrange screens, resolution, refresh rate, scale, orientation (again: close it) |
| `Mod+Shift+s` | Screenshot — select region → annotate (grim+slurp+swappy) |
| `Mod+Escape` | Lock the screen |
| `Mod+Shift+Delete` | Power menu (rofi) |
| `Mod+Shift+c` | Reload sway config |
| `Mod+Shift+q` | Close window |
| `Mod+Shift+e` | Exit sway (with confirmation) |
| `XF86AudioRaiseVolume` | Volume up 5% (swayosd) |
| `XF86AudioLowerVolume` | Volume down 5% (swayosd) |
| `XF86AudioMute` | Toggle mute (swayosd) |
| `XF86AudioMicMute` | Toggle mic mute (swayosd) |
| `XF86MonBrightnessUp` | Brightness up 5% (`brightness.sh`, swayosd popup) |
| `XF86MonBrightnessDown` | Brightness down 5%, never below 1% (`brightness.sh`, swayosd popup) |

### Power menu (`Mod+Shift+Delete`)
Lock · Shutdown · Reboot · Suspend · Exit Sway

---

## Features

### OLED Burn-in Prevention (`sway/scripts/burn-in.sh`)
Runs on every sway start/reload and randomizes:
- **Wallpaper** — picks randomly from `wallpapers/` (the openly licensed ones from KDE and GNOME are credited in `wallpapers/CREDITS.md`)
- **Waybar position** — top or bottom
- **Module layout** — six frosted pills, one per kind of thing: workspaces,
  system (cpu, memory, gpu, disk, battery), the clock (with the pomodoro timer,
  always centred), media, controls (volume, mic, brightness, notifications) and
  the tray. The things you only look at sit on one side, the things you click
  on the other, and which physical side gets which flips each boot. Workspaces
  and tray are always outermost, media always next to the clock. The system
  and controls pills shuffle their order (volume and mic stay together).
- **Colors** — two per boot: one for the icons of things you look at, one
  140° around the colour wheel for things you click; the clock takes the hue
  between the two. The pair rotates from a fixed pool (all pairs cycle before
  any repeats). The launcher, notifications, menus and the focused window's
  outline use the same colours. On the bar each cell's icon is its own shade
  of its side's colour, a few degrees of hue from its neighbours, and sits on
  its own faint tile in the pill, so cells are easy to tell apart. Every
  cell keeps one width as its value changes (tabular digits, padded numbers,
  fixed-width icons), and tooltips say what the cell shows and what a click,
  right-click or scroll does. They show after about a second of hovering, so
  passing over the bar doesn't set them off: GTK 3's fixed 0.5 s, then the
  bar's CSS keeps them invisible another 0.5 s and fades them in
  (`tests/tooltip-delay-check.sh`).

### Clock & Pomodoro (waybar, center — `desk pomodoro --watch`, `waybar/scripts/pomodoro.sh`)
One cell is both the clock and a pomodoro timer. `desk pomodoro --watch` runs as long as the
bar does and updates on the second; the clicks and the panel use `pomodoro.sh`, which keeps
the timer's state in a file. The cell watches that file, so a click shows at once
- **Hover** — the month calendar, today underlined
- **Left-click** — toggles the full date (`Thu, 2026-11-26 · 17∶47∶22`). While a
  pomodoro runs, it swaps the countdown for the full date and time instead
- **Right-click** — opens the pomodoro panel (`desk-ui pomodoro`,
  `rust/src/bin/desk-ui/pomodoro.rs`, a GTK4 layer-shell popup next to the bar): start / pause / resume, skip, reset, and the
  settings: work, short break and long break length, long break every N sessions,
  sound, and whether work starts by itself after a break. Settings are saved to
  `~/.config/waybar-pomodoro.conf` (outside the repo). It closes on Escape, a click
  anywhere outside it, or another right-click. Like the volume menu it stays
  running hidden (started from `sway/config`), so it opens instantly
- **Middle-click** — pause / resume (does nothing with no timer, so it can't start one by accident)
- **Scroll** — add / remove a minute on the current phase
- Once started, the cell shows the remaining time: red during work, green on a
  break, grey when paused, yellow when a break is over and the next work session
  is waiting for a click. Defaults: 25 min work, 5 min breaks, a 15 min break
  after every 4th session
- Each phase end sends a notification and plays a sound (`complete.oga` / `bell.oga`)
- The timer keeps its state in `$XDG_RUNTIME_DIR`, so it survives the waybar
  restarts `burn-in.sh` does on every sway reload

### CPU & GPU Cells (`desk cpu`, `desk gpu`)
- **CPU** — usage and temperature in one cell (`12% 45°C`), like the GPU cell
  (`usage% VRAM temp`). The temperature is the CPU's own sensor (k10temp Tctl);
  the cell turns red at 80 °C. Hover: total usage, average clock, fans, per-core usage.
  `desk cpu` runs as long as the bar does and updates the cell each second, so
  waybar doesn't start a script every second
- **GPU** — click cycles which GPU the cell shows (at once, from the last stats; fresh ones follow); hover lists every GPU.
  `desk gpu --watch` runs as long as the bar does and reads them every 2 s. It never wakes a
  sleeping GPU, and asks `nvidia-smi` only while the NVIDIA one is awake: every 2 s while the
  cell shows it, else every 10 s (so its numbers in the tooltip can be 10 s old)
- **Fans** — both tooltips end with `Fans: X · Y RPM` (or `Fans: off`), from
  `rust/src/sensors.rs`. It reads the `lenovo_wmi_other` hwmon sensor; `yogafan`
  also exists on this Legion but always reads 0. The firmware runs both fans as a
  pair over shared heat pipes (a CPU-only or GPU-only load raises both alike), so
  neither is a CPU or GPU fan and both tooltips show both

### Charger Sound (`sway/scripts/charger-sound.sh`)
Plays the freedesktop `power-plug` / `power-unplug` sounds when the charger is
connected or removed. Started once per session from `sway/config`.

### Low Battery (`sway/scripts/battery-alert.sh`)
- On battery, a notification at **20, 15, 10 and 7%**. Each one replaces the
  last, with a warning sound. They use critical urgency, which swaync still shows
  in **Do Not Disturb**, and stay until dismissed. Plugging in clears it
- At **5%** the laptop goes to sleep (suspend) by itself, after a **60-second
  countdown** warning that updates on screen and sounds at the start and at 10 s
  left. Plugging in cancels it. Woken while still that low on battery, it counts
  down again. The screen locks before sleep as usual
- At **3%** it shuts down instead, after the same countdown. Sleep can't hold a
  nearly empty battery (the battery keeps waking the laptop below 10%), and
  running to 0% resets the firmware's battery settings, including the 80%
  charge cap
- The bar's battery cell pulses red at 15% or less while on battery. Clicking it
  stops the pulse (it stays red) until the charger is next plugged in; that
  click doesn't show the remaining time. After that, clicks toggle it as usual
- Started once per session from `sway/config`

### 80% Charge Limit (`system/udev/99-battery-long-life.rules`)
The battery stops charging at about 80%, which keeps it healthier when the
laptop lives on the charger. It uses the Lenovo battery's `Long_Life` charge type
(`/sys/class/power_supply/BAT0/charge_types`). The firmware drops back to `Fast`,
charging to 100%, after a full drain. The udev rule sets `Long_Life` again at boot
and on any battery event while it isn't set. Copy it, since udev runs as root:
```bash
sudo cp ~/Documents/self/dotfiles/system/udev/99-battery-long-life.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger -s power_supply -c change
```

### Sharing Computer Audio in Calls (`waybar/scripts/share-audio.sh`)
Screen sharing on sway carries video only (xdg-desktop-portal-wlr has no
audio), so Teams, Meet, Messenger and the like can't send your computer's
sound with a whole-screen share. This sends it through the microphone
instead, without echo:
- In the mic menu (click the mic icon), turn on **Share computer audio**. A
  new mic, "Mic + computer audio" (share badge), becomes the default: your
  voice plus whatever apps you choose. Calls using the default mic pick it up;
  otherwise choose it in the call's audio settings
- In the speaker menu, **Heard in calls** lists what's playing; switch on the
  apps the call should hear. You still hear them too. Leave the call app
  itself off, so nobody hears themselves back
- Turn the switch off, or pick another mic, to go back to your normal mic
- Chrome plays all its tabs as one stream, so media to share has to play in
  another app (mpv, VLC, Firefox, a game) when the call is in Chrome
- Meet and Teams suppress background noise on the mic, which can muffle
  music; their audio settings can turn that off

### Display Settings (`desk-ui displays`, `rust/src/bin/desk-ui/displays.rs`)

A window for arranging screens, much like Windows' Settings > Display. Open it
with `Mod+Shift+p`, from the button under the brightness slider (click the
brightness icon), or from the notification that pops up when you plug in a
screen.

- **Arrange**: the screens show as numbered boxes in their real layout. Drag
  one where you want it; on release it snaps against the others, edges
  touching and lined up when close. **Identify** flashes each screen's
  number on it.
- **Per screen**: click a box, then set its resolution, refresh rate, scale
  and orientation, and adaptive sync or HDR where the screen supports them.
  **Use this display** turns it off (not the last one that's on).
- **Multiple displays**: extend across every screen, duplicate screen 1 on
  the others, or show only on one.

Every change, moving a screen included, applies at once and asks "Keep these
display settings?". Unless you keep it within 7 seconds, or if the window
closes first, it goes back. Further changes in the meantime restart the 7
seconds, and going back undoes all of them, to the settings you last kept.
At the bottom, always in view, **Cancel** puts back the settings the window
opened with (everything changed since, kept or not) and closes it; **Done**
keeps them, a change still waiting included, and closes it.
When a change shifts the screens (say one moves to the left of the laptop),
the pointer stays on the window where you left it instead of landing on
whatever is now under its old spot. Move the window by dragging any empty
part of it (or its title bar). It is
sticky (it stays in view on every workspace), and while a
change waits for Keep it follows you to whichever screen you switch to, so
the buttons can't be left out of sight.

Settings are saved per monitor (make, model and serial), so a different
monitor on the same HDMI port keeps its own. They go to
`~/.local/state/displays.json` and, as sway `output` lines, to
`~/.config/sway/outputs`, which the sway config includes after its default
output lines. Neither file is in the repo.

Which screens are off is applied by `desk displays --watch` (started by sway),
not saved in sway's config. That way "Show only on the external screen"
turns the laptop panel off only while that screen is plugged in. When you
unplug it, the panel comes back on, so you're never left with no screen.

**Duplicate** uses `wl-mirror` (`sudo dnf install wl-mirror`), because sway
can't show one output on two screens. It runs a fullscreen copy of screen 1
(the laptop panel) on each other screen, scaled to fit with black bars if
the shapes differ. The watcher starts and stops it as screens come and go,
and the settings window moves itself to screen 1 so the copy doesn't hide
it. It adds a frame or two of delay, which is fine for slides and video, and
anything moved onto the copied screen sits behind the copy.


### Tablet as a Second Screen (`sway/scripts/tablet.sh`)

An Android tablet as an extra screen over Wi-Fi or a USB cable. Turn it on
and off in the display settings (`Mod+Shift+p`, "Tablet screen"), which also
show the addresses to connect to and set the password and quality.
sway makes a virtual screen (labelled "Tablet") to the right of the others,
and `wayvnc` streams just that screen, pointer included. Move windows and
workspaces onto it like any monitor (workspaces 6–10 go there, as on an HDMI
monitor); drag it elsewhere in the display
settings, which remember the spot. Turning it off removes the screen, and
its windows move back to the laptop.

On the tablet, use a VNC app such as AVNC (F-Droid or Play Store): add a
server with the address and port shown in the display settings, username
`tablet` and your password, and trust the laptop's certificate on the first
connection. Set AVNC's gesture style to Touchscreen, so a tap or the pen
clicks where it lands (no pen pressure).

Quality keeps the same 1600×1068 layout (half a Xiaomi Pad 8's 3200×2136)
at 1x, 1.5x or 2x the pixels: sharper, but more Wi-Fi and CPU. A password
change restarts only the stream, so the screen and its windows stay; the
tablet just connects again.

The connection is encrypted (TLS, or RSA-AES), and wayvnc offers no way in
without the password. The first use makes a random password and the keys in
`~/.config/wayvnc/` (not in the repo); the quality goes to
`~/.config/wayvnc/tablet`. Fedora's firewall blocks the port on Wi-Fi, so
open it once:

```bash
sudo firewall-cmd --permanent --zone=public --add-port=5900/tcp
sudo firewall-cmd --reload
```

Nothing listens on it while the tablet screen is off.

**Over USB** (less lag, no network or firewall involved): turn on USB
debugging on the tablet once (Settings → About tablet → tap OS version 7
times; then Additional settings → Developer options → USB debugging), plug it
in, and tap Allow (with "Always allow") when it asks. While the tablet screen
is on, `tablet.sh` watches for it and runs `adb reverse tcp:5900 tcp:5900`
whenever it's plugged in, again after every replug, so in AVNC add a second
server at `127.0.0.1`, port 5900, same user and password. The display
settings' "Over USB" row shows whether it's linked or waiting for Allow, and
"Connected" shows how the tablet is watching right now: USB, Wi-Fi (with
its address), or not yet. If "Over USB" says stuck (adb lists the tablet as
offline), replug it, and if that doesn't help, use another cable: a cable
that charges fine can still lose data (adb's log, `/tmp/adb.$UID.log`, then
shows "write terminated: Connection timed out").
### Claude Code Notifications (`claude/hooks/claude-notify.sh`)
Run by Claude Code's `Stop` and `Notification` hooks:
- **Done** — `Claude · <project> · done in 1m 10s`, with your request and the
  first line of Claude's reply
- **Needs you** — permission prompts show the command or file waiting for
  approval; idle prompts show your last request. Permission prompts and questions
  are critical, so they show during Do Not Disturb
- **Click** a notification to focus the window Claude runs in
- One notification per session, replaced by the next; a sound for each

### Music Cell (waybar, beside the clock)
Visible whenever a player is **Playing** or **Paused** — only disappears when fully stopped.
`desk media` (`rust/src/media.rs`) talks to the players over D-Bus (MPRIS) and
updates the cells only when a player changes something, or as a long title
scrolls; it follows `playerctld` (the player you used last), like `playerctl`:
- **Prev / next** — dedicated buttons (`desk media previous`/`next`)
- **Now playing** — scrolling marquee (artist - title, or just the title when there's no artist), icon swaps play/pause with real status. The cell is a fixed 14 character slots wide (monospace, padded), so it never changes width with the title; wider scripts (CJK, emoji) are cut with an ellipsis
- **Click the track name** — toggles play/pause (`desk media play-pause`)
- **Cava spectrum visualizer** — 8-bar rainbow histogram driven by real audio (`desk cava`, config in `cava/`). It runs `cava` only while a player is playing or paused
- Always the module closest to the clock, whichever physical side it lands on (see OLED Burn-in Prevention above)

### Notifications
- **swayosd** — OSD for volume/brightness/mic, styled like the bar's menus (`swayosd/style.css`)
- Volume, mic, and brightness are also directly scroll/click-controllable on their waybar icons, not just via the `XF86` media keys — scroll raises/lowers, clicking the volume or mic icon opens a small menu, under the icon, with a level slider at the top (like the brightness one; turning a muted device up unmutes it) and the list to pick the output or mic (`desk-ui menu`, `rust/src/bin/desk-ui/menu.rs`; whatever is playing or recording moves to it, and a Mute switch mutes the active device, and "Sound settings" opens `pavucontrol`), right-clicking mutes. Clicking the brightness icon opens a brightness slider (drag, scroll or arrow keys; never below 1%). Like the speaker's waves, the brightness sun shows the level: hollow when dim, longer rays in the middle, solid when bright; so do the slider's sun and the popup when you scroll or press the brightness keys (`sway/scripts/brightness.sh`: swayosd's own brightness popup has one fixed icon, so it sets the brightness itself and shows swayosd's custom popup with the suns in `icons/`). The menu stays running in the background (started from `sway/config`), so it opens instantly
- The volume icon shows where sound is going: speakers (volume level), headphones, headset, HDMI/DisplayPort (monitor), portable speaker, car or phone, with a Bluetooth mark for Bluetooth devices and a crossed-out version when muted. Muted or at 0%, the cell is greyed out. Hovering shows the device name
- The workspaces pill lists every monitor's workspaces; with two or more monitors, those on another monitor than the bar's are drawn as little monitors (a hairline outline shaped like the other chips, on a tiny stand), and the one showing there is outlined in the accent, and filled like the active chip while your pointer (the focus) is on that monitor colour
- Hovering a cell you can use (click or scroll) or a workspace number lifts it slightly with an elastic overshoot and lights it up; clicking a cell that does something presses it into the bar and springs it back up, with a flash and a ripple in its side's colour spreading from its edge (workspace numbers jump while pressed). Display-only cells (memory, disk, CPU, visualizer) stay still. GTK's CSS has no transforms, so cells move by trading top and bottom margin within 6px of headroom (the bar is 36px, cells 30px). `waybar/scripts/click.sh` runs the click actions and plays the jump, since waybar has no pressed state for its cells
- The mic icon is always a mic, with a small badge at its lower right for the mic in use: laptop, headset, Bluetooth, webcam or USB mic. Like the volume cell it shows the level (updating as you scroll) and greys out at 0%; muted, it's crossed out and greyed (`waybar/scripts/mic.sh`). Most mics only report themselves as "Mic", so ones it can't tell apart (like a USB DAC cable with an inline mic) are named in the script's `KIND` list
- **swaync** — full notification daemon + panel (`Mod+n`)
- **Focus mode / DND** — `Mod+Shift+n` or right-click the waybar bell icon toggles Do Not Disturb; the icon switches to a crossed-out bell while muted

### Idle & Lock
Handled by `swayidle`, launched from `sway/scripts/idle.sh` (restarted on every sway start/reload):
- Screen dims to 1% after **3 minutes** of inactivity
- On battery: the laptop locks and suspends after **10 minutes** of inactivity
- On the charger: the screen locks after **19 minutes** of inactivity and the display powers off 2 seconds later. It doesn't suspend by itself
- Brightness and the display come back on activity
- Locks before sleep, with `Mod+Escape`, and via power menu (`Mod+Shift+Delete → Lock`)
- Closing the lid does nothing, plugged in or not. Suspend from the power menu. Set by
  `system/logind/10-lid-ignore.conf`; copy it rather than symlinking, since logind runs
  as a system service:
  ```bash
  sudo mkdir -p /etc/systemd/logind.conf.d
  sudo cp ~/Documents/self/dotfiles/system/logind/10-lid-ignore.conf /etc/systemd/logind.conf.d/
  sudo systemctl kill -s HUP systemd-logind
  ```

Lock screen (`sway/scripts/lock.sh`):
- Shows the current random wallpaper as background (falls back to solid black)
- Ring and key-press colors randomized each lock from a 12-color Tokyo Night palette (its own copy in `lock.sh`)
- Ring position randomized each lock (both axes)
- Ring always visible (`--indicator-idle-visible`) — clearly indicates locked state
- Tokyo Night colors for verify / wrong-password states

### Dark Mode
- GTK4, GTK3, and Qt apps all use dark theme via gsettings + `QT_QPA_PLATFORMTHEME=gtk3`

### Urgent Windows
- 3px bright red border box on urgent windows
- Blinking workspace indicator in waybar

### Google Meet
- The meeting's pop-out window floats and is sticky, so it stays in view on
  every workspace, at 348x511 to start with. A meeting in a window of its
  own and a browser window with a Meet tab stay tiled (`desk meet --watch`,
  `tests/meet-float-check.sh`)
- Chrome gives that window no edges to drag, so it gets a 1px border of
  sway's, like every floating window: resize it with Mod + right-drag
  anywhere on the window (or drag that hairline)
- It opens at 348x511 (350x513 with the border); a size you drag it to
  stays, as sway applies the rule once per window

### Usage Tracking (`desk aw-watcher`, `rust/src/aw.rs`)
Daily per-app time in the ActivityWatch dashboard (`http://localhost:5600`).
Mainstream trackers (RescueTime, ActivityWatch's own watchers) count only the focused
window and treat you as away after a few minutes without input — so a video you're
watching counts as idle, and anything on a second monitor counts as nothing. This
watcher uses sway's window tree plus PipeWire/MPRIS to do better:

- **Focused window** is the app being used. Focus follows the mouse, so moving to the
  other monitor and pointing at a window counts naturally.
- **Away (AFK)** after **3 minutes** without keyboard/mouse input…
- …**unless the focused app is playing media** — its window inhibits idle (fullscreen
  video), it has an active audio stream, or its MPRIS player is Playing. Watching a
  video isn't idle time.
- **Unfocused windows count as nothing** — like hidden windows — even when visible on
  the second monitor. The exception: one that's **playing media** is logged as
  *background watching* in the `aw-watcher-sway-media_<host>` bucket, e.g. a video on
  HDMI while you code on the laptop screen.
- Audio from an app with no visible window (music in a scratchpad or another
  workspace) is logged in the same bucket with `visible: false` — listening time,
  kept separate from screen time.

The focused-window and AFK data use ActivityWatch's standard bucket names, so the
dashboard's Activity view, top apps and categories work out of the box; background
media shows in the Timeline view.

---

## Performance benchmark

`bench/perf-bench.sh [-n RUNS] [-s SECONDS] [-o OUT.md] [REF...]` compares the
CPU and memory cost of the bar, its scripts and the SwayFX effects between
git refs (default: `main` and the current branch), in the hidden headless sway
of `tests/nested-shot.sh`, so nothing runs on your desktop: idle, idle with
effects, CPU per click and per scroll step. Each ref is unpacked with `git
archive`, and its click script is pointed at the test bar, never the live one.
Results so far are in `bench/results/`. The 2026-12-16 baseline is before the
scripts move to Rust: most of the idle cost there is the bar starting scripts
every second. A run in which the bar wasn't there the whole time is done again.

`bench/script-cost.sh [-r] [-o OUT.md] [CASE...]` measures each script on its own:
CPU per run, or per minute for the ones that keep running, and how much of it is
bash itself. `-r` adds the Rust versions (`desk ...`).

## Screen Sharing (Wayland / PipeWire)

Screen sharing in Chrome/Chromium on Sway requires `xdg-desktop-portal-wlr` properly wired into the systemd user session. **Sway 1.12+ supports native per-window capture** — no workarounds needed.

### What's configured

| File | Purpose |
| ---- | ------- |
| `~/.config/xdg-desktop-portal/portals.conf` | Routes screen-cast and screenshot requests to the wlr backend |
| `~/.config/xdg-desktop-portal-wlr/config` | Sets max framerate for screencasts |
| `~/.config/chromium-flags.conf` | Enables PipeWire capture + native Wayland mode in Chromium |

The sway config (`sway/config`) also starts `sway-session.target` and imports the Wayland env vars into the systemd user session so the portal services can start.

### Setup

#### 1. Install packages

```bash
sudo dnf install wlroots xdg-desktop-portal xdg-desktop-portal-wlr xdg-desktop-portal-gtk pipewire pipewire-utils
```

Install Sway 1.12 (not yet in Fedora 44 stable — grab the fc45 RPM directly):

```bash
sudo rpm -Uvh https://dl.fedoraproject.org/pub/fedora/linux/development/rawhide/Everything/x86_64/os/Packages/s/sway-1.12-1.fc45.x86_64.rpm
```

#### 2. Create portal backend config

```bash
mkdir -p ~/.config/xdg-desktop-portal
cat > ~/.config/xdg-desktop-portal/portals.conf << 'EOF'
[preferred]
default=wlr;gtk
org.freedesktop.impl.portal.ScreenCast=wlr
org.freedesktop.impl.portal.Screenshot=wlr
EOF
```

#### 3. Configure xdg-desktop-portal-wlr

```bash
mkdir -p ~/.config/xdg-desktop-portal-wlr
cat > ~/.config/xdg-desktop-portal-wlr/config << 'EOF'
[screencast]
max_framerate=60
EOF
```

#### 4. Configure Chromium

```bash
cat > ~/.config/chromium-flags.conf << 'EOF'
--enable-features=WebRTCPipeWireCapturer
--ozone-platform=wayland
EOF
```

#### 5. Wire sway into the systemd user session

Add these lines to `sway/config` (already present in this repo):

```sh
exec systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP SWAYSOCK
exec systemctl --user start sway-session.target
```

This activates `graphical-session.target`, which the portal service requires.

#### 6. Reload

```bash
systemctl --user start xdg-desktop-portal-wlr.service xdg-desktop-portal.service
```

Then restart Chromium.

### Sharing a specific window

With Sway 1.12, the screen-share dialog in Chrome/Meet/Zoom/Discord shows individual windows natively — just click the window you want to share. No fullscreen workaround needed.

---

## Display Scaling

Default scale is `1.5` for HiDPI. Adjust in `sway/config`:
```
output eDP-1 scale 1.5
```

---

## Multi-Monitor (NVIDIA + AMD hybrid GPU)

Legion 5 and similar laptops have HDMI wired to the NVIDIA chip (card0) while
sway defaults to the AMD iGPU (card1). Proprietary NVIDIA drivers also block
sway with an error unless `--unsupported-gpu` is passed.

The Fedora `start-sway` launcher (used by GDM) sources `~/.config/sway/environment`
before starting sway. `sway/environment` sets the two required variables:

```
WLR_DRM_DEVICES=/dev/dri/card1:/dev/dri/card0
SWAY_EXTRA_ARGS=--unsupported-gpu
```

Symlink it (already in step 4 above) and the normal **Sway** session in GDM will
automatically pick up the external monitor — no custom session entry needed.

> **Do not** set `WLR_DRM_DEVICES` in `~/.config/environment.d/` — it applies
> to all user systemd services and will cause a login loop if sway fails to start.

### Output config (1080p external)

| Output | Resolution | Refresh | Position | Scale |
|--------|-----------|---------|----------|-------|
| `eDP-1` (laptop) | 2560×1600 | 165 Hz | 0,0 | 1.5 |
| `HDMI-A-1` (external) | 1920×1080 | 100 Hz | 1707,0 | 1 |

Adaptive sync (FreeSync) is not supported on the external panel.

### Workspace layout

Workspaces 1–5 are pinned to the laptop screen, 6–10 to the external monitor:
the HDMI one, or else the tablet's virtual screen, so the tablet behaves like
a monitor (it starts on workspace 6, `Mod+6`…`Mod+0` open there, and they move
back to it when it returns). Adjust the `workspace N output` lines in
`sway/config` to change the split.
