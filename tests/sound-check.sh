#!/bin/bash
# Checks sound/pipewire in a private PipeWire + WirePlumber (own runtime
# folder, device scanning off, so the real audio isn't touched), with
# stand-in outputs that report the speakers' and the EW300's IDs:
#   - the speaker tuning and the EW300 correction sit in front of their own
#     device by themselves, and neither becomes the default output
#   - EW300: 7.5 kHz comes out ~3.9 dB louder than 1 kHz (AutoEQ's lift)
#   - speakers: quiet sound comes out ~3 dB louder, peaks stop at -1 dB, and the
#     widening puts some of the left channel, inverted, on the right
#   - Headphones 3D plays through the EW300 correction and places a
#     front-left sound left (with a made-up 14-channel profile, so it needs
#     neither the download nor ~/.local/share)
#   - the output menu's Sound tuning: desk finds the EW300's correction, and
#     switched off (and restored, as at login) the EW300 plays without it
# Needs pipewire-module-filter-chain-lv2, lsp-plugins-lv2, calf, and uv.
# Usage: tests/sound-check.sh   → "ok sound" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
t=$(mktemp -d "${TMPDIR:-/tmp}/sound-check.XXXXXX")
fail=0; no() { echo "FAIL: $*"; fail=1; }
# shellcheck source=tests/sound-lib.sh
. "$here/sound-lib.sh"
cleanup() { sound_down; rm -rf "${t:?}"; }
trap cleanup EXIT

sound_up "$t"
for n in speakers ew300 headphones-3d; do
    pw-cli i "effect_input.$n" >/dev/null 2>&1 || no "effect_input.$n didn't load: $(grep -i -E 'error|fail' "$t/pw.log" | head -3)"
done
[[ $(wpctl inspect @DEFAULT_AUDIO_SINK@ 2>/dev/null | grep -o 'node.name = "[^"]*"') == 'node.name = "fake_ew300"' ]] ||
    no "the default output isn't the EW300: $(wpctl inspect @DEFAULT_AUDIO_SINK@ 2>/dev/null | grep node.name)"

# EW300: AutoEQ's preamp -4 dB, +4.3 dB near 7.5 kHz
read -r a _ _ _ < <(level fake_ew300 -- "$t/t1000.wav")
read -r b _ _ _ < <(level fake_ew300 -- "$t/t7500.wav")
between "$(awk -v a="$a" -v b="$b" 'BEGIN { print b - a }')" 3.0 4.8 ||
    no "EW300: 7.5 kHz vs 1 kHz is $a -> $b dB, wanted ~+3.9"

# speakers: input peaks -40 dB and 0 dB
read -r _ qp _ _ < <(level fake_speakers -- --target fake_speakers "$t/quiet.wav")
between "$qp" -38.5 -35.5 || no "speakers: a -40 dB tone came out at $qp dB peak, wanted ~3 dB louder (~-37)"
read -r _ lp rr _ < <(level fake_speakers -- --target fake_speakers "$t/loud.wav")
between "$lp" -4 -0.8 || no "speakers: a full-scale tone peaked at $lp dB, wanted under -1"
between "$rr" -30 -10 || no "speakers: the widening put $rr dB of the left on the right"
# The limiter: with the boost turned up to +12 dB (here only), peaks still stop at -1 dB
sid=$(pw-dump | jq -r '.[] | select(.info.props["node.name"] == "effect_input.speakers") | .id')
pw-cli s "$sid" Props '{ params = [ "comp:mk" 4.0 ] }' > /dev/null; sleep 0.3
read -r _ lp _ _ < <(level fake_speakers -- --target fake_speakers "$t/loud.wav")
between "$lp" -1.5 -0.8 || no "speakers: boosted, a full-scale tone peaked at $lp dB, wanted the limiter's -1"

# 3D: front-left only, through the EW300 correction
pw-play --target effect_input.headphones-3d --channels 8 --channel-map FL,FR,FC,LFE,RL,RR,SL,SR "$t/fl8.wav" & p=$!
sleep 0.8; links=$(pw-link -l); wait $p
grep -A1 '^effect_output.headphones-3d:output_FL' <<< "$links" | grep -q 'effect_input.ew300' ||
    no "Headphones 3D doesn't play through the EW300 correction"
read -r l _ r _ < <(level fake_ew300 -- --target effect_input.headphones-3d --channels 8 --channel-map FL,FR,FC,LFE,RL,RR,SL,SR "$t/fl8.wav")
between "$(awk -v l="$l" -v r="$r" 'BEGIN { print l - r }')" 10 14 ||
    no "Headphones 3D: front-left came out L $l / R $r dB, wanted the right ear 12 dB under the left"

# Headphones 3D says it's headphones, so the menu and the bar show a headphone icon
[[ $(pactl -f json list sinks 2>/dev/null | jq -r '.[] | select(.name == "effect_input.headphones-3d") | .properties["device.form_factor"]') == headphone ]] ||
    no "Headphones 3D doesn't say it's headphones (device.form_factor), so it gets the speaker icon"

# The output menu's Sound tuning: desk finds the EW300's correction in front
# of the default output; switched off (saved, then restored as at login) the
# EW300 plays without it: 1 kHz no longer 4 dB down
desk=$repo/rust/target/release/desk
"$desk" menu --list 2>/dev/null | grep -qx 'out tuning ew300 on' ||
    no "desk menu --list doesn't show the EW300's tuning on: $("$desk" menu --list 2>&1 | grep -E '^out (tuning|level)')"
mkdir -p "$HOME/.local/state"; echo ew300 > "$HOME/.local/state/sound-tuning"
"$desk" menu --restore-tuning; sleep 0.5
"$desk" menu --list 2>/dev/null | grep -qx 'out tuning ew300 off' || no "desk menu --list doesn't show the EW300's tuning off"
read -r off _ _ _ < <(level fake_ew300 -- "$t/t1000.wav")
between "$(awk -v a="$a" -v o="$off" 'BEGIN { print o - a }')" 3.0 4.8 ||
    no "EW300 tuning off: 1 kHz is $a -> $off dB, wanted ~4 dB louder (uncorrected)"

(( fail )) && exit 1
echo "ok sound"
