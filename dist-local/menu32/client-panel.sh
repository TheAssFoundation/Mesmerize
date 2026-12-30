#!/bin/bash
# MENU32 client: nested session with the real panel, then the launcher open, then the test steps (clicks) run.
O=$(cosmic-randr list --kdl 2>/dev/null | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1)
cosmic-randr mode "$O" "$W" "$H" --scale "${SC:-1}" > "$OUT/randr.log" 2>&1 || echo "mode or scale not set" >> "$OUT/randr.log"
sleep 1
cosmic-panel > "$OUT/panel.log" 2>&1 &
sleep 4
python3 /home/gamer/Documents/Mesmerize/packaging/mesmerize-menu/mesmerize-menu > "$OUT/menu.log" 2>&1 &
wait
