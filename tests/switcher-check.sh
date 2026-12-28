#!/bin/bash
# Checks the Mod+Tab switcher's list (window-switcher.sh --list) from a fake
# sway tree: windows most recently used first (sway's focus order, across
# workspaces and floating windows), each with its app's icon (from the
# app's .desktop file: by file name or StartupWMClass, symlinks too),
# title, app name (the file's Name) and workspace.
# Usage: tests/switcher-check.sh   → "ok switcher" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
d=$(mktemp -d "${TMPDIR:-/tmp}/switcher-check.XXXXXX")
trap 'rm -rf "$d"' EXIT
mkdir -p "$d/data/applications"
# Foo's entry is a symlink, as flatpak exports them.
mkdir -p "$d/flatpak"
printf '[Desktop Entry]\nName=Foo App\nIcon=foo-icon\nStartupWMClass=FooApp\n' > "$d/flatpak/org.example.Foo.desktop"
ln -s "$d/flatpak/org.example.Foo.desktop" "$d/data/applications/org.example.Foo.desktop"
printf '[Desktop Entry]\nName=Bar\nIcon=bar-icon\n' > "$d/data/applications/bar.desktop"
# Workspace 1 (focused last) holds "bar" (most recent) and a floating "FooApp";
# workspace 2 holds "baz" (no desktop file: the app id stands in).
cat > "$d/tree.json" <<'JSON'
{"id":1,"type":"root","focus":[10],"nodes":[
 {"id":10,"type":"output","name":"eDP-1","focus":[21,22],"nodes":[
   {"id":21,"type":"workspace","name":"1","focus":[101,102],"nodes":[
      {"id":101,"type":"con","pid":5,"app_id":"bar","name":"Bar & <b>window</b>","nodes":[],"floating_nodes":[],"focus":[]}],
    "floating_nodes":[
      {"id":102,"type":"floating_con","pid":6,"app_id":null,"window_properties":{"class":"FooApp"},"name":"Foo window","nodes":[],"floating_nodes":[],"focus":[]}]},
   {"id":22,"type":"workspace","name":"2","focus":[103],"nodes":[
      {"id":103,"type":"con","pid":7,"app_id":"baz","name":"Baz window","nodes":[],"floating_nodes":[],"focus":[]}],
    "floating_nodes":[]}],
  "floating_nodes":[]}],
 "floating_nodes":[]}
JSON
out=$(SWAY_TREE="$d/tree.json" XDG_DATA_HOME="$d/none" XDG_DATA_DIRS="$d/data" \
      "$repo/sway/scripts/window-switcher.sh" --list)
want=$(printf '%s\n' \
  $'101\tbar-icon\tBar &amp; &lt;b&gt;window&lt;/b&gt;\tBar\t1' \
  $'102\tfoo-icon\tFoo window\tFoo App\t1' \
  $'103\tbaz\tBaz window\tbaz\t2')
if [ "$out" != "$want" ]; then
    echo "FAIL: window list"; echo "--- got:"; printf '%s\n' "$out"; echo "--- want:"; printf '%s\n' "$want"
    exit 1
fi
# What rofi shows: the workspace first, as a badge (a filled circled
# number in this boot's click colour, from the launcher's theme file; a
# name or a number past 9 in bold), then the title, the app's name dimmed.
echo '* { look: #111111; click: #abcdef; click-tint: #abcdef47; }' > "$d/ui-theme.rasi"
cp "$d/tree.json" "$d/tree12.json"
sed -i 's/"name":"2","focus":\[103\]/"name":"12","focus":[103]/' "$d/tree12.json"
rows=$(SWAY_TREE="$d/tree12.json" UI_THEME="$d/ui-theme.rasi" XDG_DATA_HOME="$d/none" XDG_DATA_DIRS="$d/data" \
       "$repo/sway/scripts/window-switcher.sh" --rows)
