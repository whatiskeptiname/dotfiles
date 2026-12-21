#!/bin/bash
# Checks sway/scripts/tablet.sh with the real wayvnc in the hidden test
# session: "on" makes the virtual screen and streams it with a 120 fps cap
# (wayvnc's author: 120 to get a steady 60), "off" ends both, and
# TABLET_PERF=1 logs wayvnc's performance counters. With STREAM=moonlight
# in the tablet settings, "on" streams with Sunshine instead (sway's
# capture, the AMD/Intel GPU's encoder, only the tablet's screen, no sound:
# the laptop's sound stays where it is), and
# "restart" switches to whichever is chosen now. If Sunshine's own service
# holds the port (started from the app menu: it streams the laptop's screen),
# "on" stops it first. A throwaway home with
# a wayvnc config listening on 127.0.0.1 only, on a test port; a stand-in
# adb, so the real adb server is left alone.
# Usage: tests/tablet-check.sh   → "ok tablet" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
command -v wayvnc > /dev/null || { echo "ok tablet (skipped: no wayvnc)"; exit 0; }
out=$(mktemp -d "${TMPDIR:-/tmp}/tablet-check.XXXXXX")
trap 'rm -rf "${out:?}"' EXIT
port=$(( 20000 + RANDOM % 20000 ))
mkdir -p "$out/home/.config/wayvnc" "$out/bin"
printf 'address=127.0.0.1\nport=%s\nenable_auth=false\n' "$port" > "$out/home/.config/wayvnc/config"
cat > "$out/bin/adb" <<'EOF'
#!/bin/bash
[ "$1" = track-devices ] && exec sleep 600
exit 0
EOF
chmod +x "$out/bin/adb"
# Stand-ins: systemctl (logs; "stop" of Sunshine's service ends the fake),
# and a fake Sunshine service, a listener whose program name is sunshine.
cat > "$out/bin/systemctl" <<STUB
#!/bin/bash
echo "\$*" >> "$out/systemctl.log"
[[ "\$*" == *stop*app-dev.lizardbyte.app.Sunshine.service* ]] && kill "\$(cat "$out/fake.pid")" && sleep 0.3
exit 0
STUB
chmod +x "$out/bin/systemctl"
mkdir -p "$out/fake"; cp "$(readlink -f "$(command -v python3)")" "$out/fake/sunshine"

