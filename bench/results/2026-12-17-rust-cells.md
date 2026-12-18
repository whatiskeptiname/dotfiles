# 2026-12-17: the GPU, clock and visualiser cells in Rust

`bench/perf-bench.sh 15c5eae 763e048`: `refactor/desk-rs` before and after
the bar switched to `desk gpu`, `desk pomodoro status` and `desk cava`
(763e048). CPU is in seconds per minute of wall time (60 s = one core busy).

Runs: 3 × 60 s idle per scenario (hidden headless sway).

| | `15c5eae` | `763e048` |
|---|---|---|
| Compositor, idle (CPU/min) | 0.37 s | 0.39 s |
| Compositor, idle with effects | 0.57 s | 0.55 s |
| Bar drawing (CPU/min) | 0.58 s | 0.63 s |
| Scripts the bar polls (CPU/min) | 5.25 s | 1.23 s |
| Bar + all scripts + daemons (CPU/min) | 8.25 s | 4.03 s |
| Total idle (CPU/min) | 8.62 s | 4.42 s |
| Total idle with effects (CPU/min) | 8.86 s | 4.59 s |
| Bar memory | 55 MB | 54 MB |
| Compositor memory | 120 MB | 120 MB |
| Bar CPU per click | 33 ms | 34 ms |
| Bar CPU per scroll step | 6.7 ms | 6.4 ms |
| Total idle, each run (s) | 8.7 / 8.5 / 8.7 | 4.5 / 4.5 / 4.3 |
| Total idle with effects, each run (s) | 8.9 / 8.8 / 8.9 | 4.6 / 4.6 / 4.5 |

## What it says

- Idle halves: 8.6 -> 4.4 s CPU a minute (14% -> 7% of a core), close to the
  ~4 s estimated in 2026-12-17-script-cost.md. The three runs of each agree
  to 0.2 s.
- Nearly all of it is the scripts the bar polls (5.3 -> 1.2 s).
- `main` measured 14.4 s earlier the same day (2026-12-17-three-versions.md,
  another session): about 70% less than that.
- Clicks, scrolls and memory are unchanged.

## Later the same day: cells that keep running (d0b538a)

`bench/perf-bench.sh d0b538a`, later that evening: the clock and
GPU cells run as long as the bar does instead of starting every 1-2 s,
nvidia-smi runs every 10 s instead of 2 while the bar shows the other GPU,
and cava runs only while a player is playing or paused (none was).

| | `763e048` | `d0b538a` |
|---|---|---|
| Bar drawing (CPU/min) | 0.63 s | 0.26 s |
| Scripts the bar polls (CPU/min) | 1.23 s | 0.00 s |
| Total idle (CPU/min) | 4.42 s | 1.12 s |
| Total idle, each run (s) | 4.5 / 4.5 / 4.3 | 1.0 / 1.0 / 1.4 |
| Total idle with effects, each run (s) | 4.6 / 4.6 / 4.5 | 1.3 / 7.3 / 1.3 |
| Bar CPU per click | 34 ms | 29 ms |

- Idle: 4.4 -> 1.1 s a minute (`main`: 14.4 s, measured that morning).
- While music plays, cava runs as before: add about 1 s a minute.
- The 7.3 s run with effects is unexplained. The same setup measured again,
  30 s at a time, gave 1.3-1.5 s in all six complete runs. Three more had no
  bar: one at the moment the live sway was reloaded, which then ended every
  session's waybar (fixed since, sway/scripts/stop-own.sh); the other two
  probably the same.
