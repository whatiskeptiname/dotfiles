#!/usr/bin/env bash
# The bar runs desk gpu --watch (rust/src/gpu.rs) now. This stays as what
# tests/rust-cells-check.sh and bench/script-cost.sh compare it with.

state_file="${XDG_RUNTIME_DIR:-/tmp}/waybar-gpu-index"
name_cache="${XDG_RUNTIME_DIR:-/tmp}/waybar-gpu-names"   # pci slot|name lines
cache="${XDG_RUNTIME_DIR:-/tmp}/waybar-gpu-stats"         # last run's stats

# On-click: show the next GPU at once. Collecting stats takes ~0.1 s
# (nvidia-smi), so the click doesn't: it moves the index and marks the last
# stats for reuse, and the redraw it asks waybar for shows those. The next
# regular update (every 2 s) collects fresh ones.
if [ "$1" = next ] && [ -f "$cache" ]; then
    . "$cache"
    if [ "${#gpus[@]}" -gt 0 ]; then
        idx=$(cat "$state_file" 2>/dev/null)
        [[ "$idx" =~ ^[0-9]+$ ]] || idx=0
        echo $(( (idx + 1) % ${#gpus[@]} )) > "$state_file"
        : > "$cache.reuse"
        pkill -RTMIN+8 -x waybar
        exit 0
    fi
fi
from_cache=
if [ -f "$cache.reuse" ]; then
    rm -f "$cache.reuse"
    . "$cache" && [ "${#gpus[@]}" -gt 0 ] && from_cache=1
fi

# This runs every 2 s, so it must not wake a sleeping GPU: reading a PCI
# device's config space (lspci, nvidia-smi) powers it up, and polling would
# keep it awake for good. GPU names come from lspci once per boot (cached);
# the NVIDIA GPU is only queried while it's already awake (its name is
# cached from nvidia-smi).
gpu_name() {  # pci-device-path fallback
    local slot=${1##*/} name
    name=$(grep -m1 "^$slot|" "$name_cache" 2>/dev/null | cut -d'|' -f2-)
    if [ -z "$name" ]; then
        name=$(lspci -s "$slot" 2>/dev/null | sed 's/^[^ ]* [^:]*: //; s/ (rev .*//')
        [ -n "$name" ] && echo "$slot|$name" >> "$name_cache"
    fi
    echo "${name:-$2}"
}

nv_dev=
for d in /sys/bus/pci/devices/*; do
    [ "$(<"$d/vendor")" = 0x10de ] && [[ "$(<"$d/class")" == 0x03* ]] && { nv_dev=$d; break; }
done

# Must match format-icons in waybar/config.jsonc's custom/gpu module.
ICON_INTEGRATED=$'\U000f0328'  # md-layers
ICON_DEDICATED=$'\U000f0fb2'   # md-expansion_card_variant

if [ -z "$from_cache" ]; then
# Detect which DRM card sway is using
active_card_path=""
active_vendor=""

sway_pid=$(pgrep -x sway | head -1)
if [ -n "$sway_pid" ]; then
    for dev in $(readlink /proc/$sway_pid/fd/* 2>/dev/null | grep '/dev/dri/card'); do
        card_num=${dev##*card}
        card_path="/sys/class/drm/card${card_num}/device"
        vendor=$(cat "$card_path/vendor" 2>/dev/null)
        case "$vendor" in
            0x1002) active_vendor="amd";    active_card_path="$card_path"; break ;;
            0x10de) active_vendor="nvidia"; break ;;
            0x8086) active_vendor="intel";  active_card_path="$card_path"; break ;;
        esac
    done
fi

# Fallback: any AMD card
if [ -z "$active_vendor" ]; then
    for f in /sys/class/drm/card*/device/gpu_busy_percent; do
        [ -f "$f" ] || continue
        active_vendor="amd"; active_card_path=$(dirname "$f"); break
    done
fi
[ -z "$active_vendor" ] && command -v nvidia-smi &>/dev/null && active_vendor="nvidia"
fi

# --- stat collectors ---

amd_stats() {
    local p="$1"
    local usage vram_used vram_total um tm temp temp_raw name
    usage=$(cat "$p/gpu_busy_percent" 2>/dev/null || echo "0")
    vram_used=$(cat "$p/mem_info_vram_used" 2>/dev/null || echo "0")
    vram_total=$(cat "$p/mem_info_vram_total" 2>/dev/null || echo "0")
    um=$((vram_used / 1024 / 1024)); tm=$((vram_total / 1024 / 1024))
    temp="N/A"
    for hwmon in /sys/class/hwmon/hwmon*/name; do
        [ "$(cat "$hwmon" 2>/dev/null)" = "amdgpu" ] || continue
        temp_raw=$(cat "$(dirname "$hwmon")/temp1_input" 2>/dev/null || echo "0")
        temp=$((temp_raw / 1000)); break
    done
    name=$(cat "$p/product_name" 2>/dev/null)
    [ -z "$name" ] && name=$(gpu_name "$(readlink -f "$p")" "AMD GPU")
    echo "${name}|${usage}|${um}|${tm}|${temp}"
}

nvidia_stats() {
    local line name usage um tm temp
    if [ -n "$nv_dev" ] && [ "$(<"$nv_dev/power/runtime_status")" != active ]; then
        # Name as nvidia-smi last reported it (lspci would wake the GPU).
        name=$(grep -m1 "^nvidia|" "$name_cache" 2>/dev/null | cut -d'|' -f2-)
        echo "${name:-NVIDIA GPU}|asleep|||"; return
    fi
    line=$(nvidia-smi --query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu \
           --format=csv,noheader,nounits 2>/dev/null | head -1)
    [ -z "$line" ] && return
    name=$(echo "$line" | cut -d',' -f1 | xargs)
    grep -q "^nvidia|" "$name_cache" 2>/dev/null || echo "nvidia|$name" >> "$name_cache"
    usage=$(echo "$line" | cut -d',' -f2 | xargs)
    um=$(echo "$line"    | cut -d',' -f3 | xargs)
    tm=$(echo "$line"    | cut -d',' -f4 | xargs)
    temp=$(echo "$line"  | cut -d',' -f5 | xargs)
    echo "${name}|${usage}|${um}|${tm}|${temp}"
}

# A GPU is "integrated" when its DRM device is the one the firmware booted
# with (boot_vga=1) — on hybrid laptops that's always the SoC/APU graphics.
# NVIDIA never ships an integrated x86 desktop/laptop GPU, so it's always dedicated.
gpu_kind() {
    local vendor="$1" path="$2"
    if [ "$vendor" = "nvidia" ]; then
        echo "dedicated"; return
    fi
    if [ -n "$path" ] && [ "$(cat "$path/boot_vga" 2>/dev/null)" = "1" ]; then
        echo "integrated"
    else
        echo "dedicated"
    fi
}

tooltip_section() {
    # "name|usage|vram_used|vram_total|temp" [label] [icon]
    local IFS='|'; read -r name usage um tm temp <<< "$1"
    local label="${2:+  ($2)}"
    local icon="${3:+$3 }"
    if [ "$usage" = asleep ]; then
        printf '%s%s%s\nAsleep (powered off)' "$icon" "$name" "$label"; return
    fi
    printf '%s%s%s\nGPU: %s%%\nVRAM: %s/%s MB\nTemp: %s°C' \
        "$icon" "$name" "$label" "$usage" "$um" "$tm" "$temp"
}

# --- enumerate all GPUs (active first, then dedicated/other) ---

if [ -z "$from_cache" ]; then
gpus=()
labels=()
kinds=()

active=""
case "$active_vendor" in
    amd)    active=$(amd_stats "$active_card_path") ;;
    nvidia) active=$(nvidia_stats) ;;
esac
if [ -n "$active" ]; then
    gpus+=("$active"); labels+=("active"); kinds+=("$(gpu_kind "$active_vendor" "$active_card_path")")
fi

# NVIDIA discrete (when active is AMD/Intel)
if [ "$active_vendor" != "nvidia" ] && command -v nvidia-smi &>/dev/null; then
    nv=$(nvidia_stats)
    [ -n "$nv" ] && { gpus+=("$nv"); labels+=("dedicated"); kinds+=("dedicated"); }
fi

# Other AMD cards (dedicated or second integrated)
for f in /sys/class/drm/card*/device/gpu_busy_percent; do
    [ -f "$f" ] || continue
    card_path=$(dirname "$f")
    [ "$card_path" = "$active_card_path" ] && continue
    stats=$(amd_stats "$card_path")
    [ -n "$stats" ] && { gpus+=("$stats"); labels+=("dedicated"); kinds+=("$(gpu_kind "amd" "$card_path")"); }
done
declare -p gpus labels kinds > "$cache.tmp" 2>/dev/null && mv "$cache.tmp" "$cache"
fi

count=${#gpus[@]}

if [ "$count" -eq 0 ]; then
    [ "$1" = "next" ] && exit 0
    echo '{"text": "N/A", "tooltip": "No GPU detected"}'; exit 0
fi

idx=$(cat "$state_file" 2>/dev/null)
[[ "$idx" =~ ^[0-9]+$ ]] || idx=0

# --- on-click: advance to next GPU and ask waybar to redraw ---
if [ "$1" = "next" ]; then
    idx=$(( (idx + 1) % count ))
    echo "$idx" > "$state_file"
    pkill -RTMIN+8 -x waybar
    exit 0
fi

idx=$(( idx % count ))

IFS='|' read -r _ usage um _ temp <<< "${gpus[$idx]}"
# Fixed-width numbers (fig.sh), so the cell keeps its size; temperature dimmed.
. "$(dirname "$0")/fig.sh"
bar_text="$(fig_pad "$usage" 3)% $(fig_pad "$um" 4)M <span alpha='55%'>$(fig_pad "$temp" 2)°C</span> "
[ "$usage" = asleep ] && bar_text="asleep "

tooltip=""
for i in "${!gpus[@]}"; do
    label="${labels[$i]}"
    [ "$i" -eq "$idx" ] && label="${label}, shown"
    icon="$ICON_DEDICATED"
    [ "${kinds[$i]}" = "integrated" ] && icon="$ICON_INTEGRATED"
    section=$(tooltip_section "${gpus[$i]}" "$label" "$icon")
    tooltip="${tooltip:+${tooltip}\n\n}${section}"
done

# The fans (fans.sh), once after all GPUs.
fans=$("$(dirname "$0")/fans.sh")
[ -n "$fans" ] && tooltip="${tooltip}\n\n${fans}"

# Escape newlines for JSON
tooltip_json=$(printf '%s' "$tooltip" | sed ':a;N;$!ba;s/\n/\\n/g')

echo "{\"text\": \"${bar_text}\", \"alt\": \"${kinds[$idx]}\", \"tooltip\": \"${tooltip_json}\"}"
