#!/bin/bash
# Sets up these dotfiles on Fedora, without questions, as often as you like:
# packages, the Rust programs, and links from ~/.config into this checkout
# (wherever it is). A file already in a link's place is moved to
# ~/.config/dotfiles-backup/<time>/ first, never deleted. Steps that need a
# person (a sudo password, logging in to sway) are listed at the end.
#
# Usage: ./install.sh [OPTIONS]
#   --check          change nothing; report what's missing (exit 1 if anything)
#   --dry-run        print what would change, change nothing
#   --no-packages    skip dnf, coprs and the font download
#   --no-build       skip building the Rust programs
#   --no-services    skip systemctl --user
#   --with LIST      optional parts, comma-separated:
#                      activitywatch  usage tracking (downloads aw-server-rust)
#                      atmos          the Atmos profile for the Headphones 3D output
#                                     (downloads HeSuVi, 27 MB; sound/atmos.sh)
#                      claude         Claude Code notification hooks
#                      battery-limit  80% charge limit (Lenovo; sudo)
#                      lid-ignore     closing the lid does nothing (sudo)
#                      swayfx         SwayFX instead of sway (sudo)
#                      tablet         open the tablet screen's port (sudo)
#   -h, --help
# Exit: 0 done, 1 failed (or --check found problems), 3 done except the
# steps listed under "Needs a person".
set -u
REPO=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
mode=install dry=0 packages=1 build=1 services=1
with=","
while (( $# )); do
    case $1 in
        --check) mode=check ;;
        --dry-run) dry=1 ;;
        --no-packages) packages=0 ;;
        --no-build) build=0 ;;
        --no-services) services=0 ;;
        --with) with+="${2:?--with needs a list},"; shift ;;
        --with=*) with+="${1#--with=}," ;;
        -h|--help) sed -n '2,/^set -u/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
        *) echo "install.sh: unknown option $1 (see --help)" >&2; exit 2 ;;
    esac
    shift
done
wants() { [[ $with == *",$1,"* ]]; }
for w in ${with//,/ }; do
    case $w in activitywatch|atmos|claude|battery-limit|lid-ignore|swayfx|tablet) ;;
        *) echo "install.sh: unknown optional part '$w' (see --help)" >&2; exit 2 ;; esac
done

changed=0 fine=0 failed=0 restart_pipewire=0
problems=() person=()
backup="$HOME/.config/dotfiles-backup/$(date +%Y%m%d-%H%M%S)"
say() { printf '%s\n' "$*"; }
run() {  # a command that changes something
    say "+ $*"
    (( dry )) && return 0
    "$@" || { say "  FAILED: $*"; failed=$((failed + 1)); return 1; }
}
problem() { problems+=("$1"); }
sudo_ok() { (( EUID == 0 )) || sudo -n true 2>/dev/null; }
as_root() { if (( EUID == 0 )); then run "$@"; else run sudo "$@"; fi; }
# A step that needs root: done if sudo works without a password, else
# left for a person.
root_step() {  # $1 description, rest: the command
    local what=$1; shift
    if sudo_ok; then as_root "$@"; else person+=("$what: sudo $*"); fi
}

# ── Links ────────────────────────────────────────────────────────────────
link() {  # SRC DEST: DEST becomes a link to SRC
    local src=$1 dest=$2
    if [[ -L $dest && $(readlink "$dest") == "$src" ]]; then
        fine=$((fine + 1)); return
    fi
    if [[ $mode == check ]]; then
        problem "${dest/#$HOME/\~} should link to ${src/#$REPO/REPO}"; return
    fi
    if [[ -e $dest || -L $dest ]]; then
        local saved="$backup/${dest#"$HOME"/}"
        run mkdir -p "$(dirname "$saved")" && run mv "$dest" "$saved"
    fi
    run mkdir -p "$(dirname "$dest")" && run ln -s "$src" "$dest" && changed=$((changed + 1))
}

