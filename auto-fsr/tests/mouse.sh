# Where a game at 1920x1080 on a 4K screen sees the pointer: at half the screen's coordinates.
G=${CL%/*}/sdl-game; CP=$(sed -n 's/^compositor pid \([0-9]*\).*/\1/p' "$OUT/run.txt"); X=$(tr '\0' ' ' < /proc/$(pgrep -P $CP -x Xwayland | head -1)/cmdline | grep -o ' :[0-9]*' | tr -d ' ')
set_ games true
for d in wayland x11; do echo "$d"; DISPLAY=$X SDL_VIDEO_DRIVER=$d "$G" 1920 1080 9 > "$OUT/$d.log" & sleep 4; status
for at in "200 100" "1920 1080" "3800 2100"; do MZ_PRIVATE_BUS=1 "$EIPTR" $at 0.5 > /dev/null; sleep .3; echo "pointer at $at (+8): $(grep mouse "$OUT/$d.log" | tail -1)"; done; wait $!; done
