# Installation

[← README](../README.md)

For Fedora. `./install.sh` does all of this by itself (see `./install.sh --help`); these are the same steps by hand. They link the files from a clone at `~/Documents/self/dotfiles`; change the paths for another place.

## 1. Install dependencies

```bash
sudo dnf install sway waybar swaylock swayidle rofi kitty thunar jq libnotify \
  wireplumber brightnessctl pulseaudio-utils pavucontrol grim slurp swappy \
  copyq network-manager-applet blueman playerctl \
  pipewire-utils sound-theme-freedesktop gtk4-layer-shell ImageMagick pciutils \
  xdg-desktop-portal-wlr xdg-desktop-portal-gtk wl-mirror wayvnc android-tools \
  pipewire-module-filter-chain-lv2 lsp-plugins-lv2 calf 7zip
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
sudo dnf copr enable phynecs/swayosd
sudo dnf install swayosd
```

Install swaync (notification center):
```bash
sudo dnf copr enable erikreider/SwayNotificationCenter
sudo dnf install SwayNotificationCenter
```

Optional: SwayFX, a drop-in build of sway that adds rounded window corners,
soft shadows (falling away from the bar, as if lit from it, so they flip
when the bar does), dimmed unfocused windows, and blur behind the bar and
menus. Its window animations stay off: with them on, SwayFX 0.6 shows only
the wallpaper when you switch to a workspace from one with a fullscreen
window (a fullscreen video). The bar's menus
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

## 2. Clone the repo

```bash
git clone https://github.com/whatiskeptiname/dotfiles.git ~/Documents/self/dotfiles
```

## 3. Create config directories

```bash
mkdir -p ~/.config/sway/scripts
mkdir -p ~/.config/waybar
```

## 4. Symlink sway configs

```bash
ln -s ~/Documents/self/dotfiles/sway/config                    ~/.config/sway/config
ln -s ~/Documents/self/dotfiles/sway/environment               ~/.config/sway/environment
for f in ~/Documents/self/dotfiles/sway/scripts/*.sh; do ln -sf "$f" ~/.config/sway/scripts/; done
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

## 5. Symlink waybar configs

```bash
ln -s ~/Documents/self/dotfiles/waybar/config.jsonc ~/.config/waybar/config.jsonc
ln -s ~/Documents/self/dotfiles/waybar/style.css    ~/.config/waybar/style.css
ln -s ~/Documents/self/dotfiles/waybar/colors       ~/.config/waybar/colors
ln -s ~/Documents/self/dotfiles/waybar/scripts      ~/.config/waybar/scripts
mkdir -p ~/.config/cava
ln -s ~/Documents/self/dotfiles/cava/config         ~/.config/cava/config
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
# With an NVIDIA card beside the AMD one: keeps swaync off that card (~100 MB less memory)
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
Beside an NVIDIA card it gets only the other GPU's Vulkan driver, like swaync
(see [displays](multi-monitor.md#which-gpu-draws-what)).
The window switcher's look is `rofi/switcher.rasi` (over `spotlight.rasi`),
found next to `window-switcher.sh`.

### Sound tuning
The speaker tuning and the EW300 correction ([features](features.md#sound-tuning-sound)),
and optionally the Headphones 3D output (downloads its profile, 27 MB):
```bash
mkdir -p ~/.config/pipewire/pipewire.conf.d
ln -s ~/Documents/self/dotfiles/sound/pipewire/*.conf ~/.config/pipewire/pipewire.conf.d/
~/Documents/self/dotfiles/sound/atmos.sh
systemctl --user restart pipewire   # or log in again
```

## 6. Symlink starship config

```bash
ln -s ~/Documents/self/dotfiles/starship/starship.toml ~/.config/starship.toml
```

## 7. Make scripts executable

```bash
chmod +x ~/Documents/self/dotfiles/sway/scripts/*.sh
chmod +x ~/Documents/self/dotfiles/waybar/scripts/*.sh
```

## 8. Disable dunst (if installed)

swaync handles all notifications. If dunst is running it will conflict:
```bash
pkill dunst
# Check it's not in autostart:
ls ~/.config/autostart/
```

## 9. Set up usage tracking (optional)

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

## 10. Claude Code notifications (optional)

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

## 11. Start sway

Log out and select **Sway** from your display manager, or run `sway` from a TTY.

---

## What gets installed

### Core
| App | Purpose |
|-----|---------|
| `sway` | Wayland tiling window manager |
| `waybar` | Status bar |
| `swaylock` | Lock screen |
| `swayidle` | Idle management (auto-lock + display off) |
| `rofi` | App launcher, window switcher, power menu |
| `jq` | Parses `swaymsg`'s window tree for the window switcher (`Mod+Tab`); builds the JSON for the waybar script modules |
| `ImageMagick` / `magick` | Frosts the wallpaper under the bar (`burn-in.sh`); without it no wallpaper is set |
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
| `pulseaudio-utils` / `pactl` | The volume and mic menus' device lists, the mic cell, and sharing computer audio in calls |
| `pavucontrol` | GUI mixer — "Sound settings" in the volume and mic menus |
| `pciutils` / `lspci` | The GPU cell's GPU names (read once, while the GPU is awake) |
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
| `pipewire-module-filter-chain-lv2` | Lets PipeWire's filters load LV2 plugins (the speaker tuning) |
| `lsp-plugins-lv2`, `calf` | The speaker tuning's compressor and limiter (LSP) and bass enhancer (Calf) |
| `7zip` / `7z` | Unpacks HeSuVi for the Headphones 3D profile (`sound/atmos.sh`) |

### Screenshot
| App | Purpose |
|-----|---------|
| `grim` | Wayland screen capture |
| `slurp` | Region selection |
| `swappy` | Screenshot annotation & save |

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
