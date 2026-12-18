#!/bin/bash
# Randomizes static UI elements on each start to prevent OLED burn-in

# The repo this script lives in (sway runs it through a symlink).
REPO=$(cd "$(dirname "$(readlink -f "$0")")/../.." && pwd)
WAYBAR_TEMPLATE="$REPO/waybar/config.jsonc"
WAYBAR_CSS_TEMPLATE="$REPO/waybar/style.css"
COLORS_FILE="$REPO/waybar/colors/colors.dark.css"
WAYBAR_RUNTIME="/tmp/waybar-runtime.jsonc"
WAYBAR_CSS_RUNTIME="/tmp/waybar-runtime.css"
STATE_FILE="$HOME/.cache/burn-in-palette-state"
ROFI_THEME_RUNTIME="$HOME/.cache/ui-theme.rasi"   # imported by rofi/spotlight.rasi
SWAYNC_CSS_TEMPLATE="$REPO/swaync/style.css"
SWAYNC_CSS_RUNTIME="/tmp/swaync-runtime.css"
OSD_CSS_TEMPLATE="$REPO/swayosd/style.css"
OSD_CSS_RUNTIME="/tmp/swayosd-runtime.css"

# Dry run (tests/burn-in-check.sh): BURN_IN_DRY=<dir> writes every generated
# file into <dir> and exits before touching the session (no wallpaper,
# swaymsg or restarts), with its own palette state so the live rotation
# is left alone.
if [[ -n ${BURN_IN_DRY:-} ]]; then
    WAYBAR_RUNTIME="$BURN_IN_DRY/waybar-runtime.jsonc"
    WAYBAR_CSS_RUNTIME="$BURN_IN_DRY/waybar-runtime.css"
    STATE_FILE="$BURN_IN_DRY/palette-state"
    ROFI_THEME_RUNTIME="$BURN_IN_DRY/ui-theme.rasi"
    SWAYNC_CSS_RUNTIME="$BURN_IN_DRY/swaync-runtime.css"
    OSD_CSS_RUNTIME="$BURN_IN_DRY/swayosd-runtime.css"
    touch "$STATE_FILE"
fi

