#!/bin/bash
# Takes the screenshots in README.md and docs/features.md (images/*.png) in the
# hidden test session:
# the desktop with three terminals, and close-ups of the volume menu, the
# pomodoro panel, the window switcher, the notifications and Display
# settings. Nothing of the real desktop is in them: a scratch home, user
# "user", a stand-in player, sound devices and notifications, and a system
# summary without host, network or hardware names, its details pixelated.
# The bar's numbers (CPU, memory, battery, volume) are this machine's. Look
# at them before committing all the same.
# Usage: tests/readme-shots.sh [DIR]   (default: images/)
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
dir=$(realpath -m "${1:-$repo/images}")
w=$(mktemp -d "${TMPDIR:-/tmp}/readme-shots.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$w"' EXIT
cargo build -q --release --bins --examples --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
rel=$repo/rust/target/release
# The bar shuffles its cells: redo it until the volume cell comes first on
# the left, where the pointer goes to open its menu.
cat > "$w/volume-first.py" <<'PYTHON'
import re, sys
t = open(sys.argv[1]).read()
left = re.search(r'"modules-left": \[\s*"([^"]+)"', t).group(1)
first = re.search(rf'"{re.escape(left)}": \{{.*?"modules": \[\s*"([^"]+)"', t, re.S)
sys.exit(not (first and first.group(1) == "pulseaudio"))
PYTHON
for _ in {1..60}; do
    BURN_IN_POSITION=top "$here/dry-run.sh" "$w/dry" > /dev/null
    python3 "$w/volume-first.py" "$w/dry/waybar-runtime.jsonc" && break
done
cp "$w/dry/waybar-runtime.css" "$w/bar.css"
accent=$(grep -oP '^#custom-pomodoro \{ color: \K#[0-9a-fA-F]{6}' "$w/dry/waybar-runtime.css" | head -1)
# The bar shows the real volume; the menu's stand-in devices say the same.
vol=$(pactl get-sink-volume @DEFAULT_SINK@ | grep -oE '[0-9]+%' | head -1)

h=$w/home
mkdir -p "$h/.config"/{kitty,swaync,fastfetch} "$h/.local/share" "$h/.cache" "$w/bin" "$dir"
# Only the config: cava writes its shaders beside it.
mkdir "$h/.config/cava"; ln -s "$repo/cava/config" "$h/.config/cava/config"
ln -s "$repo/rofi" "$h/.config/rofi"
# starship shows the real account's name whatever $USER says.
sed 's/^\$username\\$/[ user ](bg:color_orange fg:color_fg0)\\/' "$repo/starship/starship.toml" > "$h/.config/starship.toml"
grep -q '^\[ user \]' "$h/.config/starship.toml" || { echo "FAIL: the prompt would show your user name"; exit 1; }
ln -s "$repo" "$h/dotfiles"
ln -s "$repo/swaync/config.json" "$h/.config/swaync/config.json"
ln -s "$w/dry/swaync-runtime.css" "$h/.config/swaync/style.css"
ln -s "$w/dry/ui-theme.rasi" "$h/.cache/ui-theme.rasi"
[ -d "$HOME/.local/share/fonts" ] && ln -s "$HOME/.local/share/fonts" "$h/.local/share/fonts"
[ -d "$HOME/.config/fontconfig" ] && ln -s "$HOME/.config/fontconfig" "$h/.config/fontconfig"
printf 'background_opacity 0.85\nfont_family CaskaydiaCove Nerd Font Mono\nfont_size 11\nupdate_check_interval 0\n' > "$h/.config/kitty/kitty.conf"
# The machine's details are placeholders, and pixelated in the pictures (see
# pixelate): nothing real is under the pixels to be worked out again.
hidden=("Kernel|Linux 0.0.0-000.x86_64" "Packages|0000 (rpm), 00 (flatpak)" "Memory|00.00 GiB / 00.00 GiB"
        "Swap|0.00 GiB / 0.00 GiB" "Disk (/)|000.00 GiB / 000.00 GiB" "Locale|xx_XX.UTF-8")
shown='"os", "shell", "wm", "terminal", "terminalfont"'
{
    echo "{\"logo\": {\"padding\": {\"right\": 3}}, \"modules\": [$shown"
    for m in "${hidden[@]}"; do printf ', {"type": "custom", "key": "%s", "format": "%s"}\n' "${m%%|*}" "${m#*|}"; done
    echo ', "break", "colors"]}'
} > "$h/.config/fastfetch/config.jsonc"
printf 'cd ~/dotfiles\neval "$(starship init bash)"\n[ -n "$SHOW" ] && { until [ -e "$XDG_RUNTIME_DIR/placed" ]; do sleep 0.1; done; eval "$SHOW"; }\n' > "$h/.bashrc"

cat > "$w/bin/pactl" <<SH
#!/bin/bash
vol=${vol:-40%}
SH
cat >> "$w/bin/pactl" <<'SH'
dev() { printf '{"name":"%s","description":"%s","mute":false,"properties":{},"ports":[],"active_port":null,"volume":{"mono":{"value_percent":"%s"}}}' "$@"; }
case "$*" in
  "-f json list sinks") echo "[$(dev speakers Speakers $vol),$(dev headphones "Bluetooth Headphones" 40%),$(dev hdmi "HDMI Monitor" 70%)]" ;;
  "-f json list sources") echo "[$(dev mic "Internal Microphone" 35%)]" ;;
  "get-default-sink") echo speakers ;;
  "get-default-source") echo mic ;;
  "-f json list sink-inputs") echo '[]' ;;
  subscribe) exec sleep 600 ;;