cat > "$out/run.sh" <<'EOF'
export HOME="$OUT/home" PATH="$OUT/bin:$PATH" TABLET_PORT="$PORT"
t="$REPO/sway/scripts/tablet.sh"
args() { local p; p=$(cat "$XDG_RUNTIME_DIR/tablet-wayvnc.pid" 2>/dev/null) && tr '\0' ' ' < "/proc/$p/cmdline"; }
"$t" on; echo "on: $("$t" status) | $(args)" > "$OUT/on"
swaymsg -t get_outputs | jq -r '[.[].name] | join(",")' > "$OUT/outputs-on"
"$t" off; echo "$("$t" status)" > "$OUT/off"
swaymsg -t get_outputs | jq -r '[.[].name] | join(",")' > "$OUT/outputs-off"
TABLET_PERF=1 "$t" on; echo "$(args)" > "$OUT/perf"
sleep 2; cp "$XDG_RUNTIME_DIR/tablet-wayvnc.log" "$OUT/perf.log" 2>/dev/null
"$t" off
printf 'MODE=1600x1068\nSCALE=1\nSTREAM=moonlight\n' > "$HOME/.config/wayvnc/tablet"
export TABLET_SUNSHINE_PORT=$((PORT + 100))
"$t" on; sleep 1; echo "$("$t" status) | $(args)" > "$OUT/sun"
cat "$XDG_RUNTIME_DIR/tablet-output" > "$OUT/sun-output" 2>/dev/null
printf 'MODE=1600x1068\nSCALE=1\nSTREAM=vnc\n' > "$HOME/.config/wayvnc/tablet"
"$t" restart; echo "$("$t" status) | $(args)" > "$OUT/back"
printf 'MODE=1600x1068\nSCALE=1\nSTREAM=moonlight\n' > "$HOME/.config/wayvnc/tablet"
"$t" restart; sleep 1; "$t" off; echo "$("$t" status)" > "$OUT/sun-off"
"$OUT/fake/sunshine" -c 'import socket, sys, time
s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("127.0.0.1", int(sys.argv[1]))); s.listen(); time.sleep(600)' "$TABLET_SUNSHINE_PORT" 2>/dev/null &
echo $! > "$OUT/fake.pid"; sleep 0.5
"$t" on; sleep 1; echo "$("$t" status) | $(args)" > "$OUT/taken"
"$t" off; kill "$(cat "$OUT/fake.pid")" 2>/dev/null
pgrep -u "$(id -u)" -x sunshine > /dev/null && p=$(pgrep -u "$(id -u)" -x sunshine | while read -r q; do tr '\0' '\n' < "/proc/$q/environ" 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR" && echo "$q"; done) && echo "$p" > "$OUT/sun-left"
EOF
SHOT_WAIT=1 SHOT_SETUP="OUT='$out' REPO='$repo' PORT=$port; . '$out/run.sh'" \
    "$here/nested-shot.sh" "$out/shot.png" true > /dev/null 2>&1

fail=0; no() { echo "FAIL: $*"; fail=1; }
on=$(cat "$out/on" 2>/dev/null)
[[ $on == "on: on |"* ]] || no "'tablet.sh on' didn't start the stream: ${on:-nothing}"
[[ $on == *" -f 120 "* ]] || no "the stream isn't capped at 120 fps: $on"
[[ $on == *" -p "* ]] && no "performance counters on without TABLET_PERF"
[[ $(cat "$out/outputs-on" 2>/dev/null) == *HEADLESS-2* ]] || no "no virtual screen while on: $(cat "$out/outputs-on" 2>/dev/null)"
[[ $(cat "$out/off" 2>/dev/null) == off ]] || no "'tablet.sh off' left the stream running"
[[ $(cat "$out/outputs-off" 2>/dev/null) == *HEADLESS-2* ]] && no "'tablet.sh off' left the virtual screen"
[[ $(cat "$out/perf" 2>/dev/null) == *" -p "* ]] || no "TABLET_PERF=1 didn't turn on wayvnc's counters: $(cat "$out/perf" 2>/dev/null)"
[ -e "$out/perf.log" ] || no "TABLET_PERF=1 wrote no log in \$XDG_RUNTIME_DIR/tablet-wayvnc.log"
if command -v sunshine > /dev/null; then
    sun=$(cat "$out/sun" 2>/dev/null) screen=$(cat "$out/sun-output" 2>/dev/null)
    [[ $sun == "on | "*sunshine* ]] || no "STREAM=moonlight: 'on' didn't start Sunshine: ${sun:-nothing}"
    for want in capture=wlr encoder=vaapi "output_name=$screen" "port=$((port + 100))" stream_audio=disabled; do
        [[ " $sun " == *" $want "* ]] || no "Sunshine isn't started with $want: $sun"
    done
    [[ $sun == *adapter_name=/dev/dri/renderD* ]] || no "Sunshine has no GPU to encode on: $sun"
    [[ $(cat "$out/back" 2>/dev/null) == "on | wayvnc "* ]] || no "restart after choosing VNC didn't switch to wayvnc: $(cat "$out/back" 2>/dev/null)"
    [[ $(cat "$out/sun-off" 2>/dev/null) == off ]] || no "'tablet.sh off' left Sunshine running"
    [ -s "$out/sun-left" ] && no "a Sunshine of the test session is still running after off"
    grep -q 'stop app-dev.lizardbyte.app.Sunshine.service' "$out/systemctl.log" 2>/dev/null ||
        no "Sunshine's own service held the port, and 'on' didn't stop it: $(cat "$out/systemctl.log" 2>/dev/null)"
    [[ $(cat "$out/taken" 2>/dev/null) == "on | "*capture=wlr* ]] ||
        no "with the service stopped, 'on' didn't start the tablet's Sunshine: $(cat "$out/taken" 2>/dev/null)"
    [ "$(grep -c 'Sunshine.service' "$out/systemctl.log" 2>/dev/null)" = 1 ] ||
        no "Sunshine's service was stopped while it wasn't running: $(cat "$out/systemctl.log" 2>/dev/null)"
fi
(( fail )) || echo "ok tablet"
exit $fail
