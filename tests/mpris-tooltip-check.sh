#!/bin/bash
# Checks the media cells (desk media) follow the player over D-Bus, in a
# private session bus so no real player is seen:
#  - no player: the cell is empty
#  - a player appears (rust/examples/fake-mpris.rs): the cell shows the
#    track at once, from the bus's signal alone: 12 characters of it and
#    the play icon, and the tooltip has all of it, markup escaped, and
#    what a click does
#  - the player goes: the cell empties again
#  - the previous button shows while the player is there
# Usage: tests/mpris-tooltip-check.sh   → "ok mpris tooltip" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
d=$(mktemp -d "${TMPDIR:-/tmp}/mpris-tip.XXXXXX")
trap 'rm -rf "$d"' EXIT
cargo build -q --release --examples --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
desk=$repo/rust/target/release/desk
fake=$repo/rust/target/release/examples/fake-mpris

dbus-run-session -- bash -c "
    '$desk' media now > '$d/now' & now=\$!
    '$desk' media prev-button > '$d/prev' & prev=\$!
    sleep 0.5
    '$fake' 'Some Artist' 'A & B, a long title' & fake=\$!
    sleep 0.7
    kill \$fake; sleep 0.5
    kill \$now \$prev
" 2> /dev/null

first=$(head -1 "$d/now"); last=$(tail -1 "$d/now")
playing=$(/usr/bin/grep -m1 -F 'Some Artist' "$d/now")
[ "$(jq -r .text <<< "$first")" = "" ] || { echo "FAIL: not empty without a player: $first"; exit 1; }
[ -n "$playing" ] || { echo "FAIL: the player never showed: $(cat "$d/now")"; exit 1; }
tip=$(jq -r .tooltip <<< "$playing")
want=$'Some Artist - A &amp; B, a long title\nClick: play / pause'
[ "$tip" = "$want" ] || { echo "FAIL: tooltip is '$tip'"; exit 1; }
text=$(jq -r .text <<< "$playing")
[ "${#text}" -eq 14 ] || { echo "FAIL: text '$text' is ${#text} characters, not 14"; exit 1; }
[ "$(jq -r .text <<< "$last")" = "" ] || { echo "FAIL: still showing after the player left: $last"; exit 1; }
mapfile -t prev < "$d/prev"
[[ ${#prev[@]} -ge 3 && -z ${prev[0]} && -n ${prev[1]} && -z ${prev[-1]} ]] \
    || { echo "FAIL: the previous button didn't follow the player: $(cat -A "$d/prev" | tr '\n' ' ')"; exit 1; }
echo "ok mpris tooltip"
