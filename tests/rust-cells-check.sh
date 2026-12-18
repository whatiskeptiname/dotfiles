#!/bin/bash
# Checks that `desk pomodoro status`, `desk gpu` and `desk cava` print what
# pomodoro.sh status, gpu.sh and cava-viz.sh print, for the same inputs:
# timer states (including ones whose phase has just ended: the alerts and
# the saved state too), this machine's GPUs, and canned cava frames.
# Then the cells as the bar runs them (--watch, and desk cava): a click shows
# at once, cava runs only while a player does, and they end with the bar.
# Scratch runtime and config folders; notify-send, pw-play, playerctl and
# cava are stand-ins. Output compared as JSON (key order aside).
# Usage: tests/rust-cells-check.sh
set -u
repo=$(cd "$(dirname "$0")/.." && pwd)
b=$repo/waybar/scripts desk=$repo/rust/target/release/desk
fake=$repo/rust/target/release/examples/fake-mpris
w=$(mktemp -d "${TMPDIR:-/tmp}/rust-cells.XXXXXX")
trap 'rm -rf "$w"' EXIT
cargo build -q --release --bins --examples --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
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

close() {  # a b: the same but for live readings that moved a little
    python3 - "$1" "$2" <<'EOF' 2>/dev/null
import json, re, sys
a, b = (json.loads(x) for x in sys.argv[1:])
flat = lambda v: "|".join(f"{k}={v[k]}" for k in sorted(v)).replace("\u2007", "")
a, b = flat(a), flat(b)
near = lambda x, y: abs(int(x) - int(y)) <= max(20, int(x) // 20)
sys.exit(not (re.sub(r"\d+", "#", a) == re.sub(r"\d+", "#", b)
              and all(map(near, re.findall(r"\d+", a), re.findall(r"\d+", b)))))
EOF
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

# --- gpu: this machine's GPUs; the readings move between the two ---
mkdir -p "$w/g-sh" "$w/g-rs"
XDG_RUNTIME_DIR=$w/g-sh "$b/gpu.sh" > /dev/null   # names looked up (lspci) once
cp "$w/g-sh/waybar-gpu-names" "$w/g-rs/" 2>/dev/null
for idx in 0 1 2; do
    ok=
    for _ in 1 2 3 4 5; do
        echo $idx > "$w/g-sh/waybar-gpu-index"; echo $idx > "$w/g-rs/waybar-gpu-index"
        a=$(XDG_RUNTIME_DIR=$w/g-sh "$b/gpu.sh") r=$(XDG_RUNTIME_DIR=$w/g-rs "$desk" gpu)
        close "$a" "$r" && { ok=1; break; }
        sleep 0.3
    done
    [ -n "$ok" ] || fail "gpu index $idx: $a vs $r"
done
cmp -s "$w/g-sh/waybar-gpu-names" "$w/g-rs/waybar-gpu-names" || fail "gpu: names cache differs"
echo "gpu: $(python3 -c 'import json,sys; print(json.loads(sys.argv[1])["tooltip"].count("\n\n") + 1)' "$a") tooltip parts"

# --- cava: the same frames, playing and not. cava-viz.sh asks playerctl (a
# stand-in), desk cava the bus (its own, with a stand-in player) ---
cat > "$w/on-bus.sh" <<EOF
#!/bin/bash
[ -n "\$1" ] && { "$fake" A B "\$1" > /dev/null & f=\$!; for _ in {1..50}; do gdbus introspect --session -d org.mpris.MediaPlayer2.fake -o /org/mpris/MediaPlayer2 > /dev/null 2>&1 && break; sleep 0.05; done; }
HOME=$w timeout 1 "$desk" cava
[ -z "\$f" ] || kill \$f   # it would outlive the bus
EOF
for st in Playing Paused Stopped ""; do
    printf '%s' "$st" > "$w/player"
    a=$(HOME=$w "$b/cava-viz.sh") r=$(dbus-run-session -- bash "$w/on-bus.sh" "$st" 2>/dev/null)
    [ "$a" = "$r" ] || fail "cava ($st): $(printf %q "$a") vs $(printf %q "$r")"
done
echo "cava: 4 player states"

# A player that comes, goes and comes back: cava runs only meanwhile.
mkdir -p "$w/bin2"
printf '#!/bin/sh\necho $$ >> "%s/cavas"\nwhile :; do echo "1;2;3;"; sleep 0.03; echo "3;2;1;"; sleep 0.03; done\n' "$w" > "$w/bin2/cava"
chmod +x "$w/bin2/cava"
cat > "$w/comes-and-goes.sh" <<EOF
#!/bin/bash
alive() { n=0; for p in \$(cat "$w/cavas" 2>/dev/null); do kill -0 \$p 2>/dev/null && n=\$((n + 1)); done; echo "\$1 \$n \$(tail -n 1 "$w/cava.out" | grep -c span)"; }
until_is() { for _ in {1..40}; do [ "\$(alive "\$1")" = "\$1 \$2" ] && break; sleep 0.05; done; alive "\$1"; }
PATH=$w/bin2:\$PATH HOME=$w "$desk" cava > "$w/cava.out" & d=\$!
sleep 0.5; alive none
"$fake" A B > /dev/null & f=\$!; until_is playing "1 1"
kill \$f; until_is gone "0 0"
"$fake" A B Paused > /dev/null & f=\$!; until_is paused "1 1"
kill \$f \$d
EOF
got=$(dbus-run-session -- bash "$w/comes-and-goes.sh" 2>/dev/null | tr '\n' ',')
want="none 0 0,playing 1 1,gone 0 0,paused 1 1,"
[ "$got" = "$want" ] || fail "cava as a player comes and goes: $got, not $want"

# --- the cells that keep running: the one-shot's line first, then a
# change of their state file at once; and they end when the bar goes ---
runs() {  # name, state file, its new text, what the new line must have, command...
    local name=$1 file=$2 text=$3 want=$4 t0 ms= line p; shift 4
    rm -f "$w/fifo"; mkfifo "$w/fifo"
    "$@" --watch > "$w/fifo" & p=$!
    exec 7< "$w/fifo"
    read -r -t 3 line <&7 || fail "$name: nothing printed"
    [[ $line != *"$want"* ]] || fail "$name: has $want before the change"
    # The clock prints each second anyway: change it 0.3 s after a tick, so
    # the next one can't pass for the answer.
    [ "$name" = pomodoro ] && read -r -t 3 line <&7
    sleep 0.3
    t0=$(date +%s%N); printf "$text" > "$file.new"; mv "$file.new" "$file"
    while read -r -t 3 line <&7; do [[ $line == *"$want"* ]] && { ms=$(( ($(date +%s%N) - t0) / 1000000 )); break; }; done
    [ -n "$ms" ] && (( ms < 150 )) || fail "$name: the change showed after ${ms:-never} ms (max 150)"
    exec 7<&-   # the bar goes
    for _ in {1..30}; do kill -0 $p 2>/dev/null || break; sleep 0.1; done
    kill -0 $p 2>/dev/null && { fail "$name: still running without the bar"; kill $p; }
    echo "$name --watch: a change shows after ${ms:-?} ms"
}
mkdir -p "$w/w/conf"; cp "$w/g-rs/waybar-gpu-names" "$w/w/"
export XDG_RUNTIME_DIR=$w/w XDG_CONFIG_HOME=$w/w/conf
runs pomodoro "$w/w/waybar-pomodoro" 'phase=short\nstatus=paused\nleft=61\n' '01:01' "$desk" pomodoro
runs gpu "$w/w/waybar-gpu-index" '1\n' 'dedicated, shown' "$desk" gpu

(( fails )) && { echo "FAIL: $fails"; exit 1; }
echo ok
