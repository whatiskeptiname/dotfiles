#!/usr/bin/env python3
"""bench/measure.py OUT.json SECONDS: run inside the hidden test session
(bench/perf-bench.sh). Records, over SECONDS, the CPU seconds of the hidden
sway (found from $SWAYSOCK) and of every other process of the session (its
XDG_RUNTIME_DIR), children reaped meanwhile included, split for waybar into
its own drawing and the scripts it runs; and memory (RSS) at the end.
Writes nothing and exits 1 if the bar wasn't there from start to end: such
a run would count as a bar that costs nothing."""
import json
import os
import re
import sys
import time

RT = os.environ["XDG_RUNTIME_DIR"]
SWAY = int(re.search(r"\.(\d+)\.sock$", os.environ["SWAYSOCK"]).group(1))
ME = {os.getpid(), os.getppid()}
TCK = os.sysconf("SC_CLK_TCK")
PAGE_KB = os.sysconf("SC_PAGE_SIZE") // 1024


def ours():
    for d in os.listdir("/proc"):
        if not d.isdigit() or int(d) in ME:
            continue
        pid = int(d)
        try:
            env = open(f"/proc/{d}/environ", "rb").read().split(b"\0")
        except OSError:
            env = []   # sway hides its environment (cap_sys_nice)
        if pid == SWAY or f"XDG_RUNTIME_DIR={RT}".encode() in env:
            yield pid


def stat(pid):
    """(name, own cpu s, reaped children's cpu s, rss kB)"""
    s = open(f"/proc/{pid}/stat").read()
    name = s[s.index("(") + 1:s.rindex(")")]
    f = s[s.rindex(")") + 2:].split()
    return (name, (int(f[11]) + int(f[12])) / TCK, (int(f[13]) + int(f[14])) / TCK,
            int(f[21]) * PAGE_KB)


def snap():
    out = {}
    for p in ours():
        try:
            out[p] = stat(p)
        except OSError:
            pass
    return out


def main(path, seconds):
    a = snap()
    time.sleep(seconds)
    b = snap()
    if not any(name == "waybar" and a.get(p, ("",))[0] == "waybar" for p, (name, *_) in b.items()):
        sys.exit("measure.py: the bar wasn't running from start to end")
    res = {"seconds": seconds, "sway_cpu": 0.0, "other_cpu": 0.0,
           "waybar_self": 0.0, "waybar_children": 0.0, "procs": {}}
    for p, (name, own, kids, rss) in b.items():
        _, own0, kids0, _ = a.get(p, (name, 0.0, 0.0, 0))
        d = (own - own0) + (kids - kids0)
        res["sway_cpu" if p == SWAY else "other_cpu"] += d
        if name == "waybar":
            res["waybar_self"] += own - own0
            res["waybar_children"] += kids - kids0
            res["waybar_rss_kb"] = rss
        if p == SWAY:
            res["sway_rss_kb"] = rss
        e = res["procs"].setdefault(name, {"cpu": 0.0, "rss_kb": 0, "count": 0})
        e["cpu"] += d
        e["rss_kb"] += rss
        e["count"] += 1
    with open(path, "w") as f:
        json.dump(res, f, indent=1)


if __name__ == "__main__":
    main(sys.argv[1], float(sys.argv[2]))
