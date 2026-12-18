# Displays: scaling and multiple monitors

[← README](../README.md)

## Display Scaling

The laptop screen starts at scale `1.5` (HiDPI), set by `output` lines in
`sway/config`. Change it, and anything else about a screen, in the display
settings (`Mod+Shift+p`, see [features](features.md#display-settings-desk-ui-displays-rustsrcbindesk-uidisplaysrs)):
they save per monitor to `~/.config/sway/outputs`, which `sway/config`
includes after its own lines, so yours win.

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

Symlink it (already in step 4 of [the installation](install.md)) and the normal **Sway** session in GDM will
automatically pick up the external monitor — no custom session entry needed.

> **Do not** set `WLR_DRM_DEVICES` in `~/.config/environment.d/` — it applies
> to all user systemd services and will cause a login loop if sway fails to start.

### Default output lines (1080p external)

| Output | Resolution | Refresh | Position | Scale |
|--------|-----------|---------|----------|-------|
| `eDP-1` / `eDP-2` (laptop) | 2560×1600 | 165 Hz | 0,0 | 1.5 |
| `HDMI-A-1` (external) | 1920×1080 | 100 Hz | 1707,0 | 1 |

Adaptive sync (FreeSync) is not supported on the external panel.

### Workspace layout

Workspaces 1–5 are pinned to the laptop screen, 6–10 to the external monitor:
the HDMI one, or else the tablet's virtual screen (it reports itself as
"Unknown Unknown Unknown", the name the `workspace` lines use), so the tablet behaves like
a monitor (it starts on workspace 6, `Mod+6`…`Mod+0` open there, and they move
back to it when it returns). Adjust the `workspace N output` lines in
`sway/config` to change the split.
