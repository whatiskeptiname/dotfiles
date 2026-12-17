# 2026-12-17: what each script costs, and the Rust versions

`bench/script-cost.sh -r` on `refactor/desk-rs`: each script run in the
hidden headless sway, each run in a cgroup of its own, so its CPU counts
everything it starts (background work too). Stand-ins replace what would
act on the real desktop (rofi, swaylock, brightnessctl, notify-send, ...).
"bash's own process" is the script's own CPU, without the programs it
runs: the least a rewrite saves. `nothing` is what starting any case costs
(the shell that runs it; waybar starts its scripts through one too).
The NVIDIA GPU was awake, so both GPU cells ran nvidia-smi (~20 ms).

| Script | How it runs | CPU | of which bash's own process | Notes |
|---|---|---|---|---|
| nothing | 60 runs | 2.9 ms/run (median 3.0) | – | wall 14 ms |
| pomodoro-status-idle | 60 runs | 15.4 ms/run (median 16.4) | 7.7 ms | wall 25 ms |
| pomodoro-status-running | 60 runs | 18.1 ms/run (median 18.9) | 8.3 ms | wall 27 ms |
| gpu | 30 runs | 149.3 ms/run (median 151.3) | 11.0 ms | wall 151 ms |
| cava-viz-idle | keeps running | 1.88 s/min | | cava 1.11, short-lived 0.46, bash 0.31 |
| cava-viz-playing | keeps running | 2.00 s/min | | cava 1.11, bash 0.71, short-lived 0.18 |
| mic-idle | keeps running | 0.00 s/min | |  |
| battery-alert | keeps running | 0.01 s/min | | battery-alert.s 0.01 |
| charger-sound | keeps running | 0.00 s/min | |  |
| click | 20 runs | 34.1 ms/run (median 36.3) | 8.2 ms | wall 23 ms |
| click-scroll | 20 runs | 34.8 ms/run (median 35.9) | 9.0 ms | wall 25 ms |
| brightness | 20 runs | 12.0 ms/run (median 12.5) | – | wall 20 ms |
| notify-osd-dnd | 20 runs | 18.2 ms/run (median 19.8) | 5.4 ms | wall 27 ms |
| window-switcher | 10 runs | 18.3 ms/run (median 19.4) | 6.7 ms | wall 26 ms |
| powermenu | 10 runs | 8.4 ms/run (median 8.5) | 5.4 ms | wall 18 ms |
| lock | 10 runs | 30.1 ms/run (median 30.4) | 5.2 ms | wall 40 ms |
| battery-pulse-on | 10 runs | 6.8 ms/run (median 7.4) | 6.8 ms | wall 19 ms |
| battery-pulse-off | 10 runs | 12.7 ms/run (median 12.8) | 6.9 ms | wall 36 ms |
| claude-notify | 10 runs | 75.0 ms/run (median 77.7) | 5.9 ms | wall 20 ms |
| burn-in | 3 runs | 44.6 ms/run (median 46.1) | 6.3 ms | wall 50 ms |
| fx | 5 runs | 33.6 ms/run (median 33.6) | 8.6 ms | wall 54 ms |
| idle | 10 runs | 7.1 ms/run (median 7.5) | – | wall 17 ms |
| swaync-start | until it returns | 15.4 ms/run (median 15.6) | 6.2 ms | wall 28 ms |
| panels-start | until it returns | 20.2 ms/run (median 22.9) | 7.0 ms | wall 29 ms |
| rust-pomodoro-status-idle | 60 runs | 4.2 ms/run (median 4.2) | – | wall 15 ms |
| rust-pomodoro-status-running | 60 runs | 4.3 ms/run (median 4.3) | – | wall 15 ms |
| rust-gpu | 30 runs | 31.1 ms/run (median 31.2) | – | wall 47 ms |
| rust-cava-viz-idle | keeps running | 1.57 s/min | | cava 1.10, short-lived 0.40, desk 0.07 |
| rust-cava-viz-playing | keeps running | 1.29 s/min | | cava 1.09, short-lived 0.13, desk 0.07 |

## Per minute, for the ones the bar keeps running

| Cell | How often | bash | Rust |
|---|---|---|---|
| clock / pomodoro (`pomodoro.sh status`) | every second | 0.92–1.09 s/min | 0.25–0.26 s/min |
| GPU (`gpu.sh`) | every 2 s | 4.48 s/min | 0.93 s/min |
| music visualiser (`cava-viz.sh`), no music | always | 1.88 s/min | 1.57 s/min |
| music visualiser, playing | always | 2.00 s/min | 1.29 s/min |
| **The three, no music** | | **7.3 s/min** | **2.8 s/min** |

## What it says

- The GPU cell is the expensive one: 149 ms a run, 4.5 s a minute (7.5%
  of a core), nearly all of it the ~25 small programs it starts (cat,
  grep, cut, xargs, pgrep, sed, fans.sh). In Rust it's 31 ms, most of that
  nvidia-smi (needed while the GPU is awake).
- The clock cell: 15–18 ms → 4 ms a run. In bash, cal, jq and the shell
  itself; Rust makes the calendar itself.
- The visualiser: cava itself (1.1 s/min) stays. The bash loop that colours
  its bars (0.3–0.7 s/min) becomes 0.07 s/min. The rest is the
  `playerctl status` check once a second (0.13–0.4 s/min), which the Rust
  version still starts: asking the players over D-Bus instead would
  remove most of it.
- Together the three would drop from 7.3 to 2.8 s a minute: the idle
  total measured on 2026-12-17 (8.5 s/min) would fall to about 4 s/min.
  That's an estimate from these runs. Measured with the bar afterwards:
  4.4 s/min (2026-12-17-rust-cells.md).
- Everything else costs nothing between uses (mic.sh, battery-alert.sh,
  charger-sound.sh wait for events: 0.00–0.01 s/min) or 7–75 ms once per
  click, key press or login. In Rust those would save milliseconds per
  action, which nobody would notice.