want_rows=$(printf '%s\n' \
  '<span foreground="#abcdef" size="large">󰲠</span>   Bar &amp; &lt;b&gt;window&lt;/b&gt;  <span alpha="55%">Bar</span>' \
  '<span foreground="#abcdef" size="large">󰲠</span>   Foo window  <span alpha="55%">Foo App</span>' \
  '<span foreground="#abcdef" weight="bold">12</span>   Baz window  <span alpha="55%">baz</span>')
if [ "$rows" != "$want_rows" ]; then
    echo "FAIL: rows"; echo "--- got:"; printf '%s\n' "$rows"; echo "--- want:"; printf '%s\n' "$want_rows"; exit 1
fi
# No windows: the switcher still opens (rofi closes at once on an empty
# list), with one row that can't be picked saying so and which key opens
# the launcher, set apart from a window's row: two centred lines, an
# icon above them, nothing highlighted, no search field (nothing to search).
# Enter switches to nothing.
mkdir -p "$d/bin"
printf '#!/bin/bash\nprintf "%%s\\n" "$@" > "%s/rofi.args"\ncat > "%s/rofi.rows"\necho "$ROFI_TYPED"\n' "$d" "$d" > "$d/bin/rofi"
printf '#!/bin/bash\necho "$*" >> "%s/swaymsg.log"\n' "$d" > "$d/bin/swaymsg"
chmod +x "$d/bin/"*
echo '{"id":1,"type":"root","focus":[10],"nodes":[{"id":10,"type":"output","name":"eDP-1","focus":[21],"nodes":[{"id":21,"type":"workspace","name":"1","focus":[],"nodes":[],"floating_nodes":[]}],"floating_nodes":[]}],"floating_nodes":[]}' > "$d/empty.json"
ROFI_TYPED=-1 PATH="$d/bin:$PATH" SWAY_TREE="$d/empty.json" "$repo/sway/scripts/window-switcher.sh"; code=$?
args=$(cat "$d/rofi.args" 2>/dev/null)
[ -n "$args" ] || { echo "FAIL: with no windows, the switcher didn't open (exit $code)"; exit 1; }
[ $code -eq 0 ] || { echo "FAIL: with no windows, the switcher exits $code"; exit 1; }
rows=$(tr '\0\037\n' '|^~' < "$d/rofi.rows" 2>/dev/null)
sep=$(grep -A1 -x -- '-sep' <<< "$args" | tail -1)
[ -n "$sep" ] && [ "$(tr -cd "$sep" < "$d/rofi.rows" | wc -c)" -le 1 ] ||
    { echo "FAIL: with no windows, not exactly one row (rows split by -sep): $rows | $args"; exit 1; }
grep -qx -- '-eh' <<< "$args" && [ "$(grep -A1 -x -- '-eh' <<< "$args" | tail -1)" = 2 ] ||
    { echo "FAIL: the row isn't two lines high (-eh 2): $args"; exit 1; }
grep -q -E 'No apps are running[^~]*~[^~]*Mod\+d' <<< "$rows" || { echo "FAIL: the hint isn't on a line of its own: $rows"; exit 1; }
theme=$args  # (its -theme-str spans lines)
for want in 'inputbar { children: [ icon-search, prompt ]; }' 'horizontal-align: 0.5' 'orientation: vertical' 'selected.normal { background-color: transparent'; do
    grep -q -F "$want" <<< "$theme" || { echo "FAIL: the empty row's look lacks '$want': $theme"; exit 1; }
done
grep -q 'No apps are running' <<< "$rows" || { echo "FAIL: no 'No apps are running' row: $rows"; exit 1; }
grep -q 'Mod+d' <<< "$rows" || { echo "FAIL: the row doesn't say Mod+d opens the launcher: $rows"; exit 1; }
grep -q -F '^nonselectable^true' <<< "$rows" || { echo "FAIL: the row can be picked: $rows"; exit 1; }
grep -qx -- '-no-custom' <<< "$args" || { echo "FAIL: typed text would be taken as a choice: $args"; exit 1; }
[ -e "$d/swaymsg.log" ] && { echo "FAIL: with no windows, Enter focused something: $(cat "$d/swaymsg.log")"; exit 1; }
echo "ok switcher"
