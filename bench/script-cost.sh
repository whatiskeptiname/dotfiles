#!/bin/bash
# What each of the desktop's scripts costs: CPU per run (and per minute for
# the ones that keep running), and how much of it is bash itself, the most
# a rewrite in Rust could save (a Rust version still runs nvidia-smi, pactl,
# swaymsg...). Run in the hidden test session (tests/nested-shot.sh), each
# run of a script in a cgroup of its own (bench/script-cost.py), so its
# CPU counts everything it starts, background work included.
#
# Usage: bench/script-cost.sh [-o OUT.md] [-r] [CASE...]
#   CASE  names from the list below (default: all)
#   -r    also the Rust versions (desk ...), where there are any
#   -o    also write the table (markdown) to OUT.md
#
# Nothing live is touched: stand-ins replace what would act on the real
# desktop (rofi chooses nothing, swaylock, brightnessctl, pkill, pw-play,
# notify-send, swayosd-client, swayidle, systemctl), and runtime and config
# files go to a scratch folder. Their (tiny) cost is in the totals. cava
# and mic.sh listen to the real audio server (as the bar's own copies do). Not
# measured: share-audio.sh (changes the real audio routing), osd-start.sh
# (stops any swayosd-server by name, the live one too) and tablet.sh (needs
# the tablet).
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out="" rust=0
while getopts "o:r" o; do
    case $o in o) out=$OPTARG ;; r) rust=1 ;; *) sed -n '9,12p' "$0"; exit 2 ;; esac
