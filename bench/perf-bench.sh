#!/bin/bash
# Performance benchmark: compares the CPU and memory cost of the bar, its
# scripts and the window effects between git refs, in the hidden headless
# sway of tests/nested-shot.sh (nothing runs on the live desktop). Made to
# compare the shell/Python scripts with their Rust replacements.
#
# Usage: bench/perf-bench.sh [-n RUNS] [-s SECONDS] [-o OUT.md] [REF...]
#   REF      git refs to compare (default: main and the current branch)
#   -n RUNS  runs of each scenario, averaged (default 3)
#   -s SECS  length of an idle measurement (default 60)
#   -o FILE  also write the results table (markdown) to FILE
#
# Per ref, each scenario starts the ref's own bar (top, full config), the
# notification daemon and one window, waits 8 s, then measures with
# bench/measure.py:
#   idle     SECS of nothing: the compositor, the bar's drawing, the scripts
#            it polls and the long-running ones (cava, media, mic)
#   idle-fx  the same with the ref's SwayFX effects (sway/scripts/fx.sh),
#            if it has them
#   clicks   20 clicks on the volume cell, one a second (the ref's click.sh
#            with a do-nothing action), minus 20 s idle: CPU per click
#   scrolls  30 scroll steps in 3 s, minus 5 s idle: CPU per step
# A run in which the bar wasn't there from start to end is thrown away and
# done again (3 tries, then the benchmark stops).
# What it can't see: the graphics card's share of the effects (blur, mostly).
#
# Each ref is unpacked with git archive (no checkout); refs with the Rust
# program (rust/) get it built there (cargo). Its bar is built by
# tests/dry-run.sh if it has one; older refs (before the dry run existed)
# get a copy of their burn-in.sh with every live side effect removed
# (wallpaper, border colours, restarting the bar, ~/.cache): the script
# stops if any is left. click.sh is pointed at the test bar's stylesheet,
# never the live one.
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
runs=3 secs=60 out=""
while getopts "n:s:o:" o; do
    case $o in
        n) runs=$OPTARG ;; s) secs=$OPTARG ;; o) out=$OPTARG ;;
        *) sed -n '9,13p' "$0"; exit 2 ;;
    esac
