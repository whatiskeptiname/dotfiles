#!/bin/bash
# Fixed-width numbers for bar cells, so a cell keeps its size as its value
# changes (9% → 10% → 100%). style.css turns on tabular figures (every
# digit the same width); fig_pad then fills unused digit places with a
# FIGURE SPACE (U+2007), a blank exactly one digit wide.
#   fig_pad VALUE WIDTH   e.g. fig_pad 9 3 → "  9" (figure spaces)
FIG=$' '
fig_pad() {
    local s=$1
    while (( ${#s} < $2 )); do s="$FIG$s"; done
    printf '%s' "$s"
}
