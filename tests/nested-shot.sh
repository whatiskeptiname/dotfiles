#!/bin/bash
# Screenshot of a command running in a hidden headless sway, so the bar,
# launcher, notifications and panels can be checked without touching the
# live session. Everything runs on its own D-Bus and runtime dir; at the
# end every process carrying that runtime dir in its environment is killed
# (only processes this script started can carry it).
# Usage: tests/nested-shot.sh OUT.png CMD [ARG...]
#   SHOT_WAIT=<seconds before the shot> (default 4)
#   SHOT_SETUP=<shell snippet run in the session before CMD>
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(realpath -m "$1"); shift

rt=$(mktemp -d "${TMPDIR:-/tmp}/nested-sway.XXXXXX")
chmod 700 "$rt"
sed "s|@REPO@|$repo|g" "$here/nested.cfg" > "$rt/sway.cfg"
# Let the bar read the live sound server (volume, mic) through its socket.
# Tests only read it; nothing here changes volume or mute.
live_rt=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
[ -S "$live_rt/pulse/native" ] && export PULSE_SERVER="unix:$live_rt/pulse/native"

cleanup() {
    local p
    for p in /proc/[0-9]*; do
        [[ ${p#/proc/} == "$$" ]] && continue
        if { tr '\0' '\n' < "$p/environ"; } 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$rt"; then
            kill "${p#/proc/}" 2>/dev/null
        # sway itself has cap_sys_nice, which hides its environment; its
        # command line (this run's config) still identifies it.
        elif [[ $(tr '\0' ' ' < "$p/cmdline" 2>/dev/null) == "sway -c $rt/sway.cfg " ]]; then
            kill "${p#/proc/}" 2>/dev/null
        fi
    done
    sleep 0.5
    rm -rf "$rt"
}
trap cleanup EXIT

env -u SWAYSOCK -u I3SOCK -u WAYLAND_DISPLAY -u DISPLAY -u WLR_DRM_DEVICES \
    -u DBUS_SESSION_BUS_ADDRESS \
    XDG_RUNTIME_DIR="$rt" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 \
    SHOT_OUT="$out" SHOT_WAIT="${SHOT_WAIT:-6}" SHOT_SETUP="${SHOT_SETUP:-}" \
    dbus-run-session -- bash -c '
        sway -c "$XDG_RUNTIME_DIR/sway.cfg" > "$XDG_RUNTIME_DIR/sway.log" 2>&1 &
        for _ in $(seq 50); do
            sock=$(ls "$XDG_RUNTIME_DIR"/sway-ipc.*.sock 2>/dev/null | head -1)
            [ -n "$sock" ] && break
            sleep 0.1
        done
        [ -z "$sock" ] && { echo "nested sway did not start:"; cat "$XDG_RUNTIME_DIR/sway.log"; exit 1; }
        export SWAYSOCK=$sock
        export WAYLAND_DISPLAY=$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-* | grep -v lock | head -1)")
        [ -n "$SHOT_SETUP" ] && eval "$SHOT_SETUP"
        "$@" > "$XDG_RUNTIME_DIR/cmd.log" 2>&1 &
        sleep "$SHOT_WAIT"
        grim "$SHOT_OUT"
        echo "shot: $SHOT_OUT"
        if [ -s "$XDG_RUNTIME_DIR/cmd.log" ]; then echo "--- command output:"; tail -20 "$XDG_RUNTIME_DIR/cmd.log"; fi
    ' nested "$@" 2>> "$rt/session.log"
