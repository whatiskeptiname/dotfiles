#!/bin/bash
# Checks a reload (sway runs idle.sh again) replaces only idle.sh's own
# swayidle: the usage tracker (desk aw-watcher) runs a swayidle of its own
# and quits when it ends, and another session's stays too.
# Stand-ins only: a fake `swayidle` script first on PATH and made-up
# XDG_RUNTIME_DIRs, so no real swayidle is touched.
# Usage: tests/idle-scope-check.sh   → "ok idle scope" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/idle-scope.XXXXXX")
pids=()
trap 'kill "${pids[@]}" 2>/dev/null; rm -rf "$out"' EXIT
mkdir -p "$out/bin" "$out/ps/AC" "$out/mine" "$out/other"
echo Mains > "$out/ps/AC/type"; echo 1 > "$out/ps/AC/online"
printf '#!/bin/bash\nsleep 60 & trap "kill $!" EXIT; wait\n' > "$out/bin/swayidle"
chmod +x "$out/bin/swayidle"
export PATH=$out/bin:$PATH POWER_SUPPLY_DIR=$out/ps
idle() { XDG_RUNTIME_DIR=$out/$1 "$repo/sway/scripts/idle.sh" & pids+=($!); }
XDG_RUNTIME_DIR=$out/mine swayidle -w timeout 180 'echo idle' resume 'echo active' & pids+=($!); tracker=$!
idle other; other=$!
idle mine;  first=$!
sleep 0.5
idle mine;  second=$!   # the reload
sleep 0.5
fail=0; no() { echo "FAIL: $*"; fail=1; }
running() { [[ -d /proc/$1 && $(awk '/^State/ {print $2}' "/proc/$1/status") != Z ]]; }
running "$first"   && no "the swayidle from before the reload is still running"
running "$second"  || no "the reload didn't start a swayidle"
running "$tracker" || no "the reload ended the usage tracker's swayidle"
running "$other"   || no "the reload ended another session's swayidle"
(( fail )) || echo "ok idle scope"
exit $fail
