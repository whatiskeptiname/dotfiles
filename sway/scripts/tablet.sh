#!/bin/bash
# tablet.sh on|off|status|restart|setup — an Android tablet as a second
# screen over Wi-Fi or USB. The display settings (Mod+Shift+p, "Tablet screen") run
# it to turn it on and off, and set the password and quality.
#
# On: sway makes a virtual screen right of the others and wayvnc streams it.
# The tablet connects with a VNC app (AVNC) to this laptop's address, port
# 5900, user "tablet" and the password. The connection is encrypted (TLS or
# RSA-AES); the password and keys are made on first use in ~/.config/wayvnc
# (never in this repo).
# Over USB: while it's on, a watcher (usb-watch) links the tablet's port 5900
# to this one with "adb reverse" whenever it's plugged in with USB debugging
# allowed, so AVNC connects to 127.0.0.1 on the tablet itself, through the
# cable. Its state is in $XDG_RUNTIME_DIR/tablet-usb for the display settings.
# Off: the stream stops and the virtual screen goes; its windows move back.
# restart: restart only the stream (after a password change), keeping the
# screen and its windows. TABLET_PERF=1 tablet.sh restart: the same, logging
# wayvnc's performance counters to $XDG_RUNTIME_DIR/tablet-wayvnc.log.
#
# Arrange it like any screen with Mod+Shift+p, which remembers where it goes.

PORT=${TABLET_PORT:-5900}   # (another port only for testing)
CONF=$HOME/.config/wayvnc
RUN=${XDG_RUNTIME_DIR:-/tmp}
PIDF=$RUN/tablet-wayvnc.pid
OUTF=$RUN/tablet-output
USBPID=$RUN/tablet-usb.pid
USBF=$RUN/tablet-usb   # "serial state" per Android device seen over USB
STATE=$HOME/.local/state/displays.json

# Quality, from the display settings: the same 1600×1068 layout at 1x, 1.5x
# or 2x the pixels (the Xiaomi Pad 8's panel is 3200×2136); upright
# (Orientation: Portrait) with width and height swapped, 1068×1600 and so on.
MODE=1600x1068 SCALE=1
# Stream with (display settings): vnc (wayvnc, for AVNC) or moonlight
# (Sunshine, for the Moonlight app: hardware H.264/HEVC/AV1, smoother).
STREAM=vnc
[[ -f $CONF/tablet ]] && . "$CONF/tablet"
MODE=${TABLET_MODE:-$MODE} SCALE=${TABLET_SCALE:-$SCALE}
[[ $STREAM == moonlight ]] || STREAM=vnc
SUNSHINE_PORT=${TABLET_SUNSHINE_PORT:-47989}   # (another only for testing)

notify() { notify-send -a Tablet -i tablet "$@" 2>/dev/null || true; }

