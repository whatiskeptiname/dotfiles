#!/bin/bash
# Checks install.sh in a scratch home (the real one isn't touched): it makes
# every link, moves a file in the way to the backup, removes links to files
# that are gone, adds the prompt to ~/.bashrc once, changes nothing on a
# second run, --check passes afterwards and fails on a missing link, and
# --dry-run changes nothing. Packages, the build and systemctl are skipped.
# Usage: tests/install-check.sh   → "ok install" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
h=$(mktemp -d "${TMPDIR:-/tmp}/install-check.XXXXXX")
trap 'rm -rf "$h"' EXIT
fail=0; no() { echo "FAIL: $*"; fail=1; }
inst() { env HOME="$h" "$repo/install.sh" --no-packages --no-build --no-services "$@"; }

mkdir -p "$h/.config/sway/scripts"
echo "old config" > "$h/.config/sway/config"
ln -s "$repo/sway/scripts/gone.py" "$h/.config/sway/scripts/gone.py"
echo 'export A=1' > "$h/.bashrc"

inst > "$h/1.log" 2>&1; e=$?
[[ $e == 0 || $e == 3 ]] || no "first run exited $e: $(tail -5 "$h/1.log")"
[[ $(readlink "$h/.config/sway/config") == "$repo/sway/config" ]] || no "sway/config isn't linked"
[[ $(readlink "$h/.config/waybar/scripts") == "$repo/waybar/scripts" ]] || no "waybar/scripts isn't linked"
[[ $(readlink "$h/.config/cava/config") == "$repo/cava/config" ]] || no "cava/config isn't linked"
for f in "$repo"/sound/pipewire/*.conf; do
    [[ $(readlink "$h/.config/pipewire/pipewire.conf.d/$(basename "$f")") == "$f" ]] || no "sound/pipewire/$(basename "$f") isn't linked"
done
grep -q 'restart pipewire' "$h/1.log" || no "the first run didn't say PipeWire needs a restart"
for f in "$repo"/sway/scripts/*.sh; do
    [[ $(readlink "$h/.config/sway/scripts/$(basename "$f")") == "$f" ]] || no "sway/scripts/$(basename "$f") isn't linked"
done
[[ $(cat "$h"/.config/dotfiles-backup/*/.config/sway/config 2>/dev/null) == "old config" ]] || no "the old sway config wasn't kept in the backup"
[[ -L $h/.config/sway/scripts/gone.py ]] && no "a link to a file that's gone was left"
[[ $(grep -c 'starship init bash' "$h/.bashrc") == 1 && $(head -1 "$h/.bashrc") == 'export A=1' ]] || no "~/.bashrc: $(cat "$h/.bashrc")"

inst > "$h/2.log" 2>&1
grep -q 'restart pipewire' "$h/2.log" && no "a second run asked for a PipeWire restart again"
grep -q '^Changed: 0 ' "$h/2.log" || no "a second run changed things: $(grep -E '^(\+|Changed)' "$h/2.log" | head -5)"
[[ $(grep -c 'starship init bash' "$h/.bashrc") == 1 ]] || no "a second run added the prompt again"

inst --check > "$h/3.log" 2>&1 || no "--check failed after installing: $(tail -5 "$h/3.log")"
rm "$h/.config/rofi/config.rasi"
inst --check > "$h/4.log" 2>&1 && no "--check passed with a link missing"
grep -q 'rofi/config.rasi' "$h/4.log" || no "--check didn't name the missing link"
inst --dry-run > "$h/5.log" 2>&1
[[ -e $h/.config/rofi/config.rasi ]] && no "--dry-run made the link"
grep -q 'ln -s .*rofi/config.rasi' "$h/5.log" || no "--dry-run didn't say it would make the link"
(( fail )) || echo "ok install"
exit $fail