done
shift $((OPTIND - 1))
refs=("$@")
(( ${#refs[@]} )) || refs=(main "$(git -C "$repo" rev-parse --abbrev-ref HEAD)")

work=$(mktemp -d "${TMPDIR:-/tmp}/perf-bench.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$work"' EXIT

cat > "$work/win.py" <<'EOF'
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk
GLib.set_prgname("bench.window")
Gtk.init()
w = Gtk.Window(title="bench window")
w.set_child(Gtk.Label(label="bench window"))
w.present()
GLib.MainLoop().run()
EOF

build() {  # $1 ref, $2 dir → $2/src (the ref's files), $2/rt (its bar), $2/click.sh
    local ref=$1 d=$2
    mkdir -p "$d/src" "$d/rt"
    git -C "$repo" archive "$ref" | tar -x -C "$d/src" || return 1
    if [[ -f $d/src/rust/Cargo.toml ]]; then   # the desk program: built, not in git
        cargo build -q --release --manifest-path "$d/src/rust/Cargo.toml" || return 1
    fi
    if [[ -x $d/src/tests/dry-run.sh ]]; then
        BURN_IN_POSITION=top "$d/src/tests/dry-run.sh" "$d/rt" > /dev/null || return 1
    else
        sed -e "s|\$HOME/Documents/self/dotfiles|$d/src|g" \
            -e "s|/tmp/waybar-runtime|$d/rt/waybar-runtime|g" \
            -e "s|\$HOME/\.cache/|$d/rt/|g" \
            -e '/swaymsg/d' -e '/pkill/d' -e '/waybar -c/d' -e '/current-wallpaper/d' \
            "$d/src/sway/scripts/burn-in.sh" > "$d/burn-in-safe.sh"
        if grep -n -E 'swaymsg|pkill|kill |waybar -c|\$HOME|/tmp/waybar' "$d/burn-in-safe.sh"; then
            echo "FAIL: $ref: burn-in.sh still has a live side effect (above)"; return 1
        fi
        BURN_IN_POSITION=top bash "$d/burn-in-safe.sh" > /dev/null 2>&1
        [[ -s $d/rt/waybar-runtime.jsonc ]] || { echo "FAIL: $ref: no bar built"; return 1; }
    fi
    # Scripts the bar runs: the ref's own, not the live ones.
    sed -i -e "s|~/\.config/waybar/scripts|$d/src/waybar/scripts|g" \
           -e "s|~/\.config/sway/scripts|$d/src/sway/scripts|g" "$d/rt/waybar-runtime.jsonc"
    sed "s|/tmp/waybar-runtime\.css|$d/live.css|g" "$d/src/waybar/scripts/click.sh" > "$d/click.sh"
}

session() {  # $1 dir, $2 fx (0/1), $3 snippet run after the warm-up (measures)
    local d=$1
    cp "$d/rt/waybar-runtime.css" "$d/live.css"
    SHOT_WAIT=0.2 SHOT_SETUP="
        export WAYBAR_RUNTIME_CSS='$d/live.css'
        $( [[ $2 == 1 ]] && echo "bash '$d/src/sway/scripts/fx.sh' top > /dev/null 2>&1" )
        swaync > /dev/null 2>&1 &
        python3 '$work/win.py' > /dev/null 2>&1 &
        waybar -c '$d/rt/waybar-runtime.jsonc' -s '$d/live.css' > '$d/waybar.log' 2>&1 &
        sleep 8
        $3" "$repo/tests/nested-shot.sh" "$d/end.png" true > /dev/null 2>&1
}

measured() {  # $1 dir, $2 fx, $3 snippet, $4... the results it must write
    local d=$1 fx=$2 snippet=$3 try f ok; shift 3
    for try in 1 2 3; do
        rm -f "$@"
        session "$d" "$fx" "$snippet"
        ok=1; for f in "$@"; do [[ -s $f ]] || ok=; done
        [[ -n $ok ]] && return
        echo "   try $try: the bar wasn't there the whole time; its last lines:" >&2
        tail -n 5 "$d/waybar.log" | sed 's/^/     /' >&2
    done
    echo "FAIL: no complete run in 3 tries" >&2; exit 1
}

m="python3 '$here/measure.py'"
for ref in "${refs[@]}"; do
    name=${ref//\//-}
    d=$work/$name
    echo "== $ref" >&2
    build "$ref" "$d" || exit 1
    fx=0; [[ -f $d/src/sway/scripts/fx.sh ]] && fx=1
    for i in $(seq "$runs"); do
        echo "   run $i/$runs: idle" >&2
        measured "$d" 0 "$m '$d/idle-$i.json' $secs" "$d/idle-$i.json"
        if (( fx )); then
            echo "   run $i/$runs: idle with effects" >&2
            measured "$d" 1 "$m '$d/idlefx-$i.json' $secs" "$d/idlefx-$i.json"
        fi
        echo "   run $i/$runs: clicks, scrolls" >&2
        measured "$d" 0 "
            $m '$d/cidle-$i.json' 20
            ( for k in \$(seq 20); do bash '$d/click.sh' pulseaudio true & sleep 1; done ) &
            $m '$d/clicks-$i.json' 20; sleep 1
            $m '$d/sidle-$i.json' 5
            ( for k in \$(seq 30); do bash '$d/click.sh' --scroll pulseaudio true & sleep 0.1; done ) &
            $m '$d/scrolls-$i.json' 5; sleep 1" "$d"/{cidle,clicks,sidle,scrolls}-"$i".json
    done
done

python3 - "$work" "$runs" "$secs" "${refs[@]}" <<'EOF' | tee ${out:+"$out"}
import json, sys
from pathlib import Path
from statistics import mean
work, runs, secs, refs = Path(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3]), sys.argv[4:]

def load(d, kind):
    return [json.loads(p.read_text()) for i in range(1, runs + 1)
            if (p := d / f"{kind}-{i}.json").exists()]

def per_min(xs, key):
    return mean(x[key] for x in xs) * 60 / secs if xs else None

def fmt(v, unit="s", nd=2):
    return "–" if v is None else f"{v:.{nd}f} {unit}"

rows = []
for ref in refs:
    d = work / ref.replace("/", "-")
    idle, idlefx = load(d, "idle"), load(d, "idlefx")
    clicks, cidle = load(d, "clicks"), load(d, "cidle")
    scrolls, sidle = load(d, "scrolls"), load(d, "sidle")
    total = lambda xs: (mean(x["sway_cpu"] + x["other_cpu"] for x in xs) * 60 / secs) if xs else None
    click = mean(c["waybar_self"] - i["waybar_self"] for c, i in zip(clicks, cidle)) / 20 * 1000
    scroll = mean(s["waybar_self"] - i["waybar_self"] for s, i in zip(scrolls, sidle)) / 30 * 1000
    each = lambda xs: " / ".join(f"{total([x]):.1f}" for x in xs) or "–"
    rows.append((ref, [
        fmt(per_min(idle, "sway_cpu")), fmt(per_min(idlefx, "sway_cpu")),
        fmt(per_min(idle, "waybar_self")), fmt(per_min(idle, "waybar_children")),
        fmt(per_min(idle, "other_cpu")), fmt(total(idle)), fmt(total(idlefx)),
        fmt(mean(x.get("waybar_rss_kb", 0) for x in idle) / 1024, "MB", 0),
        fmt(mean(x.get("sway_rss_kb", 0) for x in (idlefx or idle)) / 1024, "MB", 0),
        fmt(click, "ms", 0), fmt(scroll, "ms", 1), each(idle), each(idlefx)]))

labels = ["Compositor, idle (CPU/min)", "Compositor, idle with effects",
          "Bar drawing (CPU/min)", "Scripts the bar polls (CPU/min)",
          "Bar + all scripts + daemons (CPU/min)", "Total idle (CPU/min)",
          "Total idle with effects (CPU/min)", "Bar memory", "Compositor memory",
          "Bar CPU per click", "Bar CPU per scroll step",
          "Total idle, each run (s)", "Total idle with effects, each run (s)"]
print(f"Runs: {runs} × {secs:g} s idle per scenario (hidden headless sway).\n")
print("| | " + " | ".join(f"`{r}`" for r, _ in rows) + " |")
print("|---|" + "---|" * len(rows))
for i, label in enumerate(labels):
    print(f"| {label} | " + " | ".join(v[i] for _, v in rows) + " |")
EOF
