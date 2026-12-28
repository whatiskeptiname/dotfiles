#!/bin/bash
# Window switcher ($mod+Tab), in the launcher's style (rofi/switcher.rasi
# over rofi/spotlight.rasi): every window, most recently used first, each
# with its app's icon, then its workspace as a badge (a filled circled
# number in this boot's click colour; before the title, so a long title
# can't push it out of view), the title, and the app's name dimmed. The previous window is preselected, so $mod+Tab then Enter flips
# back. Tab or the arrows move down the list, Shift+Tab up; typing filters;
# Enter or a click switches. With no windows it says so instead, and which
# key opens the launcher. ($mod+Tab again can't step through it: sway
# takes its own bindings before rofi sees the keys, and a second rofi
# just exits.)
#
#   window-switcher.sh          open it
#   window-switcher.sh --list   print the list (tests): id, icon, title
#                               (markup-escaped), app name, workspace,
#                               tab-separated
#   window-switcher.sh --rows   print the rows as rofi shows them (tests)
# SWAY_TREE=<file> reads the tree from a file instead of sway (tests);
# UI_THEME=<file> the colours instead of burn-in.sh's ~/.cache/ui-theme.rasi.
here=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)

tree() {
    if [ -n "${SWAY_TREE:-}" ]; then cat "$SWAY_TREE"; else swaymsg -t get_tree; fi
}

# Windows in sway's focus order: each container lists its children most
# recently focused first, so following those lists down the tree gives the
# windows most recently used first.
windows() {
    tree | jq -r '
        def mru($ws):
            (if .type == "workspace" then .name else $ws end) as $w
            | ((.nodes // []) + (.floating_nodes // [])) as $kids
            | if ($kids | length) == 0 then
                  (if .pid != null then
                       [[(.id | tostring), (.app_id // .window_properties.class // ""), (.name // ""), $w]]
                   else [] end)
              else
                  [(.focus // [])[] as $id | $kids[] | select(.id == $id) | mru($w)] | add // []
              end;
        mru("")[] | @tsv'
}

# An app's icon and name, tab-separated: from its .desktop file, matched by
# file name (app_id) or StartupWMClass (X11 class), following symlinks
# (flatpak exports its files as links); else the app id for both.
app_info() {
    local app=$1 dirs=() data d file icon name
    [ -z "$app" ] && { printf 'application-x-executable\t?\n'; return; }
    IFS=: read -ra data <<< "${XDG_DATA_HOME:-$HOME/.local/share}:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
    for d in "${data[@]}"; do [ -d "$d/applications" ] && dirs+=("$d/applications"); done
    file=
    if [ ${#dirs[@]} -gt 0 ]; then
        file=$(find -L "${dirs[@]}" -maxdepth 1 -iname "$app.desktop" -print -quit 2>/dev/null)
        [ -z "$file" ] && file=$(for d in "${dirs[@]}"; do grep -ilx "StartupWMClass=$app" "$d"/*.desktop 2>/dev/null; done | head -1)
    fi
    icon= name=
    if [ -n "$file" ]; then
        icon=$(sed -n 's/^Icon=//p' "$file" | head -1)
        name=$(sed -n 's/^Name=//p' "$file" | head -1)
    fi
    printf '%s\t%s\n' "${icon:-${app,,}}" "${name:-$app}"
}

# This boot's click colour (burn-in.sh writes it for the launcher).
click=$(sed -n 's/.*click: *\(#[0-9a-fA-F]\{6\}\);.*/\1/p' "${UI_THEME:-$HOME/.cache/ui-theme.rasi}" 2>/dev/null)
click=${click:-#c49cff}

# The workspace badge: workspaces 0-9 as a filled circled number (Material
# Design's numeric-N-circle, U+F0C9E + 2N); others by name, in bold.
badge() {
    if [[ $1 =~ ^[0-9]$ ]]; then
        printf '<span foreground="%s" size="large">%b</span>' "$click" "$(printf '\\U%08x' $((0xF0C9E + 2 * $1)))"
    else
        printf '<span foreground="%s" weight="bold">%s</span>' "$click" "$(escape "$1")"
    fi
}

# Quoted replacements: bash 5.2 reads a bare & in one as the matched text.
escape() { local s=${1//'&'/'&amp;'}; s=${s//'<'/'&lt;'}; printf '%s' "${s//'>'/'&gt;'}"; }

ids=() texts=() icons=() listing=()
while IFS=$'\t' read -r id app title ws; do
    IFS=$'\t' read -r icon name < <(app_info "$app")
    title=$(escape "$title")
    ids+=("$id")
    listing+=("$id"$'\t'"$icon"$'\t'"$title"$'\t'"$name"$'\t'"$ws")
    texts+=("$(badge "$ws")   $title  <span alpha=\"55%\">$(escape "$name")</span>")
    icons+=("$icon")
done < <(windows)

if [ "${1:-}" = --list ]; then
    printf '%s\n' "${listing[@]}"
    exit 0
fi
if [ "${1:-}" = --rows ]; then
    printf '%s\n' "${texts[@]}"
    exit 0
fi
# No windows: still open (rofi closes at once on an empty list), with one
# row that can't be picked saying so, set apart from a window's row: an
# icon over two centred lines, nothing highlighted, and no search field
# (no cursor: there's nothing to search). Rows end in
# '|' here (-sep), so the row's newline is its second line. Esc or a
# click outside closes it.
if [ ${#ids[@]} -eq 0 ]; then
    printf '%s\0icon\x1f%s\x1fnonselectable\x1ftrue|' \
        $'<span size="large">No apps are running</span>\n<span alpha="55%" size="small">Press Mod+d to open the launcher</span>' \
        preferences-system-windows-symbolic |
        rofi -dmenu -i -markup-rows -show-icons -no-custom -sep '|' -eh 2 \
            -theme "$here/../../rofi/switcher.rasi" -p "Windows" \
            -theme-str 'inputbar { children: [ icon-search, prompt ]; }
                listview { lines: 1; }
                element { orientation: vertical; padding: 24px 12px 20px; spacing: 10px; }
                element selected.normal { background-color: transparent; }
                element-icon { size: 48px; horizontal-align: 0.5; text-color: inherit; }
                element-icon selected.normal { background-color: transparent; }
                element-text { horizontal-align: 0.5; }' > /dev/null
    exit 0
fi

# rofi's per-row icon: text, NUL, "icon", 0x1f, name (bash strings can't
# hold the NUL, so printf adds it).
selected=$(for i in "${!texts[@]}"; do printf '%s\0icon\x1f%s\n' "${texts[$i]}" "${icons[$i]}"; done | rofi -dmenu -i -markup-rows -show-icons \
    -theme "$here/../../rofi/switcher.rasi" -p "Windows" -format i \
    -selected-row $(( ${#ids[@]} > 1 ? 1 : 0 )))
[ -z "$selected" ] && exit 0

swaymsg "[con_id=${ids[$selected]}] focus" > /dev/null
