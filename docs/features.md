# Features

[← README](../README.md)

| | |
|---|---|
| ![Volume menu](../images/volume.png)<br>Volume menu: a click on the bar's speaker | ![Pomodoro panel](../images/pomodoro.png)<br>Pomodoro panel: a right-click on the clock |
| ![Window switcher](../images/switcher.png)<br>Window switcher (`Mod+Tab`) | ![Notifications](../images/notifications.png)<br>Notifications (`Mod+n`) |

<img src="../images/displays.png" alt="Display settings" width="420"><br>
Display settings (`Mod+Shift+p`)

`tests/readme-shots.sh` takes these and the README's picture again, in a hidden session with made-up data.

## OLED Burn-in Prevention (`sway/scripts/burn-in.sh`)
Runs on every sway start/reload and randomizes:
- **Wallpaper** — picks randomly from `wallpapers/` (the openly licensed ones from KDE and GNOME are credited in `wallpapers/CREDITS.md`)
- **Waybar position** — top or bottom
- **Clock separator** — `:`, `∶`, `-`, `_` or a space between hours and minutes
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
  any repeats). The launcher, notifications and menus use the same colours,
  and the focused window's outline takes the clock's, the bar's centre. On the bar each cell's icon is its own shade
  of its side's colour, a few degrees of hue from its neighbours, and sits on
  its own faint tile in the pill, so cells are easy to tell apart. Every
  cell keeps one width as its value changes (tabular digits, padded numbers,
  fixed-width icons), and tooltips say what the cell shows and what a click,
  right-click or scroll does. They show after about a second of hovering, so
  passing over the bar doesn't set them off: GTK 3's fixed 0.5 s, then the
  bar's CSS keeps them invisible another 0.5 s and fades them in
  (`tests/tooltip-delay-check.sh`).

## Clock & Pomodoro (waybar, center — `desk pomodoro --watch`, `waybar/scripts/pomodoro.sh`)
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

## CPU & GPU Cells (`desk cpu`, `desk gpu`)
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

## Charger Sound (`sway/scripts/charger-sound.sh`)
Plays the freedesktop `power-plug` / `power-unplug` sounds when the charger is
connected or removed. Started once per session from `sway/config`. It finds the
charger by its type (`sway/scripts/charger.sh`), whatever the laptop calls it
(`ADP0`, `AC`, `ACAD`...); on a computer without one it does nothing.

## Low Battery (`sway/scripts/battery-alert.sh`)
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

## 80% Charge Limit (`system/udev/99-battery-long-life.rules`)
The battery stops charging at about 80%, which keeps it healthier when the
laptop lives on the charger. It uses the Lenovo battery's `Long_Life` charge type
(`/sys/class/power_supply/BAT0/charge_types`). The firmware drops back to `Fast`,
charging to 100%, after a full drain. The udev rule sets `Long_Life` again at boot
and on any battery event while it isn't set. Copy it, since udev runs as root:
```bash
sudo cp ~/Documents/self/dotfiles/system/udev/99-battery-long-life.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger -s power_supply -c change
```

## Sharing Computer Audio in Calls (`waybar/scripts/share-audio.sh`)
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

