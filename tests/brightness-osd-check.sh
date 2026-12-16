#!/bin/bash
# Checks sway/scripts/brightness.sh (the brightness keys and scrolling on the
# bar's brightness cell): it steps the brightness 5% (never below 1%, 0%
# blanks the OLED; never above 100%), then shows swayosd's popup with a sun
# for the new level, the bar's three steps (hollow up to 32%, longer rays to
# 65%, solid above: waybar's percent / 33), and the level on its bar.
# brightnessctl and swayosd-client are stand-ins here, so the real screen's
# brightness is never touched.
# Usage: tests/brightness-osd-check.sh   → "ok brightness osd" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/brightness-osd.XXXXXX")
trap 'rm -rf "$out"' EXIT
mkdir "$out/bin"
cat > "$out/bin/brightnessctl" <<STUB
#!/bin/bash
# -m: device,class,raw,percent%,max (max 100, so raw = percent)
for a; do case \$a in set) set=1 ;; *%) [[ \${set:-} ]] && echo "\${a%\\%}" > "$out/level" ;; esac; done
[[ \${set:-} ]] || echo "amdgpu_bl1,backlight,\$(cat "$out/level"),\$(cat "$out/level")%,100"
STUB
cat > "$out/bin/swayosd-client" <<STUB
#!/bin/bash
printf '%s\n' "\$*" > "$out/osd"
STUB
chmod +x "$out/bin/"*

fail=0
step() {  # $1 start level, $2 raise|lower, $3 want level, $4 want icon, $5 want progress
    echo "$1" > "$out/level"; : > "$out/osd"
    PATH="$out/bin:$PATH" "$repo/sway/scripts/brightness.sh" "$2"
    local level osd; level=$(cat "$out/level"); osd=$(cat "$out/osd")
    [[ $level == "$3" ]] || { echo "FAIL: $1% $2 → $level% (want $3%)"; fail=1; return; }
    [[ $osd == *"--custom-icon dotfiles-brightness-$4-symbolic"* ]] \
        || { echo "FAIL: $1% $2: popup '$osd' (want the $4 sun)"; fail=1; }
    [[ $osd == *"--custom-progress $5"* ]] \
        || { echo "FAIL: $1% $2: popup '$osd' (want progress $5)"; fail=1; }
}
step 40 lower 35 medium 0.35
step 30 lower 25 low 0.25
step 30 raise 35 medium 0.35
step 3 lower 1 low 0.01
step 1 lower 1 low 0.01
step 62 raise 67 high 0.67
step 98 raise 100 high 1.00
for size in low medium high; do
    f="$repo/icons/dotfiles-brightness-$size-symbolic.svg"
    [[ -s $f ]] || { echo "FAIL: no $f"; fail=1; }
done
(( fail )) && exit 1
echo "ok brightness osd"
