# 2026-12-17: `main` (1b2b3ac), `ui-revamp` (bbc4305), `refactor/desk-rs` (15c5eae)

After the Python and the bar's polled cells (cpu, media) moved to Rust.
`bench/perf-bench.sh -o bench/results/2026-12-17-three-versions.md main
ui-revamp refactor/desk-rs`: each ref's own bar in the hidden headless sway,
with the notification daemon and one window. CPU is in seconds per minute
of wall time (60 s = one core busy). Same laptop as the 2026-12-16 baseline.

Runs: 3 × 60 s idle per scenario (hidden headless sway).

| | `main` | `ui-revamp` | `refactor/desk-rs` |
|---|---|---|---|
| Compositor, idle (CPU/min) | 0.31 s | 0.32 s | 0.41 s |
| Compositor, idle with effects | – | 0.50 s | 0.54 s |
| Bar drawing (CPU/min) | 0.79 s | 0.86 s | 0.56 s |
| Scripts the bar polls (CPU/min) | 9.21 s | 9.34 s | 5.19 s |
| Bar + all scripts + daemons (CPU/min) | 14.10 s | 14.42 s | 8.07 s |
| Total idle (CPU/min) | 14.41 s | 14.74 s | 8.48 s |
| Total idle with effects (CPU/min) | – | 15.10 s | 8.44 s |
| Bar memory | 50 MB | 54 MB | 54 MB |
| Compositor memory | 117 MB | 120 MB | 121 MB |
| Bar CPU per click | 17 ms | 31 ms | 32 ms |
| Bar CPU per scroll step | 3.9 ms | 5.4 ms | 5.8 ms |

## What it says

- `refactor/desk-rs` idles at 8.5 s CPU a minute, 42% less than `main`
  (14.4 s) and `ui-revamp` (14.7 s): from 24% of a core to 14%.
- 4.1 s of the 6.3 s saved is the scripts the bar polls (9.3 → 5.2 s):
  `desk cpu` and `desk media` run for as long as the bar does and print
  when something changes, instead of the bar starting a script every
  second. The other ~2 s is in the programs outside the bar's polling.
  What's left there is `gpu.sh` (every 2 s, ~4.5 s/min) and
  `pomodoro.sh status` (every second, ~0.9 s/min): see
  2026-12-17-script-cost.md.
- The bar draws less too (0.86 → 0.56 s), probably because the
  long-running cells only send a line when it changed (`desk cpu` does), so
  the bar redraws less often. Not checked cell by cell.
- `main` and `ui-revamp` measured within 0.7 s of the 2026-12-16 runs.
- Clicks and scrolls cost the same as on `ui-revamp` (click.sh is still
  bash and still reloads the stylesheet twice per click).
- The compositor is ~0.1 s a minute higher on `refactor/desk-rs`; not
  looked into.
