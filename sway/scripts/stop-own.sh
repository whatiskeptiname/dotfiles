#!/bin/bash
# Ends this session's programs of the given names, and no other session's:
# pkill alone would also end the bar of the hidden test session
# (tests/nested-shot.sh) or of a second login on every reload. A program
# belongs to the session whose XDG_RUNTIME_DIR it was started with.
# --with TEXT ends only those whose command line holds TEXT: idle.sh's
# swayidle, not the one the usage tracker runs.
# Usage: stop-own.sh [--with TEXT] NAME...   (as pgrep -x matches them; a
# script goes by its file name)
with=
[[ ${1:-} == --with ]] && { with=$2; shift 2; }
for name; do
    for p in $(pgrep -u "$UID" -x "$name"); do
        { tr '\0' '\n' < "/proc/$p/environ"; } 2>/dev/null \
            | grep -qxF "XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR" || continue
        [[ -z $with ]] || { tr '\0' ' ' < "/proc/$p/cmdline"; } 2>/dev/null | grep -qF -- "$with" || continue
        kill "$p" 2>/dev/null
    done
done
exit 0
