#!/bin/bash
# Checks sound/pipewire in a private PipeWire + WirePlumber (own runtime
# folder, device scanning off, so the real audio isn't touched), with
# stand-in outputs that report the speakers' and the EW300's IDs:
#   - the speaker tuning and the EW300 correction sit in front of their own
#     device by themselves, and neither becomes the default output
#   - EW300: 7.5 kHz comes out ~3.9 dB louder than 1 kHz (AutoEQ's lift)
#   - speakers: quiet sound comes out louder, peaks stop at -1 dB, and the
#     widening puts some of the left channel, inverted, on the right
#   - Headphones 3D plays through the EW300 correction and places a
#     front-left sound left (with a made-up 14-channel profile, so it needs
#     neither the download nor ~/.local/share)
# Needs pipewire-module-filter-chain-lv2, lsp-plugins-lv2, calf, and uv.
# Usage: tests/sound-check.sh   → "ok sound" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
t=$(mktemp -d "${TMPDIR:-/tmp}/sound-check.XXXXXX")
fail=0; no() { echo "FAIL: $*"; fail=1; }
cleanup() { local pids; mapfile -t pids < "$t/pids" 2>/dev/null; (( ${#pids[@]} )) && kill "${pids[@]}" 2>/dev/null; sleep 0.3; rm -rf "${t:?}"; }
trap cleanup EXIT

export XDG_RUNTIME_DIR=$t/run PIPEWIRE_RUNTIME_DIR=$t/run XDG_CONFIG_HOME=$t/cfg XDG_STATE_HOME=$t/state HOME=$t/home
unset DBUS_SESSION_BUS_ADDRESS PIPEWIRE_REMOTE XDG_DATA_HOME
d=$t/cfg/pipewire/pipewire.conf.d
mkdir -p "$t/run" "$d" "$t/cfg/wireplumber/wireplumber.conf.d" "$t/home"; chmod 700 "$t/run"
cat > "$t/cfg/wireplumber/wireplumber.conf.d/10-test.conf" <<'EOF'
wireplumber.profiles = { main = { monitor.alsa = disabled monitor.alsa-midi = disabled monitor.bluez = disabled
  monitor.bluez.midi = disabled monitor.v4l2 = disabled monitor.libcamera = disabled
  support.reserve-device = disabled support.portal-permissionstore = disabled } }
EOF
cat > "$d/10-fake.conf" <<'EOF'
context.objects = [
  { factory = adapter args = { factory.name = support.null-audio-sink node.name = "fake_speakers"
      media.class = Audio/Sink audio.position = [ FL FR ] alsa.components = "HDA:10ec0257,17aa3dfa,00100001" priority.session = 1009 } }
  { factory = adapter args = { factory.name = support.null-audio-sink node.name = "fake_ew300"
      media.class = Audio/Sink audio.position = [ FL FR ] alsa.components = "USB31b2:0111" priority.session = 1109 } }
]
EOF
cp "$repo"/sound/pipewire/*.conf "$d/"

py() { uv run --quiet --with numpy --with soundfile python "$t/sig.py" "$@"; }
cat > "$t/sig.py" <<'EOF'
import sys, numpy as np, soundfile as sf
if sys.argv[1] == "tone":   # tone OUT CHANNELS CH FREQ AMP: a 2 s sine on channel CH
    out, n, ch, f, a = sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), float(sys.argv[5]), float(sys.argv[6])
    t = np.arange(96000) / 48000
    x = np.zeros((len(t), n), dtype=np.float32); x[:, ch] = a * np.sin(2 * np.pi * f * t)
    sf.write(out, x, 48000, subtype="FLOAT")
elif sys.argv[1] == "hrir":  # hrir OUT: 14 channels; each ear hears its own side at 1, the other at 0.25
    x = np.zeros((256, 14), dtype=np.float32)
    near = [0, 2, 4, 6, 7, 9, 11, 13]   # HeSuVi: FL_L SL_L RL_L FC_L FR_R SR_R RR_R FC_R
    for c in range(14): x[0, c] = 1.0 if c in near else 0.25
    sf.write(sys.argv[2], x, 48000, subtype="FLOAT")
else:                        # level IN: per channel "rms peak" dBFS of the middle second
    x, _ = sf.read(sys.argv[2], always_2d=True); x = x[len(x)//4: 3*len(x)//4]
    db = lambda v: 20 * np.log10(v + 1e-12)
    print(" ".join(f"{db(np.sqrt(np.mean(c**2))):.1f} {db(np.max(np.abs(c))):.1f}" for c in x.T))
EOF
py hrir "$t/hrir.wav"
sed "s|@HRIR@|$t/hrir.wav|g" "$repo/sound/pipewire/headphones-3d.conf.in" > "$d/62-headphones-3d.conf"
for f in 1000 7500; do py tone "$t/t$f.wav" 2 0 $f 0.25; done
py tone "$t/quiet.wav" 2 0 1000 0.01; py tone "$t/loud.wav" 2 0 1000 1.0; py tone "$t/fl8.wav" 8 0 1000 0.25

: > "$t/pids"
setsid sh -c 'echo $$ >> "$0/pids"; exec pipewire' "$t" > "$t/pw.log" 2>&1 < /dev/null &
sleep 1
setsid sh -c 'echo $$ >> "$0/pids"; exec wireplumber' "$t" > "$t/wp.log" 2>&1 < /dev/null &
for _ in $(seq 50); do pw-cli i effect_input.headphones-3d >/dev/null 2>&1 && break; sleep 0.1; done
sleep 1
for n in speakers ew300 headphones-3d; do
    pw-cli i "effect_input.$n" >/dev/null 2>&1 || no "effect_input.$n didn't load: $(grep -i -E 'error|fail' "$t/pw.log" | head -3)"
done
[[ $(wpctl inspect @DEFAULT_AUDIO_SINK@ 2>/dev/null | grep -o 'node.name = "[^"]*"') == 'node.name = "fake_ew300"' ]] ||
    no "the default output isn't the EW300: $(wpctl inspect @DEFAULT_AUDIO_SINK@ 2>/dev/null | grep node.name)"

# level SINK -- PLAYARGS: L-rms L-peak R-rms R-peak at SINK's monitor while pw-play PLAYARGS runs.
# The recorder is linked by hand: a smart filter would redirect it to the filter's input.
level() {
    local sink=$1 r; shift 2
    pw-record -P '{ node.autoconnect = false node.name = check_rec }' --channels 2 "$t/rec.wav" & r=$!
    for _ in $(seq 30); do pw-link "$sink:monitor_FL" check_rec:input_FL 2>/dev/null && break; sleep 0.1; done
    pw-link "$sink:monitor_FR" check_rec:input_FR
    pw-play "$@"; sleep 0.3; kill $r; wait $r 2>/dev/null
    py level "$t/rec.wav"
}
between() { awk -v v="$1" -v lo="$2" -v hi="$3" 'BEGIN { exit !(v >= lo && v <= hi) }'; }

# EW300: AutoEQ's preamp -4 dB, +4.3 dB near 7.5 kHz
read -r a _ _ _ < <(level fake_ew300 -- "$t/t1000.wav")
read -r b _ _ _ < <(level fake_ew300 -- "$t/t7500.wav")
between "$(awk -v a="$a" -v b="$b" 'BEGIN { print b - a }')" 3.0 4.8 ||
    no "EW300: 7.5 kHz vs 1 kHz is $a -> $b dB, wanted ~+3.9"

# speakers: input peaks -40 dB and 0 dB
read -r _ qp _ _ < <(level fake_speakers -- --target fake_speakers "$t/quiet.wav")
between "$qp" -35 -30 || no "speakers: a -40 dB tone came out at $qp dB peak, wanted louder (~-32)"
read -r _ lp rr _ < <(level fake_speakers -- --target fake_speakers "$t/loud.wav")
between "$lp" -1.5 -0.8 || no "speakers: a full-scale tone peaked at $lp dB, wanted -1"
between "$rr" -30 -10 || no "speakers: the widening put $rr dB of the left on the right"

# 3D: front-left only, through the EW300 correction
pw-play --target effect_input.headphones-3d --channels 8 --channel-map FL,FR,FC,LFE,RL,RR,SL,SR "$t/fl8.wav" & p=$!
sleep 0.8; links=$(pw-link -l); wait $p
grep -A1 '^effect_output.headphones-3d:output_FL' <<< "$links" | grep -q 'effect_input.ew300' ||
    no "Headphones 3D doesn't play through the EW300 correction"
read -r l _ r _ < <(level fake_ew300 -- --target effect_input.headphones-3d --channels 8 --channel-map FL,FR,FC,LFE,RL,RR,SL,SR "$t/fl8.wav")
between "$(awk -v l="$l" -v r="$r" 'BEGIN { print l - r }')" 10 14 ||
    no "Headphones 3D: front-left came out L $l / R $r dB, wanted the right ear 12 dB under the left"

(( fail )) && exit 1
echo "ok sound"
