#!/bin/bash
# MENU33: a focused window, then the launcher started from a shell (like the owner's terminal test). Debug focus log on.
O=$(cosmic-randr list --kdl 2>/dev/null | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1)
cosmic-randr mode "$O" "$W" "$H" --scale "${SC:-1}" > "$OUT/randr.log" 2>&1 || echo "mode or scale not set" >> "$OUT/randr.log"
sleep 1
python3 /home/gamer/Documents/Mesmerize/dist-local/menu33/focus-window.py > "$OUT/term.log" 2>&1 &
sleep 4
MZ_MENU_DEBUG=1 python3 /home/gamer/Documents/Mesmerize/packaging/mesmerize-menu/mesmerize-menu > "$OUT/menu.log" 2>&1 &
sleep 8
echo "menu still running: $(kill -0 $! 2>/dev/null && echo yes || echo no)" > "$OUT/status.txt"
wait
