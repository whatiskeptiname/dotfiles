# dotfiles

Sway + Waybar on Fedora (Wayland), with the bar's cells, menus and panels written in Rust.

![The desktop: the bar, three terminals](./images/desktop.png)

- **A bar that moves:** its position, colours, wallpaper and cell order change on every start, so nothing burns into an OLED screen
- **Menus on the bar:** volume, mic and brightness sliders and device pickers, a pomodoro timer on the clock, notifications
- **Display settings** (`Mod+Shift+p`): arrange screens, resolution, scale, duplicate, and an Android tablet as a second screen
- **Light on the machine:** about 1 s of CPU a minute at idle (`desk` and `desk-ui`, in `rust/`)
- **Battery care:** low-battery alerts, sleep before it runs out, an 80% charge limit
- **Sound tuning:** a Dolby-style chain for the laptop speakers, an EQ correction for in-ear monitors, and a 3D headphone output (PipeWire filters, switchable in the volume menu)

## Install

On Fedora:

```bash
git clone https://github.com/whatiskeptiname/dotfiles.git ~/Documents/self/dotfiles
cd ~/Documents/self/dotfiles
./install.sh --dry-run   # what it would change
./install.sh             # packages, build, links; safe to run again
./install.sh --check     # verify
```

It backs up anything in the way, and lists what needs you (a sudo password, logging in to Sway). Optional parts: `./install.sh --help`. Agents: see [AGENTS.md](AGENTS.md). The steps by hand: [docs/install.md](docs/install.md).

## Docs

| | |
|---|---|
| [Installation](docs/install.md) | Packages, links into `~/.config`, optional parts |
| [Keybindings](docs/keybindings.md) | Every shortcut |
| [Features](docs/features.md) | What each part does, with screenshots |
| [Displays](docs/multi-monitor.md) | Scaling, hybrid NVIDIA + AMD, monitor layout |
| [Screen sharing](docs/screen-sharing.md) | Sharing a screen or window from Chrome on sway |
| [Benchmark](docs/benchmark.md) | Measuring the bar's CPU and memory cost |
| [CUDA setup](docs/cuda-setup-notes.md) | NVIDIA driver and CUDA on Fedora |

Releases: [v1.0 → v3.0](https://github.com/whatiskeptiname/dotfiles/releases).