setup() {
    [[ -f $CONF/config ]] && return
    mkdir -p "$CONF" && chmod 700 "$CONF"
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:secp384r1 -days 3650 -nodes \
        -keyout "$CONF/tls_key.pem" -out "$CONF/tls_cert.pem" -subj "/CN=$(hostname)" 2>/dev/null
    ssh-keygen -q -m pem -t rsa -b 3072 -N "" -f "$CONF/rsa_key.pem" && rm -f "$CONF/rsa_key.pem.pub"
    cat > "$CONF/config" <<EOF
address=0.0.0.0
port=$PORT
enable_auth=true
username=tablet
password=$(tr -dc 'a-km-zA-HJ-NP-Z2-9' < /dev/urandom | head -c 10)
private_key_file=$CONF/tls_key.pem
certificate_file=$CONF/tls_cert.pem
rsa_private_key_file=$CONF/rsa_key.pem
EOF
    chmod 600 "$CONF"/*
}

running() { [[ -f $PIDF ]] && kill -0 "$(cat "$PIDF")" 2>/dev/null; }

stop_stream() {
    if running; then
        local pid; pid=$(cat "$PIDF")
        kill "$pid"
        for _ in $(seq 100); do kill -0 "$pid" 2>/dev/null || break; sleep 0.05; done
    fi
    rm -f "$PIDF"
}

usb_link() {  # link every allowed device, and note them all for the display settings
    local devices serial state
    devices=$(timeout 10 adb devices 2>/dev/null | sed -n 's/^\([^[:space:]]\+\)\t\([a-z]\+\)$/\1 \2/p')
    while read -r serial state; do
        [[ $state == device ]] && timeout 10 adb -s "$serial" reverse "tcp:$PORT" "tcp:$PORT" >/dev/null 2>&1
    done <<< "$devices"
    printf '%s\n' "$devices" > "$USBF.tmp" && mv "$USBF.tmp" "$USBF"
}

usb_check() {  # repair what adb doesn't on its own
    # Is an Android device with USB debugging (interface ff/42/01) plugged in?
    local i plugged=""
    for i in /sys/bus/usb/devices/*:*; do
        [[ $(cat "$i"/bInterface{Class,SubClass,Protocol} 2>/dev/null | tr '\n' ' ') == "ff 42 01 " ]] && { plugged=1; break; }
    done
    [[ -n $plugged ]] || return 0
    # Plugged in, yet adb lists nothing: its server missed the plug. A new
    # server finds it (track-devices ends; usb_watch starts one), at most once
    # a minute. ("offline" is listed and shown in the display settings: a
    # replug or another cable cures that; "adb reconnect" makes it worse.)
    [[ -z $(timeout 10 adb devices 2>/dev/null | tail -n +2 | grep .) ]] || return 0
    [[ -n $(find "$RUN/tablet-usb.kick" -mmin -1 2>/dev/null) ]] && return 0
    sleep 5   # (a new server takes a moment to list it)
    [[ -z $(timeout 10 adb devices 2>/dev/null | tail -n +2 | grep .) ]] || return 0
    touch "$RUN/tablet-usb.kick"
    adb kill-server >/dev/null 2>&1
}

usb_watch() {  # runs in its own session while the tablet screen is on
    echo $$ > "$USBPID"
    while :; do
        # adb prints the device list (4 hex digits of length, then the list)
        # now and on every change: plugged, unplugged, allowed. After 10
        # quiet seconds, check what it may have missed.
        adb track-devices 2>/dev/null | while :; do
            if IFS= read -r -t 10 -n 4 len; then
                [[ $len =~ ^[0-9a-fA-F]{4}$ ]] || continue
                (( 16#$len )) && IFS= read -r -d '' -n $((16#$len)) _
                usb_link
            elif (( $? > 128 )); then
                usb_check
            else
                break
            fi
        done
        sleep 2   # the adb server stopped: start it again
    done
}

usb_start() {
    command -v adb >/dev/null || return 0
    setsid -f "$0" usb-watch >/dev/null 2>&1
}

usb_stop() {
    if [[ -f $USBPID ]]; then
        local pid; pid=$(cat "$USBPID")
        # Only our watcher: its session, with its adb track-devices.
        [[ $(tr '\0' ' ' < /proc/$pid/cmdline 2>/dev/null) == *"tablet.sh usb-watch"* ]] && kill -- -"$pid" 2>/dev/null
        rm -f "$USBPID"
    fi
    if [[ -f $USBF ]] && command -v adb >/dev/null; then
        local serial state
        while read -r serial state; do
            [[ $state == device ]] && timeout 5 adb -s "$serial" reverse --remove "tcp:$PORT" >/dev/null 2>&1
        done < "$USBF"
    fi
    rm -f "$USBF" "$RUN/tablet-usb.kick"
}

cleanup() {
    usb_stop
    stop_stream
    [[ -f $OUTF ]] && swaymsg output "$(cat "$OUTF")" unplug >/dev/null
    rm -f "$OUTF"
}

start_stream() {  # output name
    if [[ $STREAM == moonlight ]]; then
        # Sunshine, with your config (~/.config/sunshine: login, paired
        # devices) and these on top: sway's capture of the tablet's screen
        # only, encoded by the GPU that isn't NVIDIA's (VA-API; NVIDIA's
        # would wake that card). No sound (stream_audio): otherwise Sunshine
        # makes its own output the laptop's default, and saves it as the one
        # you prefer. Its log: $RUN/tablet-sunshine.log.
        local gpu args=(capture=wlr "output_name=$1" "port=$SUNSHINE_PORT" stream_audio=disabled)
        gpu=$(gpu_node)
        [[ -n $gpu ]] && args+=(encoder=vaapi "adapter_name=$gpu")
        # Sunshine's own service (the app menu's Sunshine) streams the
        # laptop's screen, on the NVIDIA card, and holds the port: stop it.
        if ss -Hltnp "sport = :$SUNSHINE_PORT" 2>/dev/null | grep -q '"sunshine"'; then
            systemctl --user stop app-dev.lizardbyte.app.Sunshine.service
            for _ in $(seq 50); do
                ss -Hltn "sport = :$SUNSHINE_PORT" 2>/dev/null | grep -q . || break
                sleep 0.1
            done
        fi
        setsid -f sunshine "${args[@]}" >"$RUN/tablet-sunshine.log" 2>&1
        note_pid sunshine "$SUNSHINE_PORT"
        return
    fi
    # -r draws the pointer into the picture: sway keeps it on a layer of its
    # own, which the capture leaves out. -f 120: capture up to 120 times a
    # second, which wayvnc's author recommends for a steady 60 (it costs
    # nothing while the screen is still). TABLET_PERF=1 (with on or restart)
    # adds wayvnc's performance counters, in $RUN/tablet-wayvnc.log.
    local perf=() log=/dev/null
    [[ -n ${TABLET_PERF:-} ]] && perf=(-p) log=$RUN/tablet-wayvnc.log
    setsid -f wayvnc -C "$CONF/config" -o "$1" -f 120 -r "${perf[@]}" >"$log" 2>&1
    note_pid wayvnc "$PORT"
}

note_pid() {  # program port: wait for it to listen, and note its pid (whichever streams)
    local pid=""
    for _ in $(seq 100); do
        pid=$(ss -Hltnp "sport = :$2" 2>/dev/null | grep -o "\"$1\",pid=[0-9]*" | grep -o '[0-9]*$' | head -1)
        [[ -n $pid ]] && break
        sleep 0.1
    done
    [[ -n $pid ]] || return 1
    echo "$pid" > "$PIDF"
}

gpu_node() {  # the render node of an AMD or Intel GPU, for Sunshine's encoder
    local n driver
    for n in /dev/dri/renderD*; do
        driver=$(basename "$(readlink -f "/sys/class/drm/${n##*/}/device/driver")")
        [[ $driver == amdgpu || $driver == i915 || $driver == xe ]] && { echo "$n"; return; }
    done
}

