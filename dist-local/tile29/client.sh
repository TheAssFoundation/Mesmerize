#!/bin/bash
# Client of nested-settings-test.sh for the tiling test (TILE29-1): sets the nested output size (W x H, scale 1),
# then starts three ordinary windows. Tiling is on when the nested session starts; the steps press Super+Y to turn
# it off first. Env from the harness: W H OUT.
O=$(cosmic-randr list --kdl 2>/dev/null | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1)
cosmic-randr mode "$O" "$W" "$H" --scale 1 > "$OUT/randr.log" 2>&1 || echo "mode not set" >> "$OUT/randr.log"
sleep 1
cosmic-term > "$OUT/term.log" 2>&1 &
sleep 2
missioncenter > "$OUT/mc.log" 2>&1 &
sleep 2
cosmic-files > "$OUT/files.log" 2>&1 &
wait
