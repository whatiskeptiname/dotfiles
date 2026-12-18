# dotfiles

Sway + Waybar on Fedora (Wayland), with the bar's cells, menus and panels written in Rust.

![The desktop: the bar, three terminals](./images/desktop.png)

- **A bar that moves:** its position, colours, wallpaper and cell order change on every start, so nothing burns into an OLED screen
- **Menus on the bar:** volume, mic and brightness sliders and device pickers, a pomodoro timer on the clock, notifications
- **Display settings** (`Mod+Shift+p`): arrange screens, resolution, scale, duplicate, and an Android tablet as a second screen
- **Light on the machine:** about 1 s of CPU a minute at idle (`desk` and `desk-ui`, in `rust/`)
- **Battery care:** low-battery alerts, sleep before it runs out, an 80% charge limit

## Install

On Fedora:

```bash
git clone https://github.com/whatiskeptiname/dotfiles.git ~/Documents/self/dotfiles
cd ~/Documents/self/dotfiles
sudo dnf install sway waybar swaylock swayidle rofi kitty jq gtk4-layer-shell cava playerctl \
  rust cargo gtk4-devel gtk4-layer-shell-devel pulseaudio-libs-devel
cargo build --release --manifest-path rust/Cargo.toml
```

Then link the configs into `~/.config`: see [docs/install.md](docs/install.md) for every step, the optional parts and the full package list.

## Docs

| | |
|---|---|
| [Installation](docs/install.md) | Packages, links into `~/.config`, optional parts |
| [Keybindings](docs/keybindings.md) | Every shortcut |
| [Features](docs/features.md) | What each part does, with screenshots |
| [Displays](docs/multi-monitor.md) | Scaling, hybrid NVIDIA + AMD, monitor layout |
| [Screen sharing](docs/screen-sharing.md) | Sharing a screen or window from Chrome on sway |
| [Benchmark](docs/benchmark.md) | Measuring the bar's CPU and memory cost |

Releases: [v1.0 → v3.0](https://github.com/whatiskeptiname/dotfiles/releases).
