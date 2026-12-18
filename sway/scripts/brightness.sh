#!/bin/bash
# Steps the screen brightness and shows swayosd's popup with a sun for the
# new level, like the bar's brightness cell: hollow when dim (up to 32%),
# longer rays in the middle, solid when bright (66% and up; waybar's
# percent / 33). swayosd's own brightness popup has one fixed icon, so this
# sets the brightness itself (5% a step, never below 1%: 0% blanks the
# OLED) and shows swayosd's custom popup with icons/dotfiles-brightness-*.
# Used by the brightness keys (sway/config) and scrolling on the bar's cell.
# Usage: brightness.sh raise|lower
step=5
now=$(brightnessctl -m -c backlight | cut -d, -f4)
now=${now%\%}
[[ $now =~ ^[0-9]+$ ]] || exit 1
case ${1:-} in
    raise) new=$((now + step)) ;;
    lower) new=$((now - step)) ;;
    *) echo "usage: $0 raise|lower" >&2; exit 2 ;;
esac
(( new < 1 )) && new=1
(( new > 100 )) && new=100
brightnessctl -q -c backlight set "$new%"

sizes=(low medium high)
size=${sizes[$(( new / 33 > 2 ? 2 : new / 33 ))]}
printf -v progress '%d.%02d' $((new / 100)) $((new % 100))
exec swayosd-client --custom-icon "dotfiles-brightness-$size-symbolic" --custom-progress "$progress"
