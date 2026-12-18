#!/bin/bash
# Checks a reload ends this session's bar, cava and old visualiser only:
# sway/scripts/stop-own.sh, which burn-in.sh uses, leaves the ones of
# another session (the hidden test session's, a second login's) running.
# Stand-ins only: scripts and `sleep` copies under made-up names, so no
# real bar is touched.
# Usage: tests/reload-scope-check.sh   → "ok reload scope" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/reload-scope.XXXXXX")
pids=()
trap 'kill "${pids[@]}" 2>/dev/null; rm -rf "$out"' EXIT
cp "$(command -v sleep)" "$out/fakebar"
printf '#!/bin/bash\nsleep 60 & trap "kill $!" EXIT; wait\n' > "$out/fake-viz.sh"
chmod +x "$out/fake-viz.sh"
cp "$out/fake-viz.sh" "$out/cava"   # a stand-in, by the name stop-own.sh looks for
XDG_RUNTIME_DIR=$out/mine  "$out/fakebar" 60 & pids+=($!); mine=$!
XDG_RUNTIME_DIR=$out/other "$out/fakebar" 60 & pids+=($!); other=$!
XDG_RUNTIME_DIR=$out/mine  "$out/fake-viz.sh" & pids+=($!); mine_viz=$!
XDG_RUNTIME_DIR=$out/other "$out/fake-viz.sh" & pids+=($!); other_viz=$!
sleep 0.5
XDG_RUNTIME_DIR=$out/mine "$repo/sway/scripts/stop-own.sh" fakebar fake-viz.sh
sleep 0.5
fail=0
running() { [[ -d /proc/$1 && $(awk '/^State/ {print $2}' "/proc/$1/status") != Z ]]; }
running "$mine"      && { echo "FAIL: this session's bar is still running"; fail=1; }
running "$mine_viz"  && { echo "FAIL: this session's visualiser script is still running"; fail=1; }
running "$other"     || { echo "FAIL: another session's bar was ended"; fail=1; }
running "$other_viz" || { echo "FAIL: another session's visualiser script was ended"; fail=1; }
grep -nE '^[^#]*\b(pkill|killall)\b' "$repo/sway/scripts/burn-in.sh" && { echo "FAIL: burn-in.sh ends programs in every session"; fail=1; }
# A cava started from a terminal stays: burn-in.sh ends only the bar's
# (desk cava runs it with the dotfiles' config, -p ~/.config/cava/config).
XDG_RUNTIME_DIR=$out/mine "$out/cava" -p "$out/home/.config/cava/config" & pids+=($!); bar_cava=$!
XDG_RUNTIME_DIR=$out/mine "$out/cava" & pids+=($!); own_cava=$!
sleep 0.5
line=$(grep -E '^[^#]*stop-own\.sh.*[[:space:]]cava([[:space:]]|$)' "$repo/sway/scripts/burn-in.sh")
[[ -n $line ]] || { echo "FAIL: burn-in.sh doesn't end the bar's cava"; fail=1; }
( export XDG_RUNTIME_DIR=$out/mine HOME=$out/home REPO=$repo; eval "$line" )
sleep 0.5
running "$bar_cava" && { echo "FAIL: the bar's cava is still running"; fail=1; }
running "$own_cava" || { echo "FAIL: a reload ended a cava started from a terminal"; fail=1; }
(( fail )) || echo "ok reload scope"
exit $fail
