#!/bin/bash
# Prints the charger's "online" file (1 plugged in, 0 not), found by type,
# as laptops name it differently (ADP0, AC, ACAD...). Fails with none (a
# desktop PC). POWER_SUPPLY_DIR replaces /sys/class/power_supply (tests).
dir=${POWER_SUPPLY_DIR:-/sys/class/power_supply}
for d in "$dir"/*; do
    [[ $(cat "$d/type" 2>/dev/null) == Mains && -r $d/online ]] && { echo "$d/online"; exit 0; }
done
exit 1
