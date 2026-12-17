#!/bin/bash
# Ends this session's programs of the given names, and no other session's:
# pkill alone would also end the bar of the hidden test session
# (tests/nested-shot.sh) or of a second login on every reload. A program
# belongs to the session whose XDG_RUNTIME_DIR it was started with.
# Usage: stop-own.sh NAME...   (as pgrep -x matches them; a script goes by
# its file name)
for name; do
    for p in $(pgrep -u "$UID" -x "$name"); do
        { tr '\0' '\n' < "/proc/$p/environ"; } 2>/dev/null \
            | grep -qxF "XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR" && kill "$p" 2>/dev/null
    done
done
exit 0
