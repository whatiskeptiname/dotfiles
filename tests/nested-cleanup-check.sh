#!/bin/bash
# Checks tests/nested-shot.sh leaves nothing running: after a shot, no sway
# started from its hidden-session config ($TMPDIR/nested-sway.*/sway.cfg)
# is left. (sway has cap_sys_nice, so its environment can't be read; the
# helper has to find it another way.)
# Usage: tests/nested-cleanup-check.sh   → "ok nested cleanup" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
# nested-shot.sh makes its session folder in $TMPDIR: a private one, so
# only this run's sway counts, not those of checks running alongside.
own=$(mktemp -d "${TMPDIR:-/tmp}/nested-cleanup.XXXXXX")
trap 'rm -rf "$own"' EXIT
count() { ps -eo comm=,args= | awk -v d="$own/nested-sway." '$1=="sway" && $3=="-c" && index($4, d)==1' | wc -l; }
TMPDIR=$own SHOT_WAIT=1 "$here/nested-shot.sh" "$own/shot.png" true > /dev/null 2>&1
sleep 1
left=$(count)
if (( left > 0 )); then
    echo "FAIL: nested-shot.sh left $left hidden sway(s) running"
    exit 1
fi
echo "ok nested cleanup"
