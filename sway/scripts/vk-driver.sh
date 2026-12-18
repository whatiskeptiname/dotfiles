#!/bin/bash
# Prints the Vulkan driver file of the GPU beside an NVIDIA card (AMD or
# Intel), for VK_DRIVER_FILES. GTK 4 otherwise loads every Vulkan driver,
# NVIDIA's included, and keeps that card awake: the popup (swayosd) drew
# on it, in 184 MB instead of 83. Fails, printing nothing, without NVIDIA
# or without another GPU. DRM_DIR and VK_ICD_DIR replace /sys/class/drm and
# /usr/share/vulkan/icd.d (tests).
dir=${DRM_DIR:-/sys/class/drm}
icd=${VK_ICD_DIR:-/usr/share/vulkan/icd.d}
nvidia='' other=''
for c in "$dir"/card[0-9]*; do
    [[ ${c##*/} == *-* ]] && continue   # card1-eDP-1 and such: connectors
    case $(cat "$c/device/vendor" 2>/dev/null) in
        0x10de) nvidia=1 ;;
        0x1002) other=${other:-radeon} ;;
        0x8086) other=${other:-intel} ;;
    esac
done
[[ -n $nvidia && -n $other && -f $icd/${other}_icd.x86_64.json ]] || exit 1
echo "$icd/${other}_icd.x86_64.json"
