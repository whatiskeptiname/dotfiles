#!/bin/bash
# Checks the bar's menus each have a working level slider: volume (the
# output menu), mic level (the mic menu) and brightness. Each is opened the
# way a click on the bar opens it (desk menu out|in|light), then a virtual
# pointer (tests/vpointer.py) clicks a quarter of the way along its
# slider (away from where the knob starts: a click on the knob grabs it),
# which must set the level there; the mic starts muted, and turning
# it up must unmute it. Runs the real menu (desk-ui menu) in the hidden test
# session, with stand-in pactl and brightnessctl that only record what
# they're asked, so the real volume, mic and screen are never touched.
# Also checks each slider starts at the device's level (desk menu --list
# reads the levels the way the menu does).
# Usage: tests/menu-levels-check.sh   → "ok menu levels" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/menu-levels.XXXXXX")
trap '[[ -n ${KEEP:-} ]] || rm -rf "$out"' EXIT
cargo build -q --release --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
desk=$repo/rust/target/release/desk
BURN_IN_POSITION=top "$here/dry-run.sh" "$out/dry" > /dev/null
cp "$out/dry/waybar-runtime.css" "$out/bar.css"
mkdir "$out/bin"

# Speaker at 40%, mic at 55% and muted; set-* commands are only recorded.
cat > "$out/bin/pactl" <<PACTL
#!/bin/bash
case "\$*" in
  "-f json list sinks")
    echo '[{"name":"fake.sink","description":"Fake Speakers","mute":false,"properties":{},"ports":[],"active_port":null,"volume":{"front-left":{"value_percent":"40%"},"front-right":{"value_percent":"40%"}}}]' ;;
  "-f json list sources")
    echo '[{"name":"fake.mic","description":"Fake Mic","mute":true,"properties":{},"ports":[],"active_port":null,"volume":{"mono":{"value_percent":"55%"}}}]' ;;
  "get-default-sink") echo fake.sink ;;
  "get-default-source") echo fake.mic ;;
  "-f json list sink-inputs") echo '[]' ;;
  set-*) echo "\$*" >> "$out/log" ;;
esac
PACTL
cat > "$out/bin/brightnessctl" <<BRIGHT
#!/bin/bash
for a; do [[ \$a == set ]] && { echo "brightnessctl \$*" >> "$out/log"; exit 0; }; done
echo "amdgpu_bl1,backlight,80,80%,100"
BRIGHT
chmod +x "$out/bin/"*
env=(PATH="$out/bin:$PATH" WAYBAR_RUNTIME_CONFIG="$out/dry/waybar-runtime.jsonc" WAYBAR_RUNTIME_CSS="$out/bar.css")

fail=0
levels=$(env "${env[@]}" "$desk" menu --list)
for want in "light 80 %" "out level 40%" "in level 55%" "in muted"; do
    grep -qxF "$want" <<< "$levels" || { echo "FAIL: the menu would start without '$want': $levels"; fail=1; }
done

# The menu opens centred under the pointer (x 700): 320 wide, so its slider
# runs from about x 609 to 780, at y 105 (the bar is 46 high). A quarter
# along: x 652.
WAYBAR_RUNTIME_CSS="$out/bar.css" SHOT_WAIT=0.2 SHOT_SETUP="export ${env[*]}
    '$repo/rust/target/release/desk-ui' menu --daemon > '$out/menu.log' 2>&1 &
    '$here/vpointer.py' move 700 20 wait 30 > /dev/null 2>&1 &
    sleep 2
    for which in out in light; do
        '$desk' menu \$which; sleep 1
        '$here/vpointer.py' move 652 105 click wait 0.3 move 700 20 > /dev/null 2>&1
        sleep 0.5; '$desk' menu \$which; sleep 0.5   # close it again
    done
" "$here/nested-shot.sh" "$out/end.png" true > /dev/null 2>&1

# The level the click set, for each command (the last one sent).
level_of() { grep -E "$1" "$out/log" 2>/dev/null | tail -1 | grep -oE '[0-9]+%' | tr -d %; }
for c in "set-sink-volume @DEFAULT_SINK@" "set-source-volume @DEFAULT_SOURCE@" "brightnessctl -q -c backlight set"; do
    n=$(level_of "^$c ")
    if [[ -z $n ]] || (( n < 15 || n > 35 )); then
        echo "FAIL: clicking a quarter along didn't set '$c' to about 25% (got '${n:-nothing}')"; fail=1
    fi
done
grep -qxF "set-source-mute @DEFAULT_SOURCE@ 0" "$out/log" 2>/dev/null \
    || { echo "FAIL: turning the muted mic up didn't unmute it"; fail=1; }
(( fail )) && { echo "log: $(tr '\n' ';' < "$out/log" 2>/dev/null)"; tail -3 "$out/menu.log"; exit 1; }
echo "ok menu levels"
