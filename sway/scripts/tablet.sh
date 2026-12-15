#!/bin/bash
# tablet.sh [toggle|on|off|status|restart|setup] — an Android tablet as a
# second screen over Wi-Fi. Mod+Shift+t toggles it; the display settings
# (Mod+Shift+p, "Tablet screen") turn it on and off and set the password and
# quality.
#
# On: sway makes a virtual screen right of the others and wayvnc streams it.
# The tablet connects with a VNC app (AVNC) to this laptop's address, port
# 5900, user "tablet" and the password. The connection is encrypted (TLS or
# RSA-AES); the password and keys are made on first use in ~/.config/wayvnc
# (never in this repo).
# Off: the stream stops and the virtual screen goes; its windows move back.
# restart: restart only the stream (after a password change), keeping the
# screen and its windows.
#
# Arrange it like any screen with Mod+Shift+p, which remembers where it goes.

PORT=${TABLET_PORT:-5900}   # (another port only for testing)
CONF=$HOME/.config/wayvnc
RUN=${XDG_RUNTIME_DIR:-/tmp}
PIDF=$RUN/tablet-wayvnc.pid
OUTF=$RUN/tablet-output
STATE=$HOME/.local/state/displays.json

# Quality, from the display settings: the same 1600×1068 layout at 1x, 1.5x
# or 2x the pixels (the Xiaomi Pad 8's panel is 3200×2136).
MODE=1600x1068 SCALE=1
[[ -f $CONF/tablet ]] && . "$CONF/tablet"
MODE=${TABLET_MODE:-$MODE} SCALE=${TABLET_SCALE:-$SCALE}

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
        for _ in $(seq 20); do kill -0 "$pid" 2>/dev/null || break; sleep 0.05; done
    fi
    rm -f "$PIDF"
}

cleanup() {
    stop_stream
    [[ -f $OUTF ]] && swaymsg output "$(cat "$OUTF")" unplug >/dev/null
    rm -f "$OUTF"
}

start_stream() {  # output name
    # -r draws the pointer into the picture: sway keeps it on a layer of its
    # own, which the capture leaves out.
    setsid -f wayvnc -C "$CONF/config" -o "$1" -f 60 -r >/dev/null 2>&1
    local pid=""
    for _ in $(seq 20); do   # wait for it to listen
        pid=$(ss -Hltnp "sport = :$PORT" 2>/dev/null | grep -o 'wayvnc",pid=[0-9]*' | grep -o '[0-9]*$' | head -1)
        [[ -n $pid ]] && break
        sleep 0.1
    done
    [[ -n $pid ]] || return 1
    echo "$pid" > "$PIDF"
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
    notify "Tablet screen on" "In AVNC: ${ip:-this laptop}, port $PORT, user tablet.\nThe password is in the display settings (Mod+Shift+p)."
}

case ${1:-toggle} in
    toggle)
        # (A stream that died leaves its virtual screen behind: that goes first.)
        if running; then cleanup; notify "Tablet screen off"; else cleanup; on; fi ;;
    on)      running || { cleanup; on; } ;;
    off)     cleanup ;;
    status)  running && echo on || echo off ;;
    restart) running && [[ -f $OUTF ]] && { stop_stream; start_stream "$(cat "$OUTF")"; } ;;
    setup)   setup ;;
    *)       echo "usage: $0 [toggle|on|off|status|restart|setup]" >&2; exit 1 ;;
esac
exit 0