# ── Gradient theme — two complementary hues, one for "info" (read-only
# sensor) cells and one for "control" (interactive) cells, each rendered
# as a smooth lightness gradient instead of independent random colors.
# The hue pair rotates each boot (anti-burn-in) — same rotate-before-
# repeat mechanism the old flat color pool used — but the gradient itself
# (how shades vary within a hue) is fixed, so it holds for every theme.
# Anchors skip 0/180: red is reserved for urgent windows, and 180 is red's
# complement, so either landing there would collide with that meaning.
ANCHOR_HUES=(30 60 90 120 150 210 240 270 300 330)
TOTAL=${#ANCHOR_HUES[@]}

# Cycle through start indices so hues rotate before repeating
mapfile -t USED < "$STATE_FILE" 2>/dev/null
if [[ ${#USED[@]} -ge $TOTAL ]]; then
    USED=(); > "$STATE_FILE"
fi
ALL_INDICES=($(seq 0 $((TOTAL - 1))))
AVAILABLE=($(comm -23 <(printf '%s\n' "${ALL_INDICES[@]}" | sort) \
                       <(printf '%s\n' "${USED[@]}"    | sort)))
IDX=${AVAILABLE[$RANDOM % ${#AVAILABLE[@]}]}
echo "$IDX" >> "$STATE_FILE"

HUE_INFO=${ANCHOR_HUES[$IDX]}

# 5 info shades + 5 control shades + 1 clock color (info/control's blend)
read -ra THEME_COLORS <<< "$(python3 -c "
import colorsys, sys

def avoid_red(h):  # nudge away from 0/360 — reserved for urgent windows
    h %= 360
    return (h + 40) % 360 if (h < 15 or h > 345) else h

h_info_deg = float(sys.argv[1])
# Control sits 140° from info — enough contrast to read as a distinct
# family without being an exact complement, which would always RGB-blend
# to flat gray. Clock takes the hue exactly between the two.
h_control_deg = avoid_red(h_info_deg + 140)
h_clock_deg = avoid_red(h_info_deg + 70)
h_info, h_control, h_clock = h_info_deg / 360, h_control_deg / 360, h_clock_deg / 360

def shade(h, l, s=0.62):
    r, g, b = colorsys.hls_to_rgb(h, l, s)
    return '#%02x%02x%02x' % (round(r * 255), round(g * 255), round(b * 255))

n_info, n_control = 5, 5
info = [shade(h_info, 0.72 - i * 0.32 / (n_info - 1)) for i in range(n_info)]
control = [shade(h_control, 0.72 - i * 0.32 / (n_control - 1)) for i in range(n_control)]
clock = shade(h_clock, 0.62, 0.68)
# Each bar cell its own shade: a few degrees of hue apart at the brightest
# lightness, so neighbouring cells are told apart but each side still
# reads as one colour (5 system cells, 4 controls).
# The whole range slides away from red (15..345 stays clear) rather than
# one step jumping out of the family.
def steps(centre, offsets):
    centre = min(max(centre % 360, 15 - min(offsets)), 345 - max(offsets))
    return [shade((centre + d) / 360, 0.72) for d in offsets]
info_cells = steps(h_info_deg, (-16, -8, 0, 8, 16))
control_cells = steps(h_control_deg, (-12, -4, 4, 12))

print(' '.join(info + control + [clock] + info_cells + control_cells))
" "$HUE_INFO")"

INFO_COLORS=("${THEME_COLORS[@]:0:5}")
CONTROL_COLORS=("${THEME_COLORS[@]:5:5}")
ACCENT="${THEME_COLORS[10]}"
# Per-cell icon colours: cpu, gpu, memory, disk, battery; volume, mic,
# brightness, notifications.
INFO_CELLS=("${THEME_COLORS[@]:11:5}")
CONTROL_CELLS=("${THEME_COLORS[@]:16:4}")
# The two colours of the bar: icons of things you look at, and of things
# you click (the brightest shade of each family). Scripts that print their
# own icon (mic.sh) read them from the environment waybar inherits.
LOOK="${INFO_COLORS[0]}"
CLICK="${CONTROL_COLORS[0]}"
export BAR_LOOK="$LOOK" BAR_CLICK="$CLICK" BAR_MIC="${CONTROL_CELLS[1]}"

# ── Clock separator (shifts pixels each boot) ────────────────────────────
SEP_POOL=(":" "-" "_" " " "∶")
CLOCK_SEP=${SEP_POOL[$RANDOM % ${#SEP_POOL[@]}]}

# ── 1. Random position + side ────────────────────────────────────────────
POSITIONS=("top" "bottom")
POSITION=${POSITIONS[$RANDOM % 2]}
FLIPPED=$((RANDOM % 2))
# Tests can pin the edge, in dry mode only.
[[ -n ${BURN_IN_DRY:-} && -n ${BURN_IN_POSITION:-} ]] && POSITION=$BURN_IN_POSITION

if [[ -z ${BURN_IN_DRY:-} ]]; then
    # ── Random wallpaper, frosted under the bar ──────────────────────────────
    # The bar is transparent between its cells, so its icons sit on the picture.
    # Each screen gets a copy of the wallpaper where the strip under the bar is
    # blurred and darkened (frosted glass in the wallpaper's own colours), fading
    # into the sharp picture below it.
    # Copies are cached per wallpaper, screen size and edge, so this costs a
    # second only the first time; it runs in the background meanwhile. Screens
    # that appear later (the tablet) get the plain wallpaper.
    WALLPAPER_DIR="$REPO/wallpapers"
    WALLPAPER=$(find "$WALLPAPER_DIR" -type f \( -name "*.jpg" -o -name "*.png" \) | shuf -n 1)
    swaymsg "output * bg $WALLPAPER fill"
    echo "$WALLPAPER" > "$HOME/.cache/current-wallpaper"
    BAR_HEIGHT=$(grep -oP '"height":\s*\K[0-9]+' "$WAYBAR_TEMPLATE" | head -1)
    (
        cache="$HOME/.cache/wallpaper-bar"
        mkdir -p "$cache"
        find "$cache" -type f -mtime +30 -delete 2>/dev/null   # (copies of old sizes)
        gravity=$([[ $POSITION == top ]] && echo north || echo south)
        swaymsg -t get_outputs | jq -r '.[] | select(.active) |
            (if (.transform | test("90|270")) then [.current_mode.height, .current_mode.width]
             else [.current_mode.width, .current_mode.height] end) as [$w, $h] |
            "\(.name) \($w) \($h) \(.scale)"' |
        while read -r name w h scale; do
            band=$(awk -v b="${BAR_HEIGHT:-36}" -v s="$scale" 'BEGIN { printf "%d", b * s + 0.5 }')
            fade=$band
            out="$cache/$(basename "${WALLPAPER%.*}")-${w}x${h}-$POSITION-$band-frost.jpg"
            if [[ ! -f $out ]]; then
                # The screen-sized picture; its strip under the bar (and as much
                # again to fade over) blurred and darkened to half; laid back over
                # it through a mask that's solid under the bar, then fades out.
                magick "$WALLPAPER" -resize "${w}x${h}^" -gravity center -extent "${w}x${h}" \
                    -write mpr:base +delete \
                    mpr:base -gravity "$gravity" -crop "${w}x$((band + fade))+0+0" +repage \
                    -virtual-pixel mirror -blur "0x$((band / 3))" -modulate 50,110 \
                    \( -size "${w}x${band}" xc:white -size "${w}x${fade}" gradient:white-black -append \
                       $([[ $POSITION == bottom ]] && echo -flip) \) \
                    -alpha off -compose CopyOpacity -composite \
                    mpr:base +swap -gravity "$gravity" -compose over -composite \
                    -quality 92 "$out.tmp.jpg" && mv "$out.tmp.jpg" "$out"
            fi
            [[ -f $out ]] && swaymsg output "$name" bg "$out" fill >/dev/null
        done
    ) &
fi

# ── 2. Six pills: things you look at on one side, things you click on the other
# Info side, edge → clock: workspaces, system. Control side, edge → clock:
# tray, controls, media. FLIPPED swaps which edge each side goes to. Each
# side is listed edge → clock, which is how modules-left reads; on the
# right it's reversed, since modules-right also renders left to right.
# Inside a pill the order is always left to right and is never flipped.
# Only the system and controls pills shuffle; volume and mic move as one
# unit (volume first), and notifications stay last.
INFO_ITEMS=("custom/cpu" memory "custom/gpu" disk battery)
INFO_SHUFFLED=($(printf '%s\n' "${INFO_ITEMS[@]}" | shuf))
SLIDER_UNITS=("pulseaudio custom/mic" backlight)
SLIDERS_SHUFFLED=($(printf '%s\n' "${SLIDER_UNITS[@]}" | shuf))   # word-split: flattens the units
CONTROLS=("${SLIDERS_SHUFFLED[@]}" "custom/notification")

INFO_SIDE=('"group/pill-ws"' '"group/pill-system"')
CONTROL_SIDE=('"group/pill-tray"' '"group/pill-controls"' '"group/pill-media"')

join() {
    local out="" a
    for a in "$@"; do
        [[ -z "$out" ]] && out="$a" || out="$out, $a"
    done
    echo "$out"
}
reverse() {
    local rev=() i
    for ((i = $#; i >= 1; i--)); do rev+=("${!i}"); done
    join "${rev[@]}"
}
quoted() {  # custom/cpu memory -> "custom/cpu", "memory"
    local q=() m
    for m in "$@"; do q+=("\"$m\""); done
    join "${q[@]}"
}

if [[ $FLIPPED -eq 0 ]]; then
    MODULES_LEFT=$(join "${INFO_SIDE[@]}");    MODULES_RIGHT=$(reverse "${CONTROL_SIDE[@]}")
else
    MODULES_LEFT=$(join "${CONTROL_SIDE[@]}"); MODULES_RIGHT=$(reverse "${INFO_SIDE[@]}")
fi

# ── 3. Build runtime waybar config ───────────────────────────────────────
# The patterns match the template's lines exactly (see config.jsonc).
sed \
  -e "s/\"position\": \"[^\"]*\"/\"position\": \"$POSITION\"/" \
  -e "s|\"modules-left\": \[\"group/pill-ws\", \"group/pill-system\"\]|\"modules-left\": [$MODULES_LEFT]|" \
  -e "s|\"modules-right\": \[\"group/pill-media\", \"group/pill-controls\", \"group/pill-tray\"\]|\"modules-right\": [$MODULES_RIGHT]|" \
  -e "s|\"modules\": \[\"custom/cpu\", \"memory\", \"custom/gpu\", \"disk\", \"battery\"\]|\"modules\": [$(quoted "${INFO_SHUFFLED[@]}")]|" \
  -e "s|\"modules\": \[\"pulseaudio\", \"custom/mic\", \"backlight\", \"custom/notification\"\]|\"modules\": [$(quoted "${CONTROLS[@]}")]|" \
  -e "s/@LOOK1@/${INFO_CELLS[0]}/g" -e "s/@LOOK2@/${INFO_CELLS[1]}/g" -e "s/@LOOK3@/${INFO_CELLS[2]}/g" \
  -e "s/@LOOK4@/${INFO_CELLS[3]}/g" -e "s/@LOOK5@/${INFO_CELLS[4]}/g" \
  -e "s/@CLICK1@/${CONTROL_CELLS[0]}/g" -e "s/@CLICK3@/${CONTROL_CELLS[2]}/g" \
  -e "s/@LOOK@/$LOOK/g" -e "s/@CLICK@/$CLICK/g" \
  -e "s/∶/$CLOCK_SEP/g" \
  "$WAYBAR_TEMPLATE" > "$WAYBAR_RUNTIME"

# ── 4. Build runtime CSS ─────────────────────────────────────────────────
# The pills keep 8px from the screen edge and 4px toward the windows (room
# for their shadow), so their margin flips with the bar's edge.
if [[ $POSITION == top ]]; then PILL_MARGIN="8px 0 4px 0"; else PILL_MARGIN="4px 0 8px 0"; fi
{
  # Panels (bar_css.theme_colors), the launcher and notifications read
  # these two lines too; keep their format.
  echo "@define-color look $LOOK;"
  echo "@define-color click $CLICK;"
  cat "$COLORS_FILE"
  grep -v '@import' "$WAYBAR_CSS_TEMPLATE"
  echo "#pill-ws, #pill-system, #pill-clock, #pill-media, #pill-controls, #pill-tray { margin: $PILL_MARGIN; }"
  # bar-menu.py and pomodoro-panel.py read the clock colour from this line.
  echo "#custom-pomodoro { color: $ACCENT; }"
  echo "#custom-notification { color: ${CONTROL_CELLS[3]}; }"
} > "$WAYBAR_CSS_RUNTIME"

# The launcher's colours (rofi/spotlight.rasi imports this). click-tint is
# the click colour at 28%, since rasi can't fade a variable.
echo "* { look: $LOOK; click: $CLICK; click-tint: ${CLICK}47; }" > "$ROFI_THEME_RUNTIME"

# Notifications in the same colours: the two definitions, then the style.
{
  echo "@define-color look $LOOK;"
  echo "@define-color click $CLICK;"
  cat "$SWAYNC_CSS_TEMPLATE"
} > "$SWAYNC_CSS_RUNTIME"

# The volume/brightness/mic popups too.
{
  echo "@define-color look $LOOK;"
  echo "@define-color click $CLICK;"
  cat "$OSD_CSS_TEMPLATE"
} > "$OSD_CSS_RUNTIME"

[[ -n ${BURN_IN_DRY:-} ]] && exit 0

# ── 5. Windows: outline the focused one in the click colour; SwayFX effects
swaymsg "client.focused $CLICK #161226 #ececf4 $CLICK $CLICK"
"$REPO/sway/scripts/fx.sh" "$POSITION"   # shadows fall away from the bar

# ── 6. Restart waybar ────────────────────────────────────────────────────
# custom/cava is a continuous self-looping module (cava-viz.sh piping cava);
# killing waybar alone orphans that whole child tree, so it has to be swept
# separately or it leaks one more pair of processes on every reload.
pkill -f cava-viz.sh
pkill -x cava
pkill -x waybar
waybar -c "$WAYBAR_RUNTIME" -s "$WAYBAR_CSS_RUNTIME" &

# ── 7. Notification daemon in this boot's colours ────────────────────────
"$REPO/sway/scripts/swaync-start.sh"

# ── 8. Volume/brightness/mic popups in this boot's colours ───────────────
"$REPO/sway/scripts/osd-start.sh" "$OSD_CSS_RUNTIME"
