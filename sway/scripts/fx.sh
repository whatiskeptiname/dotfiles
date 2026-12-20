#!/bin/bash
# Window effects that only SwayFX has: rounded corners, soft shadows,
# dimmed unfocused windows, and blur behind the bar, launcher,
# notifications and panels. Sent at runtime by burn-in.sh instead of being
# written in sway/config, so the same config still loads on plain sway
# (which would reject these commands). On plain sway the first command
# fails and nothing else is sent.
# fx.sh [top|bottom]: the bar's edge this boot (burn-in.sh passes it). The
# light comes from the bar, where apps are launched from, so window shadows
# fall away from it: downward with the bar on top, upward at the bottom.
# FX_STRICT=1 (tests/fx-check.sh) reports any command SwayFX rejects;
# FX_LOG=<file> records every command sent.

swaymsg corner_radius 12 > /dev/null 2>&1 || exit 0

fx() {
    local out
    [[ -n ${FX_LOG:-} ]] && echo "$*" >> "$FX_LOG"
    if ! out=$(swaymsg -- "$@" 2>&1); then   # --: a negative number is not an option
        [[ -n ${FX_STRICT:-} ]] && echo "rejected: $* → $out"
    fi
}

fx shadows enable
# Window shadows: a faint, tight edge (6px, a fifth black), just enough to
# lift a window off the wallpaper, falling 2px away from the bar.
fx shadow_blur_radius 6
if [[ ${1:-top} == bottom ]]; then fx shadow_offset 0 -2; else fx shadow_offset 0 2; fi
fx shadow_color '#00000033'
fx default_dim_inactive 0.12
# No window animations: with any (even 1 ms), SwayFX 0.6 leaves the windows
# of a workspace undrawn, showing only the wallpaper, when you switch to it
# from one with a fullscreen window (a fullscreen video). 0 also turns off
# animations left on by an older config at a reload. A workspace that
# already went blank stays blank (a reload doesn't help) until sway makes it
# anew: log in again, or move its windows out and back once it's gone.
# (tests/fullscreen-switch-check.sh)
fx animation_duration_ms 0
fx dim_inactive_colors.unfocused '#000000FF'
fx blur enable
fx blur_passes 2
fx blur_radius 4

# Layers (by namespace): blur what's behind their see-through parts only,
# so the gaps between the bar's pills stay clear.
for ns in waybar rofi swaync-control-center swaync-notification-window bar-menu pomodoro-panel swayosd; do
    # Quoted inside the command: sway would split it at the ";" otherwise.
    fx "layer_effects $ns \"blur enable; blur_ignore_transparent enable\""
done
