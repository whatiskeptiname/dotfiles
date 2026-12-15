#!/bin/bash
# Generates one set of bar files into DIR with burn-in.sh's dry mode, with
# the bar's script paths pointed at this checkout instead of ~/.config
# (which links to the main checkout), for use with tests/nested-shot.sh.
# Usage: tests/dry-run.sh DIR   (extra env such as BURN_IN_POSITION passes through)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
dir=$(realpath -m "$1")
mkdir -p "$dir"
BURN_IN_DRY="$dir" bash "$repo/sway/scripts/burn-in.sh"
sed -i "s|~/.config/waybar/|$repo/waybar/|g" "$dir/waybar-runtime.jsonc"