esac
SH
# Display settings' window, with a margin.
cat > "$w/bin/shot-displays" <<'SH'
#!/bin/bash
grim -g "$(swaymsg -t get_tree | jq -r '.. | objects | select(.app_id? == "dotfiles.Displays") | .rect
    | "\(.x - 20),\(.y - 20) \(.width + 40)x\(.height + 40)"')" "$1"
SH
# Closes the switcher: only this session's rofi.
cat > "$w/bin/close-rofi" <<'SH'
#!/bin/bash
for p in $(pgrep -x rofi); do
    tr '\0' '\n' < "/proc/$p/environ" | grep -qx "XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR" && kill "$p"
done
SH
chmod +x "$w/bin/"*

# Pixelates the hidden values in picture $1, whose left edge is $2 pixels
# into the screen, as far as pixel $3 of it (where a panel covers them).
# The values' places: 13x26 pixel characters, the first line at 553,93.
pixelate() {
    local m key row=5 x y n
    for m in "${hidden[@]}"; do
        key=${m%%|*}; m=${m#*|}
        x=$(( 553 + 13 * (${#key} + 2) - $2 )); y=$(( 93 + 26 * row++ )); n=$(( 13 * ${#m} ))
        (( x < 0 )) && { n=$((n + x)); x=0; }
        (( x + n > $3 )) && n=$(( $3 - x ))
        (( n > 0 )) || continue
        magick "$1" \( +clone -crop "${n}x26+$x+$y" +repage -scale "$(( (n + 12) / 13 ))x2!" -sample "${n}x26!" \) \
            -geometry "+$x+$y" -composite "$1.new.png" && mv "$1.new.png" "$1" || return 1
    done
}
term() { printf '%q ' env SHOW="$1" kitty --title "$2"; echo '> /dev/null 2>&1 &'; }
for_window() { echo "for _ in {1..80}; do swaymsg -t get_tree | grep -q '\"name\": \"$1\"' && break; sleep 0.1; done"; }
SHOT_WAIT=0.2 SHOT_SETUP="
    export HOME='$h' USER=user LOGNAME=user PATH='$w/bin':\$PATH GTK_THEME=Adwaita:dark SHELL=/bin/bash
    export WAYBAR_RUNTIME_CSS='$w/bar.css' WAYBAR_RUNTIME_CONFIG='$w/dry/waybar-runtime.jsonc' UI_THEME='$w/dry/ui-theme.rasi'
    export XDG_CONFIG_HOME='$h/.config' XDG_CACHE_HOME='$h/.cache' XDG_DATA_HOME='$h/.local/share' XDG_STATE_HOME='$h/.local/state'
    swaymsg 'output * bg $repo/wallpapers/pain.png fill'
    swaymsg 'client.focused ${accent:-#c49cff} #161226 #ececf4 ${accent:-#c49cff} ${accent:-#c49cff}'
    bash '$repo/sway/scripts/fx.sh' top
    '$here/vpointer.py' move 700 500 wait 120 > /dev/null 2>&1 &
    VK_DRIVER_FILES=/usr/share/vulkan/icd.d/radeon_icd.x86_64.json swaync > '$w/swaync.log' 2>&1 &
    '$rel/examples/fake-mpris' '' 'Demo Song' > /dev/null &
    '$rel/desk-ui' menu --daemon > '$w/menu.log' 2>&1 &
    '$rel/desk-ui' pomodoro --daemon > '$w/pomodoro.log' 2>&1 &
    waybar -c '$w/dry/waybar-runtime.jsonc' -s '$w/bar.css' > '$w/waybar.log' 2>&1 &
    swaymsg workspace 1; $(term '' notes) $(for_window notes)
    swaymsg workspace 2; $(term '' mail) $(for_window mail)
    swaymsg workspace 3; $(term 'clear; fastfetch' fetch) $(for_window fetch)
    $(term 'clear; tree -L 1 -C --dirsfirst -I TODO.md .' files) $(for_window files)
    swaymsg splitv; $(term 'clear; bat --paging=never --style=numbers -r 31:52 rust/src/watch.rs' code) $(for_window code)
    swaymsg '[title=fetch] focus'
    sleep 0.5; touch \$XDG_RUNTIME_DIR/placed   # sizes settled: print
    sleep 4; grim '$w/desktop.png'

    '$here/vpointer.py' move 53 20 > /dev/null 2>&1; '$rel/desk' menu out; sleep 1.5; grim -g '0,0 800x500' '$w/volume.png'; '$rel/desk' menu out; sleep 0.6
    '$repo/waybar/scripts/pomodoro.sh' toggle; '$repo/waybar/scripts/pomodoro.sh' panel; sleep 1.5; grim -g '453,0 800x500' '$w/pomodoro.png'
    '$repo/waybar/scripts/pomodoro.sh' panel; '$repo/waybar/scripts/pomodoro.sh' stop; sleep 0.6
    '$repo/sway/scripts/window-switcher.sh' > '$w/switcher.log' 2>&1 & sleep 2; grim -g '453,310 800x500' '$w/switcher.png'; close-rofi; sleep 0.5
    notify-send -a Battery -i battery-low-symbolic 'Battery low: 20%' 'Plug in soon.'
    notify-send -a Pomodoro 'Work session 1 done' 'Take a 5-minute break.'
    sleep 0.5; swaync-client -op; sleep 2; grim -g '906,0 800x500' '$w/notifications.png'; swaync-client -cp; sleep 1
    swaymsg create_output; sleep 1; swaymsg focus output HEADLESS-1; swaymsg workspace 5   # 4 is the new screen's
    '$rel/desk-ui' displays > '$w/displays.log' 2>&1 & sleep 4; shot-displays '$w/displays.png'
" "$here/nested-shot.sh" "$w/end.png" true > "$w/session.log" 2>&1
missing=0
pixelate "$w/desktop.png" 0 2560 && pixelate "$w/volume.png" 0 1200 && pixelate "$w/pomodoro.png" 680 360 \
    || { echo "FAIL: not pixelated"; exit 1; }
for s in desktop volume pomodoro switcher notifications displays; do
    [ -s "$w/$s.png" ] && cp "$w/$s.png" "$dir/$s.png" || { echo "FAIL: no $s"; missing=1; }
done
exit $missing
