#!/bin/bash
# Client of nested-settings-test.sh for the Mesmerize menu (MENU31). Env: W H (output size), SC (scale), OUT.
# Sets the nested output's mode and scale, then starts the launcher in the nested session. Private HOME: nothing of the owner's.
O=$(cosmic-randr list --kdl 2>/dev/null | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1)
cosmic-randr mode "$O" "$W" "$H" --scale "${SC:-1}" > "$OUT/randr.log" 2>&1 || echo "mode or scale not set" >> "$OUT/randr.log"
sleep 1
python3 /home/gamer/Documents/Mesmerize/packaging/mesmerize-menu/mesmerize-menu > "$OUT/menu.log" 2>&1 &
wait
