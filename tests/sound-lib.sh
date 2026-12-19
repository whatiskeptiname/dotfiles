#!/bin/bash
# A private PipeWire + WirePlumber for the sound checks: its own runtime
# folder, device scanning off (so the real audio is never touched), stand-in
# outputs that report the speakers' and the EW300's IDs, and sound/pipewire's
# filters (Headphones 3D with a made-up 14-channel profile).
# Source it, then: sound_up DIR. It sets the environment to the private
# instance; sound_down stops it (only the processes it started).
# PipeWire's PulseAudio side runs too, for pactl (desk).
# Helpers: py (tone/hrir/level), level SINK -- PLAYARGS, between V LO HI.
repo=$(dirname "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")")
sound_up() {
t=$1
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
setsid sh -c 'echo $$ >> "$0/pids"; exec pipewire -c pipewire-pulse.conf' "$t" > "$t/pulse.log" 2>&1 < /dev/null &
for _ in $(seq 50); do pw-cli i effect_input.headphones-3d >/dev/null 2>&1 && break; sleep 0.1; done
sleep 1
}
sound_down() { local pids; mapfile -t pids < "$t/pids" 2>/dev/null; (( ${#pids[@]} )) && kill "${pids[@]}" 2>/dev/null; sleep 0.3; }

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