done
shift $((OPTIND - 1))
w=$(mktemp -d "${TMPDIR:-/tmp}/script-cost.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$w"' EXIT
cargo build -q --release --bins --examples --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
"$repo/tests/dry-run.sh" "$w/dry" > /dev/null
cp "$w/dry/waybar-runtime.css" "$w/live.css"
mkdir -p "$w/stubs" "$w/playing" "$w/times" "$w/conf" "$w/pomo-idle" "$w/pomo-run" "$w/gpu"

stub() {  # name, body (sh)
    printf '#!/bin/sh\n%s\n' "$2" > "$w/stubs/$1"; chmod +x "$w/stubs/$1"
}
stub rofi 'exit 1'
stub swaylock 'exit 0'
stub brightnessctl 'case "$*" in *-m*) echo "amdgpu_bl1,backlight,120,47%,255" ;; esac'
stub pkill 'exit 0'
stub pw-play 'exit 0'
stub notify-send 'case "$*" in *-p*) echo 7 ;; esac'
stub swayosd-client 'exit 0'
stub swayidle 'exit 0'
stub systemctl 'exit 0'
printf '#!/bin/sh\necho Playing\n' > "$w/playing/playerctl"; chmod +x "$w/playing/playerctl"
echo 'trap '"'"'times > "$BENCH_TIMES/$$"'"'"' EXIT' > "$w/bash-env"
now=$(date +%s)
printf 'phase=work\nstatus=running\nend=%s\nleft=0\ncount=1\nview=timer\nalt=0\n' $((now + 3000)) > "$w/pomo-run/waybar-pomodoro"
cat > "$w/claude.json" <<'EOF'
{"hook_event_name": "Notification", "message": "Claude needs your permission to use Bash", "cwd": "/tmp/project", "session_id": "bench", "transcript_path": "/nonexistent"}
EOF

s=$repo/sway/scripts b=$repo/waybar/scripts d="$repo/rust/target/release/desk"
fake=$repo/rust/target/release/examples/fake-mpris   # a stand-in player
cases=(
    # what starting any case costs (the shell that runs it): subtract it
    "nothing=each:60:/bin/true"
    # the bar re-runs these: pomodoro every second, gpu every 2 s
    "pomodoro-status-idle=each:60:env XDG_RUNTIME_DIR=$w/pomo-idle XDG_CONFIG_HOME=$w/conf $b/pomodoro.sh status ∶"
    "pomodoro-status-running=each:60:env XDG_RUNTIME_DIR=$w/pomo-run XDG_CONFIG_HOME=$w/conf $b/pomodoro.sh status ∶"
    "gpu=each:30:env XDG_RUNTIME_DIR=$w/gpu $b/gpu.sh"
    # these keep running
    "cava-viz-idle=for:60:$b/cava-viz.sh"
    "cava-viz-playing=for:60:env PATH=$w/playing:$PATH $b/cava-viz.sh"
    "mic-idle=for:60:$b/mic.sh"
    "battery-alert=for:60:env XDG_RUNTIME_DIR=$w $s/battery-alert.sh"
    "charger-sound=for:60:env XDG_RUNTIME_DIR=$w $s/charger-sound.sh"
    # once per action
    "click=each:20:env WAYBAR_RUNTIME_CSS=$w/live.css $b/click.sh pulseaudio true"
    "click-scroll=each:20:env WAYBAR_RUNTIME_CSS=$w/live.css $b/click.sh --scroll pulseaudio true"
    "brightness=each:20:$s/brightness.sh raise"
    "notify-osd-dnd=each:20:$s/notify-osd.sh dnd-toggle"
    "window-switcher=each:10:$s/window-switcher.sh"
    "powermenu=each:10:$s/powermenu.sh"
    "lock=each:10:$s/lock.sh"
    "battery-pulse-on=each:10:env WAYBAR_RUNTIME_CSS=$w/live.css $b/battery-pulse.sh on"
    "battery-pulse-off=each:10:env WAYBAR_RUNTIME_CSS=$w/live.css $b/battery-pulse.sh off"
    "claude-notify=each:10:$repo/claude/hooks/claude-notify.sh < $w/claude.json"
    # at login or reload
    "burn-in=each:3:$repo/tests/dry-run.sh $w/dry2"
    "fx=each:5:$s/fx.sh top"
    "idle=each:10:$s/idle.sh"
    "swaync-start=main:5:$s/swaync-start.sh"
    "panels-start=main:3:$s/panels-start.sh"
)
if (( rust )); then
    cases+=(
        "rust-pomodoro-status-idle=each:60:env XDG_RUNTIME_DIR=$w/pomo-idle XDG_CONFIG_HOME=$w/conf $d pomodoro status ∶"
        "rust-gpu=each:30:env XDG_RUNTIME_DIR=$w/gpu $d gpu"
        # as the bar runs them
        "rust-pomodoro-watch=for:60:env XDG_RUNTIME_DIR=$w/pomo-idle XDG_CONFIG_HOME=$w/conf $d pomodoro --watch ∶"
        "rust-gpu-watch=for:60:env XDG_RUNTIME_DIR=$w/gpu $d gpu --watch"
        "rust-cava-idle=for:60:$d cava"
        "rust-cava-playing=for:60:bash -c '$fake A B & exec $d cava'"
    )
fi
if (( $# )); then  # only the named ones
    keep=()
    for c in "${cases[@]}"; do for n in "$@"; do [[ ${c%%=*} == "$n" ]] && keep+=("$c"); done; done
    cases=("${keep[@]}")
fi

# The GPU's name is looked up once per boot (lspci): done before measuring.
XDG_RUNTIME_DIR=$w/gpu "$b/gpu.sh" > /dev/null 2>&1
printf '%q ' "${cases[@]}" > "$w/cases"
live_rt=/run/user/$(id -u)
SHOT_WAIT=0.2 SHOT_SETUP="
    export PATH='$w/stubs':\$PATH BASH_ENV='$w/bash-env' BENCH_TIMES='$w/times'
    export PULSE_SERVER=unix:$live_rt/pulse/native   # cava and mic.sh only read from it
    swaync > /dev/null 2>&1 & sleep 1
    XDG_RUNTIME_DIR='$live_rt' DBUS_SESSION_BUS_ADDRESS='unix:path=$live_rt/bus' \
        systemd-run --user --scope -p Delegate=yes --quiet -- \
        env XDG_RUNTIME_DIR=\"\$XDG_RUNTIME_DIR\" DBUS_SESSION_BUS_ADDRESS=\"\$DBUS_SESSION_BUS_ADDRESS\" \
        python3 '$here/script-cost.py' '$w/result.json' $(cat "$w/cases") 2> '$w/progress'
" "$repo/tests/nested-shot.sh" "$w/end.png" true > /dev/null 2>&1
[[ -s $w/result.json ]] || { echo "FAIL: no results"; cat "$w/progress"; exit 1; }

python3 - "$w/result.json" <<'EOF' | tee ${out:+"$out"}
import json, sys
r = json.load(open(sys.argv[1]))
print("| Script | How it runs | CPU | of which bash's own process | Notes |")
print("|---|---|---|---|---|")
for name, v in r.items():
    if v["mode"] == "for":
        parts = ", ".join(f"{k} {s:.2f}" for k, s in v["by_program"].items() if s >= 0.005)
        print(f"| {name} | keeps running | {v['cpu_s_per_min']:.2f} s/min | | {parts} |")
    else:
        own = "–" if v["bash_own_ms"] is None else f"{v['bash_own_ms']:.1f} ms"
        how = "until it returns" if v["mode"] == "main" else f"{v['runs']} runs"
        print(f"| {name} | {how} | {v['cpu_ms']:.1f} ms/run (median {v['cpu_ms_median']:.1f}) | {own} | wall {v['wall_ms']:.0f} ms |")
EOF