# Links into this checkout whose file is gone (renamed or removed).
prune() {
    local dir l
    for dir in "$HOME/.config/sway" "$HOME/.config/waybar" "$HOME/.config/rofi" "$HOME/.config/swaync" \
               "$HOME/.config/cava" "$HOME/.config/pipewire" "$HOME/.config/activitywatch" "$HOME/.config/systemd/user" \
               "$HOME/.local/share/icons/hicolor/scalable/status" "$HOME/.claude/hooks"; do
        [[ -d $dir ]] || continue
        while IFS= read -r -d '' l; do
            [[ $(readlink "$l") == "$REPO"/* ]] || continue
            if [[ $mode == check ]]; then problem "${l/#$HOME/\~} links to a file that's gone"
            else run rm "$l" && changed=$((changed + 1)); fi
        done < <(find "$dir" -maxdepth 3 -xtype l -print0 2>/dev/null)
    done
}

# GPUs by PCI vendor: 10de NVIDIA, 1002 AMD, 8086 Intel.
gpu_vendor() { cat "/sys/class/drm/$1/device/vendor" 2>/dev/null; }
has_nvidia() { grep -qs 0x10de /sys/class/drm/card*/device/vendor; }
# sway/environment is for one layout: the other GPU as card1, NVIDIA as card0.
env_fits() { [[ $(gpu_vendor card0) == 0x10de && -n $(gpu_vendor card1) && $(gpu_vendor card1) != 0x10de ]]; }

make_links() {
    local f c=$HOME/.config
    link "$REPO/sway/config" "$c/sway/config"
    for f in "$REPO"/sway/scripts/*.sh; do link "$f" "$c/sway/scripts/$(basename "$f")"; done
    if env_fits; then
        link "$REPO/sway/environment" "$c/sway/environment"
    elif has_nvidia; then
        person+=("NVIDIA with another GPU, but not as card0/card1: set up ~/.config/sway/environment by hand (docs/multi-monitor.md)")
    fi
    for f in config.jsonc style.css colors scripts; do link "$REPO/waybar/$f" "$c/waybar/$f"; done
    link "$REPO/rofi/config.rasi" "$c/rofi/config.rasi"
    link "$REPO/rofi/spotlight.rasi" "$c/rofi/spotlight.rasi"
    link "$REPO/swaync/config.json" "$c/swaync/config.json"
    link /tmp/swaync-runtime.css "$c/swaync/style.css"   # built by burn-in.sh each start
    # AMD beside NVIDIA: the drop-in names AMD's Vulkan driver
    [[ $("$REPO/sway/scripts/vk-driver.sh") == */radeon_icd.* ]] && link "$REPO/swaync/systemd/no-nvidia.conf" "$c/systemd/user/swaync.service.d/no-nvidia.conf"
    link "$REPO/cava/config" "$c/cava/config"
    link "$REPO/starship/starship.toml" "$c/starship.toml"
    # PipeWire filters: speaker tuning, EW300 correction (they apply only to
    # their own device). PipeWire reads them when it starts.
    local before=$changed
    for f in "$REPO"/sound/pipewire/*.conf; do link "$f" "$c/pipewire/pipewire.conf.d/$(basename "$f")"; done
    (( changed > before )) && restart_pipewire=1
    for f in "$REPO"/icons/*.svg; do link "$f" "$HOME/.local/share/icons/hicolor/scalable/status/$(basename "$f")"; done
    if wants activitywatch; then
        link "$REPO/activitywatch/systemd/aw-server.service" "$c/systemd/user/aw-server.service"
        link "$REPO/activitywatch/systemd/aw-watcher-sway.service" "$c/systemd/user/aw-watcher-sway.service"
    fi
    wants claude && link "$REPO/claude/hooks/claude-notify.sh" "$HOME/.claude/hooks/claude-notify.sh"
    prune
}

starship_prompt() {
    local rc=$HOME/.bashrc
    if grep -qs 'starship init bash' "$rc"; then fine=$((fine + 1)); return; fi
    if [[ $mode == check ]]; then problem "~/.bashrc doesn't start starship"; return; fi
    say "+ add the starship prompt to ~/.bashrc"
    (( dry )) || printf '\n# starship prompt (dotfiles)\neval "$(starship init bash)"\n' >> "$rc"
    changed=$((changed + 1))
}

# ── Packages ─────────────────────────────────────────────────────────────
# name[:command]: present if the command exists, else if rpm knows the name.
PACKAGES=(sway:sway waybar:waybar swaylock:swaylock swayidle:swayidle rofi:rofi kitty:kitty thunar:thunar
    jq:jq libnotify:notify-send wireplumber:wpctl brightnessctl:brightnessctl pulseaudio-utils:pactl
    pavucontrol:pavucontrol grim:grim slurp:slurp swappy:swappy copyq:copyq network-manager-applet:nm-applet
    blueman:blueman-applet playerctl:playerctl pipewire-utils:pw-play sound-theme-freedesktop gtk4-layer-shell
    xdg-desktop-portal-wlr xdg-desktop-portal-gtk cava:cava wl-mirror:wl-mirror wayvnc:wayvnc android-tools:adb
    ImageMagick:magick pciutils:lspci curl:curl unzip:unzip fontconfig:fc-list
    pipewire-module-filter-chain-lv2 lsp-plugins-lv2 calf 7zip:7z
    rust:rustc cargo:cargo gtk4-devel gtk4-layer-shell-devel pulseaudio-libs-devel)
# copr:package:command
COPRS=(phynecs/swayosd:swayosd:swayosd-server erikreider/SwayNotificationCenter:SwayNotificationCenter:swaync
    atim/starship:starship:starship)
present() {  # name[:command]
    local name=${1%%:*} cmd=${1#*:}
    if [[ $cmd != "$1" ]]; then command -v "$cmd" >/dev/null 2>&1
    else rpm -q --whatprovides "$name" >/dev/null 2>&1; fi
}
font_present() { fc-list 2>/dev/null | grep -qi 'CaskaydiaCove'; }

install_packages() {
    local p missing=() coprs=() copr_pkgs=() c repo name cmd
    for p in "${PACKAGES[@]}"; do present "$p" && fine=$((fine + 1)) || missing+=("${p%%:*}"); done
    for c in "${COPRS[@]}"; do
        IFS=: read -r repo name cmd <<< "$c"
        command -v "$cmd" >/dev/null 2>&1 && fine=$((fine + 1)) || { coprs+=("$repo"); copr_pkgs+=("$name"); }
    done
    if [[ $mode == check ]]; then
        (( ${#missing[@]} + ${#copr_pkgs[@]} )) && problem "packages missing: ${missing[*]} ${copr_pkgs[*]}"
        font_present || problem "font missing: CaskaydiaCove Nerd Font"
        return
    fi
    for repo in "${coprs[@]}"; do root_step "enable copr $repo" dnf -y copr enable "$repo"; done
    if (( ${#missing[@]} + ${#copr_pkgs[@]} )); then
        root_step "install packages" dnf -y install "${missing[@]}" "${copr_pkgs[@]}" && changed=$((changed + 1))
    fi
    if ! font_present; then
        local dir=$HOME/.local/share/fonts/CaskaydiaCove
        run mkdir -p "$dir" &&
        run sh -c "curl -fsSL https://github.com/ryanoasis/nerd-fonts/releases/latest/download/CascadiaCode.tar.xz | tar -xJ -C '$dir'" &&
        run fc-cache -f "$dir" && changed=$((changed + 1))
    fi
}

# ── The Rust programs (desk, desk-ui) ────────────────────────────────────
build_rust() {
    local bin=$REPO/rust/target/release
    if [[ $mode == check ]]; then
        [[ -x $bin/desk && -x $bin/desk-ui ]] || { problem "the Rust programs aren't built (cargo build --release --manifest-path rust/Cargo.toml)"; return; }
        [[ -n $(find "$REPO/rust/src" "$REPO/rust/Cargo.toml" -newer "$bin/desk" -print -quit) ]] \
            && problem "the Rust programs are older than their source: build again"
        fine=$((fine + 1)); return
    fi
    if ! command -v cargo >/dev/null; then person+=("build the Rust programs once cargo is installed: ./install.sh again"); return; fi
    run cargo build --release --manifest-path "$REPO/rust/Cargo.toml" && changed=$((changed + 1))
}

# ── Optional parts ───────────────────────────────────────────────────────
optional_parts() {
    [[ $mode == check ]] && return
    if wants activitywatch; then
        local server=$HOME/.local/opt/activitywatch/aw-server-rust/aw-server-rust
        if [[ ! -x $server ]]; then
            local url
            url=$(curl -fsSL https://api.github.com/repos/ActivityWatch/activitywatch/releases/latest \
                  | jq -r '.assets[] | select(.name | test("linux-x86_64\\.zip$")) | .browser_download_url' | head -1)
            if [[ -n $url ]]; then
                run mkdir -p "$HOME/.local/opt" &&
                run sh -c "curl -fsSL -o /tmp/activitywatch.$$.zip '$url' && unzip -qo /tmp/activitywatch.$$.zip -d '$HOME/.local/opt' && rm /tmp/activitywatch.$$.zip"
            else
                person+=("download ActivityWatch's Linux zip into ~/.local/opt (docs/install.md, usage tracking)")
            fi
        fi
    fi
    if wants atmos; then
        local out
        if "$REPO/sound/atmos.sh" --check >/dev/null 2>&1; then fine=$((fine + 1))
        elif (( dry )); then say "+ sound/atmos.sh (download the Atmos profile, write the Headphones 3D config)"
        else
            say "+ sound/atmos.sh"
            if out=$("$REPO/sound/atmos.sh"); then changed=$((changed + 1)); [[ $out == *restart* ]] && restart_pipewire=1
            else say "  FAILED: sound/atmos.sh"; failed=$((failed + 1)); fi
        fi
    fi
    if wants claude; then
        local s=$HOME/.claude/settings.json
        if [[ -f $s ]] && jq -e --slurpfile ex "$REPO/claude/settings.example.json" 'contains($ex[0])' "$s" >/dev/null 2>&1; then
            fine=$((fine + 1))
        else
            say "+ merge claude/settings.example.json into ~/.claude/settings.json (old copy kept in the backup)"
            if (( ! dry )); then
                mkdir -p "$HOME/.claude" "$backup"
                [[ -f $s ]] && cp "$s" "$backup/claude-settings.json" || echo '{}' > "$s"
                jq -s '.[0] * .[1]' "$s" "$REPO/claude/settings.example.json" > "$s.new" && mv "$s.new" "$s"
            fi
            changed=$((changed + 1))
        fi
    fi
    if wants battery-limit; then
        cmp -s "$REPO/system/udev/99-battery-long-life.rules" /etc/udev/rules.d/99-battery-long-life.rules && fine=$((fine + 1)) || {
            root_step "80% charge limit" cp "$REPO/system/udev/99-battery-long-life.rules" /etc/udev/rules.d/ &&
            root_step "80% charge limit (apply)" sh -c 'udevadm control --reload && udevadm trigger -s power_supply -c change'; }
    fi
    if wants lid-ignore; then
        cmp -s "$REPO/system/logind/10-lid-ignore.conf" /etc/systemd/logind.conf.d/10-lid-ignore.conf && fine=$((fine + 1)) || {
            root_step "ignore the lid" sh -c "mkdir -p /etc/systemd/logind.conf.d && cp '$REPO/system/logind/10-lid-ignore.conf' /etc/systemd/logind.conf.d/" &&
            root_step "ignore the lid (apply)" systemctl kill -s HUP systemd-logind; }
    fi
    if wants swayfx; then
        rpm -q swayfx >/dev/null 2>&1 && fine=$((fine + 1)) || {
            root_step "SwayFX copr" dnf -y copr enable swayfx/swayfx &&
            root_step "SwayFX" dnf -y swap sway swayfx; }
    fi
    if wants tablet; then
        root_step "open the tablet screen's port" sh -c 'firewall-cmd --permanent --zone=public --add-port=5900/tcp && firewall-cmd --reload'
    fi
}

reload_services() {
    (( services )) || return 0
    [[ $mode == check ]] && return
    run systemctl --user daemon-reload
    wants activitywatch && run systemctl --user enable --now aw-server.service aw-watcher-sway.service
    return 0
}

# ── Run ──────────────────────────────────────────────────────────────────
say "dotfiles: $REPO ($mode$( (( dry )) && echo ", dry run"))"
if ! grep -qs '^ID=fedora' /etc/os-release; then
    say "Note: written for Fedora; on another system install the packages by hand (docs/install.md)."
    packages=0
fi
(( packages )) && install_packages
(( build )) && build_rust
make_links
starship_prompt
optional_parts
reload_services
if [[ $mode != check ]] && command -v dunst >/dev/null && pgrep -x dunst >/dev/null; then
    person+=("dunst is running and will fight swaync over notifications: stop it and remove it from autostart")
fi

say ""
if [[ $mode == check ]]; then
    if (( ${#problems[@]} )); then
        say "Problems (${#problems[@]}):"; printf '  - %s\n' "${problems[@]}"; exit 1
    fi
    say "OK: everything is in place ($fine checks)."; exit 0
fi
say "Changed: $changed  Already fine: $fine  Failed: $failed"
[[ -d $backup ]] && say "Files that were in the way: $backup"
if (( ${#person[@]} )); then
    say "Needs a person:"; printf '  - %s\n' "${person[@]}"
fi
(( restart_pipewire )) && say "Sound: PipeWire reads the new filters when it starts: log in again, or systemctl --user restart pipewire"
say "Next: log in to Sway (or press Mod+Shift+c if it's running), then ./install.sh --check"
(( failed )) && exit 1
(( ${#person[@]} )) && exit 3
exit 0
