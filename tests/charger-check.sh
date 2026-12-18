#!/bin/bash
# Checks sway/scripts/charger.sh finds the charger by its type, whatever
# it's called (ADP0, AC, ACAD...), so idle.sh and charger-sound.sh work on
# other laptops; and that idle.sh ends only this session's swayidle.
# Fake power_supply folders; nothing real is read or changed.
# Usage: tests/charger-check.sh   → "ok charger" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
d=$(mktemp -d "${TMPDIR:-/tmp}/charger-check.XXXXXX")
trap 'rm -rf "$d"' EXIT
fail=0; no() { echo "FAIL: $*"; fail=1; }
supply() {  # DIR NAME TYPE
    mkdir -p "$1/$2"; echo "$3" > "$1/$2/type"; echo 1 > "$1/$2/online"
}
supply "$d/a" BAT1 Battery; supply "$d/a" ucsi-source-psy-USBC000:001 USB; supply "$d/a" AC Mains
supply "$d/b" ADP0 Mains; supply "$d/b" BAT0 Battery
supply "$d/c" BAT0 Battery
got=$(POWER_SUPPLY_DIR="$d/a" "$repo/sway/scripts/charger.sh" 2>&1)
[[ $got == "$d/a/AC/online" ]] || no "with a charger named AC it said '$got'"
got=$(POWER_SUPPLY_DIR="$d/b" "$repo/sway/scripts/charger.sh" 2>&1)
[[ $got == "$d/b/ADP0/online" ]] || no "with ADP0 it said '$got'"
POWER_SUPPLY_DIR="$d/c" "$repo/sway/scripts/charger.sh" > /dev/null 2>&1 && no "with no charger it didn't fail"
grep -n 'ADP0' "$repo/sway/scripts/idle.sh" "$repo/sway/scripts/charger-sound.sh" && no "a script still names ADP0"
grep -nE '^[^#]*pkill' "$repo/sway/scripts/idle.sh" && no "idle.sh ends every session's swayidle"
# Power events come in bursts (battery updates): read the state with bash's
# own read, not a cat per event.
grep -n '$(cat' "$repo/sway/scripts/charger-sound.sh" && no "charger-sound.sh starts cat for each event"
(( fail )) || echo "ok charger"
exit $fail
