#!/bin/bash
# Downloads the Dolby Atmos for Headphones profile (atmos.wav, an HRIR from
# HeSuVi) and sets up the "Headphones 3D (Atmos)" output that uses it.
# The profile comes from Dolby's software, so it isn't in this public repo:
# this fetches HeSuVi's official release from SourceForge, checks it, and
# keeps only that one file.
#   sound/atmos.sh           download if needed, write the PipeWire config
#   sound/atmos.sh --check   change nothing; exit 1 if anything is missing
# Prints "restart" when PipeWire must restart to load a new config.
# HESUVI_URL, HESUVI_MD5 and ATMOS_SHA replace the address and checksums (tests).
set -euo pipefail
here=$(dirname "$(readlink -f "$0")")
url=${HESUVI_URL:-https://sourceforge.net/projects/hesuvi/files/HeSuVi_2.0.0.1.exe/download}
exe_md5=${HESUVI_MD5:-7e4e34edcce385a75ee310af31da380a}  # HeSuVi_2.0.0.1.exe, as SourceForge lists it
wav_sha=${ATMOS_SHA:-44fc360fcd97157b3fd2a2d2701cf056f59db582ab2647cf365d97e31a9f4fcb}  # its hrir/atmos.wav
wav=${XDG_DATA_HOME:-$HOME/.local/share}/hrir/atmos.wav
conf=${XDG_CONFIG_HOME:-$HOME/.config}/pipewire/pipewire.conf.d/62-headphones-3d.conf

wav_ok() { [[ -f $wav ]] && echo "$wav_sha  $wav" | sha256sum -c --status; }
want_conf() { sed "s|@HRIR@|$wav|g" "$here/pipewire/headphones-3d.conf.in"; }

if [[ ${1:-} == --check ]]; then
    ok=0
    wav_ok || { echo "missing: $wav"; ok=1; }
    cmp -s "$conf" <(want_conf) || { echo "missing or old: $conf"; ok=1; }
    exit $ok
fi

if ! wav_ok; then
    command -v 7z >/dev/null || { echo "atmos.sh: needs 7z (dnf install 7zip)" >&2; exit 1; }
    tmp=$(mktemp -d)
    trap 'rm -rf "${tmp:?}"' EXIT
    echo "downloading HeSuVi (27 MB) for its Atmos profile"
    curl -fsSL --retry 2 -o "$tmp/hesuvi.exe" "$url"
    echo "$exe_md5  $tmp/hesuvi.exe" | md5sum -c --status ||
        { echo "atmos.sh: the download isn't HeSuVi 2.0.0.1 (checksum differs)" >&2; exit 1; }
    7z e -y -o"$tmp" "$tmp/hesuvi.exe" HeSuVi/hrir/atmos.wav >/dev/null
    echo "$wav_sha  $tmp/atmos.wav" | sha256sum -c --status ||
        { echo "atmos.sh: atmos.wav inside differs from the known file" >&2; exit 1; }
    mkdir -p "$(dirname "$wav")"
    mv "$tmp/atmos.wav" "$wav"
fi

if ! cmp -s "$conf" <(want_conf); then
    mkdir -p "$(dirname "$conf")"
    want_conf > "$conf.new" && mv "$conf.new" "$conf"
    echo restart
fi