on() {
    setup
    local before name id right
    before=$(swaymsg -t get_outputs | jq -r '.[].name')
    swaymsg create_output >/dev/null
    name=$(swaymsg -t get_outputs | jq -r '.[].name' | grep -vxF "$before" | head -1)
    [[ -n $name ]] || { notify "Tablet screen" "sway couldn't make a virtual screen"; exit 1; }
    echo "$name" > "$OUTF"
    swaymsg -- output "$name" mode --custom "$MODE@60Hz" scale "$SCALE" >/dev/null
    # A place chosen in the display settings is applied by sway itself (from
    # ~/.config/sway/outputs). Otherwise: right of everything, top-aligned.
    id=$(swaymsg -t get_outputs | jq -r --arg n "$name" '.[] | select(.name == $n) | "\(.make) \(.model) \(.serial)"')
    if ! jq -e --arg id "$id" '.outputs[$id]' "$STATE" >/dev/null 2>&1; then
        right=$(swaymsg -t get_outputs | jq --arg n "$name" '[.[] | select(.active and .name != $n) | .rect.x + .rect.width] | max // 0')
        swaymsg output "$name" pos "$right" 0 >/dev/null
    fi
    if ! start_stream "$name"; then
        cleanup
        notify "Tablet screen" "wayvnc didn't start"; exit 1
    fi
    local ip; ip=$(ip -4 route get 1.1.1.1 2>/dev/null | grep -o 'src [0-9.]*' | cut -d' ' -f2)
    if [[ $STREAM == moonlight ]]; then
        notify "Tablet screen on (Moonlight)" "In Moonlight: add ${ip:-this laptop}, open Desktop.\nFirst time: Sunshine's page, https://localhost:47990, sets a login and takes Moonlight's PIN."
    else
        usb_start
        notify "Tablet screen on" "In AVNC: ${ip:-this laptop} (Wi-Fi) or 127.0.0.1 (USB), port $PORT, user tablet.\nThe password is in the display settings (Mod+Shift+p)."
    fi
}

# restart: the stream again (a new password, or the other kind chosen), on
# the same screen. USB matters only to VNC.
restart() {
    running && [[ -f $OUTF ]] || return 0
    stop_stream
    start_stream "$(cat "$OUTF")"
    if [[ $STREAM == vnc ]]; then
        [[ -f $USBPID ]] && kill -0 "$(cat "$USBPID")" 2>/dev/null || usb_start
    else
        usb_stop
    fi
}

case $1 in
    # (A stream that died leaves its virtual screen behind: that goes first.)
    on)      running || { cleanup; on; } ;;
    off)     cleanup ;;
    status)  running && echo on || echo off ;;
    restart) restart ;;
    setup)   setup ;;
    usb-watch) usb_watch ;;   # (started by on)
    *)       echo "usage: $0 on|off|status|restart|setup" >&2; exit 1 ;;
esac
exit 0
