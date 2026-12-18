#!/bin/bash
# Checks the music cell keeps one width whatever the title: short, long,
# empty, accented, CJK, Devanagari, emoji. Each title is played by a
# stand-in player (rust/examples/fake-mpris.rs) to the real cell (desk
# media now) in the hidden test session, with the bar's real stylesheet, and a green
# marker cell right after it. If the music cell changes width, the marker
# moves.
# Usage: tests/media-width-check.sh   → "ok media width" or FAIL
set -u
here=$(cd "$(dirname "$0")" && pwd)
repo=$(dirname "$here")
out=$(mktemp -d "${TMPDIR:-/tmp}/media-width.XXXXXX")
trap 'rm -rf "$out"' EXIT

BURN_IN_POSITION=top "$here/dry-run.sh" "$out/dry" > /dev/null
cargo build -q --release --examples --manifest-path "$repo/rust/Cargo.toml" || { echo "FAIL: build"; exit 1; }
fake=$repo/rust/target/release/examples/fake-mpris
# The music cell exactly as the bar configures it, plus a marker after it.
uv run --quiet --with json5 python - "$out/dry/waybar-runtime.jsonc" "$out/bar.json" <<'EOF'
import json, json5, sys
src, dst = sys.argv[1:]
cfg = json5.load(open(src))
cell = dict(cfg["custom/mpris-now"])
bar = {k: cfg[k] for k in ("layer", "position", "height", "spacing", "margin-left", "margin-right")}
bar.update({
    "modules-left": ["group/pill-media"],
    "group/pill-media": {"orientation": "horizontal", "modules": ["custom/mpris-now", "custom/marker"]},
    "custom/mpris-now": cell,
    "custom/marker": {"exec": "echo \"<span color='#00ff00'>████</span>\"", "interval": "once"},
})
json.dump(bar, open(dst, "w"))
EOF

titles=(
    "A - B"
    "Artist - A much longer song title that scrolls"
    " - "
    "Beyoncé - Déjà Vu"
    "米津玄師 - Lemon"
    "नेपाली गीत - मन"
    "🔥 Fire - Song 🎵"
    "WWWWWWWWWWWW"
    "iiiiiiiiiiii"
    "It’s “Quoted” – Mix"
    "Tom & Jerry <Live>"
)
xs=()
for i in "${!titles[@]}"; do
    # The player gets artist and title apart: "A - B" is artist A, title B;
    # one without " - " has no artist.
    artist=; title=${titles[$i]}
    if [[ $title == *" - "* ]]; then artist=${title%% - *}; title=${title#* - }; fi
    # A bar not drawn yet (it happens, at 4 s) has no marker: one more try, longer.
    for wait in 4 8; do
        SHOT_SETUP="$(printf '%q %q %q &' "$fake" "$artist" "$title")" SHOT_WAIT=$wait "$here/nested-shot.sh" "$out/$i.png" waybar -c "$out/bar.json" -s "$out/dry/waybar-runtime.css" > /dev/null 2>&1
        # x of the marker's first pure-green pixel (-1: none)
        x=$(magick "$out/$i.png" -crop 1280x70+0+0 +repage -fill black +opaque '#00ff00' -trim -format '%X' info: 2>/dev/null)
        [[ -n $x && $x != -1 ]] && break
    done
    xs+=("${x:-none}")
done
first=${xs[0]}
bad=0
for i in "${!titles[@]}"; do
    if [ "${xs[$i]}" = none ] || [ "${xs[$i]}" != "$first" ]; then
        echo "FAIL: '${titles[$i]}' puts the next cell at ${xs[$i]} (first title: $first)"
        bad=1
    fi
done
(( bad )) && exit 1
echo "ok media width (${#titles[@]} titles, next cell at $first)"
