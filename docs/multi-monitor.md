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

### Which GPU draws what

sway draws everything on the AMD GPU (card1, first in `WLR_DRM_DEVICES`) and
opens the NVIDIA one only to drive the HDMI port. Apps use the AMD GPU unless
told otherwise. The bar and its menus and panels draw without a GPU. GTK 4
programs that keep running would load NVIDIA's Vulkan driver too, which keeps
that card awake (its fine-grained power management can otherwise turn it off),
so two of them get only the other GPU's driver:

- the notification daemon, by the swaync drop-in (`swaync/systemd/no-nvidia.conf`)
- the volume/brightness popup, by `sway/scripts/osd-start.sh`, which asks
  `sway/scripts/vk-driver.sh` for the AMD or Intel driver: 83 MB instead of 184

`cat /sys/bus/pci/devices/0000:01:00.0/power/runtime_status` shows whether
the NVIDIA card is `active` or `suspended`.

### HDMI port switch: let the NVIDIA card sleep

sway itself keeps the NVIDIA card awake (about 4 W) while it has it for the
HDMI port. The display settings (`Mod+Shift+p`) have an **HDMI port** switch.
Off, `sway/environment` gives sway only card1 from the next login: the card
sleeps until a CUDA program (training, `nvidia-smi`) wakes it, and the HDMI
port stays dark. sway takes its GPUs once, when it starts, so the switch
can't take effect before the next login; its hint says so meanwhile. It's
saved in `~/.local/state/hdmi-port` (`off`, or `on`; no file is on).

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