## Sound Tuning (`sound/`)
PipeWire filters rebuild what Dolby does on a laptop under Windows. They're
plain config files (`sound/pipewire/`, linked into
`~/.config/pipewire/pipewire.conf.d/`), with no extra app running.
PipeWire reads them when it starts (log in again, or
`systemctl --user restart pipewire`).
- **Speaker tuning** (`60-speakers.conf`, Legion's Realtek ALC257 only):
  - An EQ cuts what the small speakers can't play (below 110 Hz), fills the
    body, tames boxiness and harshness, and adds air.
  - Calf's bass enhancer adds harmonics, so bass is heard even where the
    speakers can't play it.
  - LSP's compressor makes quiet passages louder (about +3 dB below −18 dB).
  - A widener stretches the stereo image.
  - LSP's limiter holds peaks at −1 dB, so nothing distorts.
  - The 3.5 mm jack shares the device, so headphones plugged in there get the
    tuning too.
  - Loudness: how much louder it plays depends on the music, because the
    compressor lifts only what's quiet and the widening adds level only
    where the two channels differ:
    - wide or quiet music comes out up to ~4 dB louder (pink noise at
      −20 dB: +4.2 LU, of which widening +2.1, compressor +1.3, EQ +0.6,
      bass +0.2);
    - loud, already-compressed music (most YouTube) comes out about as loud.

    At high volume, set the slider lower rather than the speakers working
    harder. The makeup gain (`comp:mk`) sets the level: 1.16 lifts quiet
    sound 3 dB, 2.0 lifts it 7.7 dB.
- **EW300 correction** (`61-ew300.conf`, Simgot EW300 DSP over USB-C):
  AutoEQ's parametric EQ from Kazi's measurement. It's a small change: about
  +4 dB near 7.5 kHz, and a little less bass and low-mids.
- Both are WirePlumber *smart filters*:
  - Each sits in front of its own device by itself, whenever that device
    plays.
  - Neither is offered as an output; the sound menu leaves them out.
  - On another laptop or with other earphones they do nothing.
- **Sound tuning switch** in the output menu (click the speaker icon), under
  Mute:
  - It turns off the tuning in front of the current output (the speakers' or
    the EW300's), at once, even for what's playing.
  - Off, the sound goes straight to the device, exactly as without these
    files: on real music, every sample arrives unchanged.
  - It's shown only when that output has one.
  - Its state is kept in `~/.local/state/sound-tuning`; sway puts it back at
    login (`desk menu --restore-tuning`), since PipeWire forgets it when it
    restarts.
- **Headphones 3D (Atmos)**, an output in the sound menu, with its own icon (a
  "3D" in turning arrows) there and on the bar:
  - Places 5.1/7.1 sound from games and films around your head using the
    Dolby Atmos for Headphones profile (an HRIR from HeSuVi).
  - Stereo plays as two speakers in front of you.
  - It plays on to the next output (the EW300 when they're plugged in), so it
    goes through their correction as well. It's made for headphones: on the
    speakers it only sounds odd.
  - `sound/atmos.sh` (or `./install.sh --with atmos`) sets it up:
    - It downloads HeSuVi's official release from SourceForge (27 MB) and
      checks its checksum.
    - It keeps only `atmos.wav` (also checked), in `~/.local/share/hrir/`.
    - It writes `62-headphones-3d.conf` with the profile's path.
  - The profile comes from Dolby's software, so it isn't in this repo.
- It isn't real Atmos: Atmos tracks can't be decoded on Linux. What this
  gives is virtual surround from 5.1/7.1, like the other headphone
  surround systems.
- Tuning by ear: change a value live, and copy it into the file once it
  sounds right, e.g.
  `pw-cli s effect_input.speakers Props '{ params = [ "comp:mk" 1.46 ] }'`
  (quiet sound +5 dB instead of +3). `pw-dump effect_input.speakers` lists
  every control. A restart of PipeWire goes back to the file's values.
- Cost: PipeWire uses 2–3% of one CPU core while sound plays through them,
  and nothing when idle.

## Display Settings (`desk-ui displays`, `rust/src/bin/desk-ui/displays.rs`)

A window for arranging screens, much like Windows' Settings > Display. Open it
with `Mod+Shift+p`, from the button under the brightness slider (click the
brightness icon), or from the notification that pops up when you plug in a
screen. It opens on the screen with the active window, the tablet's too.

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


## Tablet as a Second Screen (`sway/scripts/tablet.sh`)

An Android tablet as an extra screen over Wi-Fi or a USB cable. Turn it on
and off in the display settings (`Mod+Shift+p`, "Tablet screen"), which also
show the addresses to connect to and set the password, quality and orientation.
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
at 1x, 1.5x or 2x the pixels: sharper, but more Wi-Fi and CPU. Orientation
Portrait makes it a tall screen for the tablet held upright: width and
height swapped (1068×1600 and up), so the picture itself is upright and
fills the tablet. Both apply at once if it's on. Its size and scale stay
with these settings: the saved layout keeps only where the tablet goes, so
a reload doesn't put an old size back. A password
change restarts only the stream, so the screen and its windows stay; the
tablet just connects again.

The stream captures up to 120 times a second (`wayvnc -f 120`, what its
author recommends for a steady 60 fps; a still screen costs nothing). AVNC
only speaks Tight (JPEG pictures of what changed), so wayvnc's `--gpu`
H.264 doesn't help with it. To see where a laggy stream loses time,
`TABLET_PERF=1 ~/.config/sway/scripts/tablet.sh restart` restarts it with
wayvnc's performance counters in `$XDG_RUNTIME_DIR/tablet-wayvnc.log`.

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

**Moonlight instead of VNC.** "Stream with" in the tablet settings picks
what streams the screen: VNC (wayvnc, for AVNC) or Moonlight (Sunshine,
for the Moonlight app). Moonlight gets real video, H.264, HEVC or AV1 made
by the GPU, so moving pictures stay smooth where VNC's JPEG pictures stutter.
Changing it while the screen is on restarts only the stream. `tablet.sh`
runs Sunshine with your own config (`~/.config/sunshine`: its login and
paired devices) plus sway's capture of just the tablet's screen, encoded
on the AMD or Intel GPU (VA-API) so the NVIDIA card can stay asleep, and
without sound: the tablet is a screen, so the sound stays on the laptop
(streaming it, Sunshine would make its own output the laptop's default); its
log is `$XDG_RUNTIME_DIR/tablet-sunshine.log`. Sunshine's own service (the
app menu's "Sunshine") streams the laptop's screen instead, on the NVIDIA
card; if it's running, turning the tablet on stops it, as only one can
listen. Sunshine isn't installed by
`install.sh`; on Fedora:

```bash
sudo dnf copr enable lizardbyte/stable
sudo dnf install Sunshine mesa-va-drivers-freeworld   # (the second: AMD's encoder, RPM Fusion)
sudo firewall-cmd --permanent --zone=public --add-port={47984,47989,48010}/tcp --add-port=47998-48000/udp
sudo firewall-cmd --reload
```

With the tablet screen on, open Sunshine's page on the laptop,
https://localhost:47990 (it isn't opened to the network), and make a login
the first time. In Moonlight, add the laptop by its address; it shows a
PIN, which goes in the page's PIN tab. Then open Desktop. Moonlight streams
over UDP, which `adb reverse` can't carry, so it's Wi-Fi only; set its
resolution to the tablet screen's size (Quality) for a sharp picture.

## Claude Code Notifications (`claude/hooks/claude-notify.sh`)
Run by Claude Code's `Stop` and `Notification` hooks:
- **Done** — `Claude · <project> · done in 1m 10s`, with your request and the
  first line of Claude's reply
- **Needs you** — permission prompts show the command or file waiting for
  approval; idle prompts show your last request. Permission prompts and questions
  are critical, so they show during Do Not Disturb
- **Click** a notification to focus the window Claude runs in
- One notification per session, replaced by the next; a sound for each

## Music Cell (waybar, beside the clock)
Visible whenever a player is **Playing** or **Paused** — only disappears when fully stopped.
`desk media` (`rust/src/media.rs`) talks to the players over D-Bus (MPRIS) and
updates the cells only when a player changes something, or as a long title
scrolls; it follows `playerctld` (the player you used last), like `playerctl`:
- **Prev / next** — dedicated buttons (`desk media previous`/`next`)
- **Now playing** — scrolling marquee (artist - title, or just the title when there's no artist), icon swaps play/pause with real status. The cell is a fixed 14 character slots wide (monospace, padded: the play icon, a space and 12 characters of title), so it never changes width with the title; wider scripts (CJK, emoji) are cut with an ellipsis
- **Click the track name** — toggles play/pause (`desk media play-pause`)
- **Cava spectrum visualizer** — 8-bar rainbow histogram driven by real audio (`desk cava`, config in `cava/`). It runs `cava` only while a player is playing or paused
- Always the module closest to the clock, whichever physical side it lands on (see OLED Burn-in Prevention above)

## Notifications
- **swayosd** — OSD for volume/brightness/mic, styled like the bar's menus (`swayosd/style.css`)
- Volume, mic, and brightness are also directly scroll/click-controllable on their waybar icons, not just via the `XF86` media keys — scroll raises/lowers, clicking the volume or mic icon opens a small menu, under the icon, with a level slider at the top (like the brightness one; turning a muted device up unmutes it) and the list to pick the output or mic (`desk-ui menu`, `rust/src/bin/desk-ui/menu.rs`; whatever is playing or recording moves to it, and a Mute switch mutes the active device, and "Sound settings" opens `pavucontrol`), right-clicking mutes. Clicking the brightness icon opens a brightness slider (drag, scroll or arrow keys; never below 1%). Like the speaker's waves, the brightness sun shows the level: hollow when dim, longer rays in the middle, solid when bright; so do the slider's sun and the popup when you scroll or press the brightness keys (`sway/scripts/brightness.sh`: swayosd's own brightness popup has one fixed icon, so it sets the brightness itself and shows swayosd's custom popup with the suns in `icons/`). The menu stays running in the background (started from `sway/config`), so it opens instantly
- The volume icon shows where sound is going: speakers (volume level), headphones, headset, HDMI/DisplayPort (monitor), portable speaker, car or phone, with a Bluetooth mark for Bluetooth devices and a crossed-out version when muted. Muted or at 0%, the cell is greyed out. Hovering shows the device name
- The workspaces pill lists every monitor's workspaces; with two or more monitors, those on an external monitor are drawn as little monitors, on every bar (on the laptop screen's bar and on the external one's alike, so a monitor always means the external screen; with no built-in screen, those on another monitor than the bar's) (a hairline outline shaped like the other chips, on a tiny stand), and the one showing there is outlined in the accent colour, and filled like the active chip while your pointer (the focus) is on that monitor
- Hovering a cell you can use (click or scroll) or a workspace number lifts it slightly with an elastic overshoot and lights it up; clicking a cell that does something presses it into the bar and springs it back up, with a flash and a ripple in its side's colour spreading from its edge (workspace numbers jump while pressed). Display-only cells (memory, disk, CPU, visualizer) stay still. GTK's CSS has no transforms, so cells move by trading top and bottom margin within 6px of headroom (the bar is 36px, cells 30px). `waybar/scripts/click.sh` runs the click actions and plays the jump, since waybar has no pressed state for its cells
- The mic icon is always a mic, with a small badge at its lower right for the mic in use: laptop, headset, Bluetooth, webcam or USB mic. Like the volume cell it shows the level (updating as you scroll) and greys out at 0%; muted, it's crossed out and greyed (`waybar/scripts/mic.sh`). Most mics only report themselves as "Mic", so ones it can't tell apart (like a USB DAC cable with an inline mic) are named in the script's `KIND` list
- **swaync** — full notification daemon + panel (`Mod+n`)
- **Focus mode / DND** — `Mod+Shift+n` or right-click the waybar bell icon toggles Do Not Disturb; the icon switches to a crossed-out bell while muted

## Idle & Lock
Handled by `swayidle`, launched from `sway/scripts/idle.sh` (restarted on every sway start/reload):
- Screen dims to 1% after **3 minutes** of inactivity
- On battery: the laptop locks and suspends after **10 minutes** of inactivity
- On the charger: the screen locks after **19 minutes** of inactivity and the display powers off 2 seconds later. It doesn't suspend by itself. A computer without a battery counts as always on the charger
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

## Dark Mode
- GTK4, GTK3, and Qt apps all use dark theme via gsettings + `QT_QPA_PLATFORMTHEME=gtk3`

## Urgent Windows
- 3px bright red border box on urgent windows
- Blinking workspace indicator in waybar

## Google Meet
- The meeting's pop-out window floats and is sticky, so it stays in view on
  every workspace, at 348x511 to start with. A meeting in a window of its
  own and a browser window with a Meet tab stay tiled (`desk meet --watch`,
  `tests/meet-float-check.sh`)
- Chrome gives that window no edges to drag, so it gets a 1px border of
  sway's, like every floating window: resize it with Mod + right-drag
  anywhere on the window (or drag that hairline)
- It opens at 348x511 (350x513 with the border); a size you drag it to
  stays, as the watcher sizes each window only when it appears (and once more
  300 ms later, since Chrome first asks for its tiled size)

## Usage Tracking (`desk aw-watcher`, `rust/src/aw.rs`)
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

**`Mod+Shift+t`** turns tracking off (a popup says so; the notification panel
doesn't keep it), and on again
at the next press. Off lasts until then or the next login; the dashboard
stays up with what was recorded (`sway/scripts/tracking.sh`, which lists
the trackers it switches).

The focused-window and AFK data use ActivityWatch's standard bucket names, so the
dashboard's Activity view, top apps and categories work out of the box; background
media shows in the Timeline view.
