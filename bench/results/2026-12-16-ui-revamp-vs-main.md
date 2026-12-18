# 2026-12-16: `ui-revamp` (d48811e) against `main`

The baseline before the scripts move to Rust. Measured with the method of
`bench/perf-bench.sh` (by hand, before it was a script): the hidden
headless sway, each ref's own bar (top, full config), the notification
daemon and one window; 3 runs × 60 s idle per setup, 2 runs of clicks and
scrolls. Fedora 44, SwayFX 0.6, waybar 0.15, a 16-thread laptop.

CPU is in seconds per minute of wall time (60 s = one core busy).

| | `main` | `ui-revamp` | `ui-revamp` with effects |
|---|---|---|---|
| Compositor (sway) | 0.32 s | 0.31 s | 0.50 s |
| Bar drawing (waybar itself) | 0.80 s | 0.85 s | 0.84 s |
| Scripts the bar polls each second | 8.9 s | 9.1 s | 9.2 s |
| Bar + all scripts + daemons | 13.4 s | 14.0 s | 14.2 s |
| **Total idle** | **13.7 s (23% of a core)** | **14.3 s** | **14.7 s (24.5%)** |
| Bar memory | 50 MB | 54 MB | 54 MB |
| Compositor memory | 117 MB | 117 MB | 120 MB |
| Bar CPU per click | 15 ms | 31 ms | – |
| Bar CPU per scroll step | 3 ms | 5 ms | – |

Per process, idle, one 60 s run (`main` / `ui-revamp`):

| Process | CPU/min | Memory |
|---|---|---|
| waybar (drawing + the scripts it polls) | 9.7 s / 9.7 s | 50 / 54 MB |
| bash (long-running scripts: media, cava, mic) | 1.9 s / 2.4 s | 13 MB |
| cava | 0.9 s / 0.9 s | 10 MB |
| dbus-daemon | 0.4 s / 0.4 s | 5 MB |

## What it says

- `ui-revamp` costs about 1 CPU-second a minute more than `main` at idle
  (+1.6% of one core): the effects ~0.2 s, the scripts ~0.6 s (number
  padding in cpu.sh / gpu.sh / mic.sh).
- A click costs twice what it did: click.sh makes waybar reload the whole
  stylesheet twice per click, and the stylesheet grew (8 → 13 KB).
- The largest cost is the same on both: ~9 s a minute (15% of a core) is
  the bar starting scripts every second (cpu.sh, gpu.sh, pomodoro.sh and
  two playerctl checks for the media buttons). That's what a Rust rewrite
  (one long-running process, no fork per update) should cut the most.
- Not measured: the graphics card's share of the effects (blur behind the
  bar is redrawn whenever something under it or in it changes, the cava
  visualiser included).

Rerun after the migration: `bench/perf-bench.sh -o bench/results/<date>-<what>.md main <branch>`.
