# Performance benchmark

[← README](../README.md)

`bench/perf-bench.sh [-n RUNS] [-s SECONDS] [-o OUT.md] [REF...]` compares the
CPU and memory cost of the bar, its scripts and the SwayFX effects between
git refs (default: `main` and the current branch), in the hidden headless sway
of `tests/nested-shot.sh`, so nothing runs on your desktop: idle, idle with
effects, CPU per click and per scroll step. Each ref is unpacked with `git
archive`, and its click script is pointed at the test bar, never the live one.
Results so far are in [`bench/results/`](../bench/results/). The 2026-12-16 baseline is before the
scripts move to Rust: most of the idle cost there is the bar starting scripts
every second. A run in which the bar wasn't there the whole time is done again.

`bench/script-cost.sh [-r] [-o OUT.md] [CASE...]` measures each script on its own:
CPU per run, or per minute for the ones that keep running, and how much of it is
bash itself. `-r` adds the Rust versions (`desk ...`).
