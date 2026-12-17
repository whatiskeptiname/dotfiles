#!/bin/bash
# Checks that `desk pomodoro status`, `desk gpu` and `desk cava` print what
# pomodoro.sh status, gpu.sh and cava-viz.sh print, for the same inputs:
# timer states (including ones whose phase has just ended: the alerts and
# the saved state too), this machine's GPUs, and canned cava frames.
# Scratch runtime and config folders; notify-send, pw-play, playerctl and
# cava are stand-ins. Output compared as JSON (key order aside).
# Usage: tests/rust-cells-check.sh
set -u
repo=$(cd "$(dirname "$0")/.." && pwd)
b=$repo/waybar/scripts desk=$repo/rust/target/release/desk
w=$(mktemp -d "${TMPDIR:-/tmp}/rust-cells.XXXXXX")
trap 'rm -rf "$w"' EXIT
cargo build -q --release --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
mkdir -p "$w/bin"
printf '#!/bin/sh\necho "$*" >> "%s/calls"\n' "$w" > "$w/bin/notify-send"
printf '#!/bin/sh\necho "pw-play $*" >> "%s/calls"\n' "$w" > "$w/bin/pw-play"
printf '#!/bin/sh\ncat "%s/player" 2>/dev/null\n' "$w" > "$w/bin/playerctl"
# cava: four canned frames (one empty), then ends: so do both programs.
printf '#!/bin/sh\nprintf "0;7;3;9;1;2;5;6;\\n\\n2;2;2;2;2;2;2;2;\\n1;-1;4;\\n"\n' > "$w/bin/cava"
chmod +x "$w/bin/"*
export PATH=$w/bin:$PATH
fails=0
fail() { echo "FAIL: $*"; fails=$((fails + 1)); }
same() {  # a b: equal as JSON
    python3 -c 'import json,sys; sys.exit(json.loads(sys.argv[1]) != json.loads(sys.argv[2]))' "$1" "$2" 2>/dev/null
}

# --- pomodoro: each state run through both, from the same files ---
now=$(date +%s)
states=(
    ""                                                            # no state file: idle
    "phase=idle status= end=0 left=0 count=0 view=timer alt=1"    # idle, long date
    "phase=work status=running end=$((now + 754)) left=0 count=1 view=timer alt=0"
    "phase=work status=running end=$((now + 754)) left=0 count=1 view=clock alt=0"
    "phase=short status=paused end=0 left=61 count=2 view=timer alt=0"
    "phase=work status=ready end=0 left=1500 count=2 view=timer alt=0"
    "phase=long status=running end=$((now + 3000)) left=0 count=4 view=timer alt=0"
    "phase=work status=running end=$((now - 5)) left=0 count=3 view=timer alt=0"   # ends: long break
    "phase=work status=running end=$((now - 5)) left=0 count=1 view=clock alt=0"   # ends: short break
    "phase=short status=running end=$((now - 1)) left=0 count=1 view=timer alt=0"  # ends: waits
)
confs=("" $'WORK=50\nSHORT=10\nLONG=20\nLONG_EVERY=3\nSOUND=0\nAUTOSTART=1')
run_pair() {  # conf-index state-index: both, from the same files
    for who in sh rs; do
        d=$w/p-$1-$2-$who
        rm -rf "$d"; mkdir -p "$d/run" "$d/conf"
        [ -n "${confs[$1]}" ] && printf '%s\n' "${confs[$1]}" > "$d/conf/waybar-pomodoro.conf"
        [ -n "${states[$2]}" ] && printf '%s\n' ${states[$2]} > "$d/run/waybar-pomodoro"
        : > "$w/calls"
        if [ $who = sh ]; then cmd=("$b/pomodoro.sh" status ∶); else cmd=("$desk" pomodoro status ∶); fi
        XDG_RUNTIME_DIR=$d/run XDG_CONFIG_HOME=$d/conf "${cmd[@]}" > "$d/out"
        sleep 0.2   # pw-play runs in the background
        sort "$w/calls" > "$d/calls"
    done
}
for c in "${!confs[@]}"; do
    for s in "${!states[@]}"; do
        # The clock and countdown move each second: redo a pair that ran
        # across one.
        for _ in 1 2 3 4 5; do
            t0=$(date +%s); run_pair "$c" "$s"; [ "$(date +%s)" = "$t0" ] && break
        done
        a=$w/p-$c-$s-sh r=$w/p-$c-$s-rs
        same "$(cat "$a/out")" "$(cat "$r/out")" || fail "pomodoro conf $c state $s: $(cat "$a/out") vs $(cat "$r/out")"
        cmp -s "$a/calls" "$r/calls" || fail "pomodoro conf $c state $s alerts: $(cat "$a/calls") vs $(cat "$r/calls")"
        if [ -f "$a/run/waybar-pomodoro" ]; then
            cmp -s "$a/run/waybar-pomodoro" "$r/run/waybar-pomodoro" || fail "pomodoro conf $c state $s: saved state differs"
        fi
    done
done
echo "pomodoro: $(( ${#confs[@]} * ${#states[@]} )) cases"

# --- gpu: this machine's GPUs; readings move, so a few tries ---
mkdir -p "$w/g-sh" "$w/g-rs"
XDG_RUNTIME_DIR=$w/g-sh "$b/gpu.sh" > /dev/null   # names looked up (lspci) once
cp "$w/g-sh/waybar-gpu-names" "$w/g-rs/" 2>/dev/null
for idx in 0 1 2; do
    ok=
    for _ in 1 2 3 4 5; do
        echo $idx > "$w/g-sh/waybar-gpu-index"; echo $idx > "$w/g-rs/waybar-gpu-index"
        a=$(XDG_RUNTIME_DIR=$w/g-sh "$b/gpu.sh") r=$(XDG_RUNTIME_DIR=$w/g-rs "$desk" gpu)
        same "$a" "$r" && { ok=1; break; }
        sleep 0.3
    done
    [ -n "$ok" ] || fail "gpu index $idx: $a vs $r"
done
cmp -s "$w/g-sh/waybar-gpu-names" "$w/g-rs/waybar-gpu-names" || fail "gpu: names cache differs"
echo "gpu: $(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["tooltip"].count("\n\n") + 1)' "$a") tooltip parts"

# --- cava: the same frames, playing and not ---
for st in Playing Paused Stopped ""; do
    printf '%s' "$st" > "$w/player"
    a=$(HOME=$w "$b/cava-viz.sh") r=$(HOME=$w "$desk" cava)
    [ "$a" = "$r" ] || fail "cava ($st): $(printf %q "$a") vs $(printf %q "$r")"
done
echo "cava: 4 player states"

(( fails )) && { echo "FAIL: $fails"; exit 1; }
echo ok
