#!/bin/bash
# Checks tests/nested-shot.sh leaves nothing running: after a shot, no sway
# started from a hidden-session config (/tmp/nested-sway.*/sway.cfg) is
# left. (sway has cap_sys_nice, so its environment can't be read; the
# helper has to find it another way.)
# Usage: tests/nested-cleanup-check.sh   → "ok nested cleanup" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
count() { ps -eo comm=,args= | awk '$1=="sway" && $3=="-c" && $4 ~ /\/nested-sway\.[A-Za-z0-9]+\/sway\.cfg$/' | wc -l; }
before=$(count)
SHOT_WAIT=1 "$here/nested-shot.sh" "${TMPDIR:-/tmp}/nested-cleanup-$$.png" true > /dev/null 2>&1
rm -f "${TMPDIR:-/tmp}/nested-cleanup-$$.png"
sleep 1
after=$(count)
if (( after > before )); then
    echo "FAIL: nested-shot.sh left $((after - before)) hidden sway(s) running"
    exit 1
fi
echo "ok nested cleanup"
