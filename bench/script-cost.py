#!/usr/bin/env python3
"""bench/script-cost.py OUT.json CASE...: run by bench/script-cost.sh, in
the hidden test session and in a systemd scope of its own (Delegate=yes),
so each run of a script gets a cgroup of its own: its CPU counts every
process it starts, background ones included, and nothing else.

Each case is NAME=MODE:COUNT:COMMAND (COMMAND run by bash -c, env from
script-cost.sh):
  each:N:CMD   run it N times, one after another: CPU per run (what it and
               everything it started used until all of it ended, max 15 s)
  for:S:CMD    a long-running one: started, 5 s to settle, then S seconds:
               CPU per minute, split by program (bash, cava, ...), the
               short-lived ones it ran in between lumped as "short-lived"
  main:N:CMD   one that leaves daemons running: CPU until it returns, N runs
               (its daemons then stopped)

Bash's own share: every bash started reads $BASH_ENV, whose EXIT trap
writes `times` (its own CPU, then its waited children's) to
$BENCH_TIMES/PID. The script's own process is the one measured; its
subshells count as its children, so its own CPU is the least a rewrite
saves."""
import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

CG = Path("/sys/fs/cgroup" + open("/proc/self/cgroup").read().strip().split("::")[1])
TIMES = Path(os.environ["BENCH_TIMES"])
TCK = os.sysconf("SC_CLK_TCK")


def usage(cg):
    stat = dict(line.split() for line in (cg / "cpu.stat").read_text().splitlines())
    return int(stat["usage_usec"]) / 1e6


def procs(cg):
    return [int(p) for p in (cg / "cgroup.procs").read_text().split()]


def kill_all(cg):
    for _ in range(50):
        pids = procs(cg)
        if not pids:
            return
        for p in pids:
            try:
                os.kill(p, signal.SIGKILL)
            except OSError:
                pass
        time.sleep(0.05)


def own(pid):
    """A bash's own CPU (s) from its `times` at exit, if it wrote it."""
    try:
        first = (TIMES / str(pid)).read_text().splitlines()[0].split()
    except (OSError, IndexError):
        return None
    secs = lambda t: int(t.split("m")[0]) * 60 + float(t.split("m")[1].rstrip("s"))  # noqa: E731
    return secs(first[0]) + secs(first[1])


def start(cg, cmd):
    def into():
        (cg / "cgroup.procs").write_text(str(os.getpid()))
    return subprocess.Popen(["bash", "-c", cmd], preexec_fn=into, stdin=subprocess.DEVNULL,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def run_each(name, n, cmd, until_done=True):
    runs = []
    for i in range(n):
        cg = CG / f"{name}-{i}"
        cg.mkdir()
        t0 = time.monotonic()
        # `exec` so the measured bash is the script itself, not a wrapper
        p = start(cg, f"exec {cmd}")
        p.wait()
        wall = time.monotonic() - t0
        if until_done:
            end = time.monotonic() + 15
            while procs(cg) and time.monotonic() < end:
                time.sleep(0.02)
        cpu = usage(cg)
        kill_all(cg)
        cg.rmdir()
        runs.append({"cpu": cpu, "own": own(p.pid), "wall": wall})
        time.sleep(0.1)
    cpus = sorted(r["cpu"] for r in runs)
    owns = [r["own"] for r in runs if r["own"] is not None]
    return {"mode": "each", "runs": n, "cpu_ms": 1000 * sum(cpus) / n,
            "cpu_ms_median": 1000 * cpus[n // 2],
            "bash_own_ms": 1000 * sum(owns) / len(owns) if owns else None,
            "wall_ms": 1000 * sum(r["wall"] for r in runs) / n}


def tree_stats(cg):
    out = {}
    for p in procs(cg):
        try:
            s = open(f"/proc/{p}/stat").read()
        except OSError:
            continue
        name = s[s.index("(") + 1:s.rindex(")")]
        f = s[s.rindex(")") + 2:].split()
        out[p] = (name, (int(f[11]) + int(f[12])) / TCK)
    return out


def run_for(name, secs, cmd):
    cg = CG / name
    cg.mkdir()
    start(cg, f"exec {cmd}")
    time.sleep(5)
    u0, a = usage(cg), tree_stats(cg)
    time.sleep(secs)
    u1, b = usage(cg), tree_stats(cg)
    kill_all(cg)
    cg.rmdir()
    total = (u1 - u0) * 60 / secs
    by = {}
    for p, (pname, t) in b.items():
        if p in a:
            by[pname] = by.get(pname, 0) + (t - a[p][1]) * 60 / secs
    by["short-lived"] = max(0.0, total - sum(by.values()))
    return {"mode": "for", "seconds": secs, "cpu_s_per_min": total,
            "by_program": {k: round(v, 3) for k, v in sorted(by.items(), key=lambda kv: -kv[1])}}


def main(out, cases):
    res = {}
    for case in cases:
        name, spec = case.split("=", 1)
        mode, count, cmd = spec.split(":", 2)
        print(f"   {name}", file=sys.stderr, flush=True)
        if mode == "each":
            res[name] = run_each(name, int(count), cmd)
        elif mode == "main":
            res[name] = run_each(name, int(count), cmd, until_done=False) | {"mode": "main"}
        else:
            res[name] = run_for(name, int(count), cmd)
        Path(out).write_text(json.dumps(res, indent=1) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
