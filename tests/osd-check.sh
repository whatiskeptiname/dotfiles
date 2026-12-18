#!/bin/bash
# Checks sway/scripts/osd-start.sh (the volume/brightness popup):
# - it replaces this session's swayosd-server only, not another session's;
# - with an NVIDIA card beside another GPU it limits the popup to the other
#   GPU's Vulkan driver (sway/scripts/vk-driver.sh), so GTK doesn't load
#   NVIDIA's and keep that card awake; with NVIDIA alone it changes nothing;
# - on this machine, if it has an NVIDIA card, the real popup in the hidden
#   session (tests/nested-shot.sh) holds no NVIDIA device open.
# Stand-ins for the first two: a fake swayosd-server first on PATH, fake
# /sys/class/drm and Vulkan driver folders, made-up XDG_RUNTIME_DIRs.
# Usage: tests/osd-check.sh   → "ok osd" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/osd-check.XXXXXX")
fail=0; no() { echo "FAIL: $*"; fail=1; }
ours() {  # the stand-ins this check started (by their runtime dir)
    local p
    for p in $(pgrep -u "$UID" -x swayosd-server); do
        { tr '\0' '\n' < "/proc/$p/environ"; } 2>/dev/null | grep -q "^XDG_RUNTIME_DIR=$out/" && echo "$p"
    done
}
trap 'kill $(ours) 2>/dev/null; rm -rf "$out"' EXIT
mkdir -p "$out/bin" "$out/vk" "$out/mine" "$out/other"
cat > "$out/bin/swayosd-server" <<FAKE
#!/bin/bash
echo "\${VK_DRIVER_FILES:-unset}" > "\$XDG_RUNTIME_DIR/vk"
sleep 60 & trap "kill \\\$!" EXIT; wait
FAKE
chmod +x "$out/bin/swayosd-server"
touch "$out/vk/intel_icd.x86_64.json" "$out/vk/nvidia_icd.x86_64.json"
gpu() {  # DIR CARD VENDOR
    mkdir -p "$1/$2/device" "$1/$2-eDP-1"; echo "$3" > "$1/$2/device/vendor"
}
gpu "$out/hybrid" card0 0x10de; gpu "$out/hybrid" card1 0x8086
gpu "$out/nvonly" card0 0x10de
export PATH=$out/bin:$PATH VK_ICD_DIR=$out/vk
start() {  # SESSION DRM_DIR
    XDG_RUNTIME_DIR=$out/$1 DRM_DIR=$2 "$repo/sway/scripts/osd-start.sh" "$out/style.css"
    sleep 0.5
}
running() { [[ -d /proc/$1 && $(awk '/^State/ {print $2}' "/proc/$1/status") != Z ]]; }
start other "$out/nvonly"; other=$(ours)
start mine "$out/hybrid";  first=$(ours | grep -vx "$other")
start mine "$out/hybrid";  second=$(ours | grep -vx "$other")
running "$other" || no "osd-start.sh ended another session's popup"
[[ -n $first && $first != "$second" ]] && running "$first" && no "the old popup is still running"
[[ -n $second ]] || no "osd-start.sh didn't start a popup"
[[ $(cat "$out/mine/vk" 2>/dev/null) == "$out/vk/intel_icd.x86_64.json" ]] \
    || no "beside NVIDIA it gave the popup '$(cat "$out/mine/vk" 2>/dev/null)', not Intel's Vulkan driver"
[[ $(cat "$out/other/vk" 2>/dev/null) == unset ]] \
    || no "with NVIDIA alone it set VK_DRIVER_FILES to '$(cat "$out/other/vk" 2>/dev/null)'"

# The real popup, in the hidden session, on this machine's GPUs.
if grep -qs 0x10de /sys/class/drm/card*/device/vendor && command -v swayosd-server > /dev/null; then
    PATH=${PATH#"$out/bin:"}; unset VK_ICD_DIR
    probe=$out/probe.sh
    cat > "$probe" <<PROBE
#!/bin/bash
"$repo/sway/scripts/osd-start.sh" "$repo/swayosd/style.css"; sleep 2
swayosd-client --custom-message check --custom-icon audio-volume-high > /dev/null 2>&1; sleep 1.5
p=\$(pgrep -u "\$UID" -x swayosd-server -n)
ls -l /proc/\$p/fd 2>/dev/null | grep -c -E '/dev/(nvidia|dri/renderD12[0-9])' > /dev/null
ls -l /proc/\$p/fd 2>/dev/null | grep -o -E '/dev/(nvidia[a-z0-9-]*|dri/[a-zA-Z0-9]+)' | sort -u > "$out/real-fds"
PROBE
    chmod +x "$probe"
    SHOT_WAIT=5 "$here/nested-shot.sh" "$out/shot.png" "$probe" > /dev/null 2>&1
    [[ -s $out/real-fds ]] || no "the real popup didn't start in the hidden session"
    grep -q nvidia "$out/real-fds" && no "the real popup holds the NVIDIA card open: $(tr '\n' ' ' < "$out/real-fds")"
fi
(( fail )) || echo "ok osd"
exit $fail
