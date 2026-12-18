# Screen Sharing (Wayland / PipeWire)

[← README](../README.md)

Screen sharing in Chrome/Chromium on Sway requires `xdg-desktop-portal-wlr` properly wired into the systemd user session. Sharing a single window needs sway 1.12 or later (wlroots 0.20); older versions can share only a whole screen.

## What's configured

| File | Purpose |
| ---- | ------- |
| `~/.config/xdg-desktop-portal/portals.conf` | Routes screen-cast and screenshot requests to the wlr backend |
| `~/.config/xdg-desktop-portal-wlr/config` | Sets max framerate for screencasts |
| `~/.config/chromium-flags.conf` | Enables PipeWire capture + native Wayland mode in Chromium |

The sway config (`sway/config`) also starts `sway-session.target` and imports the Wayland env vars into the systemd user session so the portal services can start.

## Setup

### 1. Install packages

```bash
sudo dnf install wlroots xdg-desktop-portal xdg-desktop-portal-wlr xdg-desktop-portal-gtk pipewire pipewire-utils
```

Fedora 44 ships sway 1.11, which shares whole screens only. SwayFX 0.6 (`./install.sh --with swayfx`, or the steps in [the installation](install.md)) is built on wlroots 0.20 like sway 1.12, so it shares single windows too.

### 2. Create portal backend config

```bash
mkdir -p ~/.config/xdg-desktop-portal
cat > ~/.config/xdg-desktop-portal/portals.conf << 'EOF'
[preferred]
default=wlr;gtk
org.freedesktop.impl.portal.ScreenCast=wlr
org.freedesktop.impl.portal.Screenshot=wlr
EOF
```

### 3. Configure xdg-desktop-portal-wlr

```bash
mkdir -p ~/.config/xdg-desktop-portal-wlr
cat > ~/.config/xdg-desktop-portal-wlr/config << 'EOF'
[screencast]
max_framerate=60
EOF
```

### 4. Configure Chromium

```bash
cat > ~/.config/chromium-flags.conf << 'EOF'
--enable-features=WebRTCPipeWireCapturer
--ozone-platform=wayland
EOF
```

### 5. Wire sway into the systemd user session

`sway/config` already has these lines:

```sh
exec dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP=sway QT_QPA_PLATFORMTHEME=gtk3
exec sh -c 'systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP SWAYSOCK; systemctl --user start thunar.service'
exec systemctl --user start sway-session.target
```

`sway-session.target` comes with the sway package and pulls in
`graphical-session.target`, which the portal service requires.

### 6. Reload

```bash
systemctl --user start xdg-desktop-portal-wlr.service xdg-desktop-portal.service
```

Then restart Chromium.

## Sharing a specific window

With sway 1.12 or SwayFX 0.6, the screen-share dialog in Chrome/Meet/Zoom/Discord shows individual windows natively — just click the window you want to share. No fullscreen workaround needed.
