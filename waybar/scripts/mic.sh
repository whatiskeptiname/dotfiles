#!/usr/bin/env bash
# Mic cell (custom/mic): always a mic icon (crossed out while muted), with a
# small badge at its lower right for the device it comes from:
#   laptop     the laptop's built-in mic          󰌢
#   headset    headset / earphone mic (wired)     󰋎
#   bluetooth  Bluetooth headset                  󰂯
#   webcam     a camera's mic                     󰖠
#   usb        a separate USB mic                 󰕓
#   share      your mic + apps shared into calls  󱒃  (share-audio.sh)
# The volume cell uses full-size device icons, so the two never look alike.
#
# Waybar's pulseaudio module can't vary the mic icon, hence this script. It
# runs for as long as waybar does, printing a line at start and whenever a
# mic or the default mic changes (pactl subscribe), so it costs nothing
# while idle.

# Mics that don't say what they are (most report just "Mic"), by exact
# source name (pactl get-default-source) → kind (one of the badges above).
declare -A KIND=(
    # SIMGOT EW300 DSP: USB DAC cable for IEMs with an inline mic
    [alsa_input.usb-LE_XIAN_SIMGOT_EW300_DSP_2024-07-03-0000-0000-0000-00.mono-fallback]=headset
    # Your mic plus the apps shared into calls (share-audio.sh)
    [share_mic]=share
)

overrides=$(for k in "${!KIND[@]}"; do printf '%s\t%s\n' "$k" "${KIND[$k]}"; done |
    jq -Rn '[inputs | split("\t") | {(.[0]): .[1]}] | add // {}')

emit() {
    local def json
    def=$(pactl get-default-source 2>/dev/null)
    json=$(pactl -f json list sources 2>/dev/null | jq -c --arg n "$def" --arg click "${BAR_MIC:-${BAR_CLICK:-#c49cff}}" --argjson kinds "$overrides" '
        def badges: {
            laptop: "󰌢", headset: "󰋎", bluetooth: "󰂯",
            webcam: "󰖠", usb: "󰕓", share: "󱒃"
        };
        # Mic glyph plus the badge: smaller and lowered, like a subscript.
        def cell($muted; $badge):
            (if $muted then "󰍭" else "󰍬" end)
            + "<span font_size=\"60%\" rise=\"-4pt\">" + $badge + "</span>";
        (map(select(.name == $n)) | first) as $s
        | if $s == null then
            { text: "󰍭", class: "muted", tooltip: "No microphone" }
          else
            ($s.properties["device.bus"] // "") as $bus
            | ($s.properties["device.form_factor"] // "") as $ff
            | ($s.active_port // "") as $port
            | ( $kinds[$s.name]
                // if $bus == "bluetooth" or ($s.name | startswith("bluez")) then "bluetooth"
                   elif $ff | test("^(headset|hands-free|headphone)$") then "headset"
                   elif $ff == "webcam" or ($s.description | test("webcam|camera"; "i")) then "webcam"
                   elif $port | test("headset|headphone") then "headset"
                   elif $ff == "internal" or ($port | test("internal")) then "laptop"
                   elif $bus == "usb" then "usb"
                   # The combo jack: a mic there is almost always a headset.
                   elif $port == "analog-input-mic" then "headset"
                   else "laptop" end ) as $kind
            | ($s.volume | to_entries[0].value.value_percent // "?") as $vol
            # Like the volume cell: the level after the icon, greyed out
            # (style.css) when muted or at 0%.
            # The icon in the bar colour for things you click (from burn-in.sh).
            # The level stays while muted (greyed, like the volume cell), padded
            # to a fixed width (see fig.sh); the icon font gives every glyph
            # the same width. So muting leaves the cell its size.
            | { text: ("<span color=\"\($click)\" font_family=\"CaskaydiaCove Nerd Font\">" + cell($s.mute; badges[$kind]) + "</span>"
                       + " " + ("\u2007" * (4 - ($vol | length))) + $vol),
                alt: $kind,
                class: (if $s.mute then "muted" elif $vol == "0%" then "zero" else $kind end),
                tooltip: "\($s.description | gsub("&"; "&amp;") | gsub("<"; "&lt;"))\n\(if $s.mute then "Muted (\($vol))" else "Mic: \($vol)" end)\nClick: pick mic · Right-click: mute · Scroll: level" }
          end')
    # Written by this shell itself: once waybar is gone (it was restarted),
    # the write fails with SIGPIPE and the script ends instead of lingering.
    [ -n "$json" ] && printf '%s\n' "$json"
}

# A mute toggle or device switch fires a burst of events: drain the burst,
# then print once. Restart if pipewire restarts. (The loop reads from a
# process substitution, not a pipe, so emit runs in this shell; see emit.)
# pactl ignores a closed pipe, so take it down with us.
sub=
trap '[ -n "$sub" ] && kill "$sub" 2>/dev/null; exit 0' PIPE TERM INT
while :; do
    emit
    while read -r line; do
        sub=$!
        case $line in *" on source "*|*" on server "*) ;; *) continue ;; esac
        # Short enough that each scroll step still shows, as the volume cell's does.
        while read -r -t 0.03 _; do :; done
        emit
    done < <(exec pactl subscribe 2>/dev/null)
    sleep 1
done
