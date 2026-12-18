#!/bin/bash
# Runs burn-in.sh in dry mode N times (default 30) and checks every set of
# generated files with burn_in_check.py. Never touches the live session:
# dry mode writes into a scratch dir and exits before any side effect.
# Usage: tests/burn-in-check.sh [N]
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
burn_in="$repo/sway/scripts/burn-in.sh"
runs=${1:-30}

# A non-dry run would rewrite the live /tmp/waybar-runtime.* and restart
# waybar, so refuse to run a burn-in.sh that has no dry mode.
if ! grep -q 'BURN_IN_DRY' "$burn_in"; then
    echo "FAIL: dry mode missing in $burn_in"
    exit 1
fi

root=$(mktemp -d "${TMPDIR:-/tmp}/burn-in-check.XXXXXX")
trap 'rm -rf "$root"' EXIT
for ((i = 1; i <= runs; i++)); do
    dir="$root/run$i"
    mkdir -p "$dir"
    if ! BURN_IN_DRY="$dir" bash "$burn_in" > "$dir/stdout" 2>&1; then
        echo "FAIL: run $i: burn-in.sh exited non-zero"
        cat "$dir/stdout"
        exit 1
    fi
done
uv run --quiet --with json5 python "$here/burn_in_check.py" "$root"/run*
