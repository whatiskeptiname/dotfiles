#!/bin/bash
# Checks sound/atmos.sh in a scratch home, with a small stand-in for the
# HeSuVi download (a 7z holding HeSuVi/hrir/atmos.wav): it installs the
# profile and writes the Headphones 3D config with its absolute path, says
# "restart" only when the config changed, --check passes afterwards and
# fails with the profile gone, and a download with the wrong checksum is
# refused and installs nothing.
# Usage: tests/atmos-check.sh   → "ok atmos" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
h=$(mktemp -d "${TMPDIR:-/tmp}/atmos-check.XXXXXX")
trap 'rm -rf "${h:?}"' EXIT
fail=0; no() { echo "FAIL: $*"; fail=1; }
command -v 7z >/dev/null || { echo "FAIL: needs 7z"; exit 1; }

mkdir -p "$h/src/HeSuVi/hrir" "$h/home"
printf 'RIFF-stand-in-for-atmos.wav' > "$h/src/HeSuVi/hrir/atmos.wav"
(cd "$h/src" && 7z a -bd -y "$h/hesuvi.7z" HeSuVi >/dev/null)
md5=$(md5sum < "$h/hesuvi.7z" | cut -d' ' -f1)
sha=$(sha256sum < "$h/src/HeSuVi/hrir/atmos.wav" | cut -d' ' -f1)
run() { env -u XDG_DATA_HOME -u XDG_CONFIG_HOME HOME="$h/home" HESUVI_URL="file://$h/hesuvi.7z" \
        HESUVI_MD5="$md5" ATMOS_SHA="$sha" "$repo/sound/atmos.sh" "$@"; }
wav=$h/home/.local/share/hrir/atmos.wav
conf=$h/home/.config/pipewire/pipewire.conf.d/62-headphones-3d.conf

run --check > /dev/null && no "--check passed before anything was installed"
out=$(run 2>&1) || no "the first run failed: $out"
cmp -s "$wav" "$h/src/HeSuVi/hrir/atmos.wav" || no "atmos.wav wasn't installed"
[[ $out == *restart* ]] || no "the first run didn't ask for a PipeWire restart: $out"
[[ $(grep -c "filename = \"$wav\"" "$conf" 2>/dev/null) == 16 ]] || no "the config doesn't point its 16 convolvers at $wav"
grep -q '@HRIR@' "$conf" 2>/dev/null && no "the config still holds @HRIR@"
out=$(run 2>&1); [[ -z $out ]] || no "a second run did something: $out"
run --check > /dev/null || no "--check failed after installing"
rm "$wav"
run --check > /dev/null && no "--check passed with the profile gone"

printf 'not hesuvi' > "$h/hesuvi.7z"
out=$(run 2>&1) && no "a download with the wrong checksum was accepted"
[[ $out == *checksum* ]] || no "a wrong download wasn't explained: $out"
[[ -e $wav ]] && no "a wrong download installed a profile"

(( fail )) && exit 1
echo "ok atmos"
