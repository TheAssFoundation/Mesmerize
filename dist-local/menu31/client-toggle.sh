#!/bin/bash
# Toggle check for the menu (MENU31): start it, wait, start it again (as a second Super press); the first must close and the second exit.
O=$(cosmic-randr list --kdl 2>/dev/null | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1)
cosmic-randr mode "$O" "$W" "$H" --scale "${SC:-1}" > "$OUT/randr.log" 2>&1
sleep 1
M=/home/gamer/Documents/Mesmerize/packaging/mesmerize-menu/mesmerize-menu
python3 $M > "$OUT/menu1.log" 2>&1 &
P1=$!
sleep 6
echo "pidfile: $(cat $XDG_RUNTIME_DIR/mesmerize-menu.pid 2>/dev/null || echo none)  first=$P1" > "$OUT/toggle.txt"
timeout 20 python3 $M > "$OUT/menu2.log" 2>&1; echo "second press exit code: $?" >> "$OUT/toggle.txt"
sleep 3
if kill -0 $P1 2>/dev/null; then echo "first menu still running" >> "$OUT/toggle.txt"; kill $P1; else echo "first menu closed" >> "$OUT/toggle.txt"; fi
echo "pidfile after: $(cat $XDG_RUNTIME_DIR/mesmerize-menu.pid 2>/dev/null || echo none)" >> "$OUT/toggle.txt"
wait 2>/dev/null
