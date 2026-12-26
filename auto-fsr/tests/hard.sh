set_ games true
U() { pgrep -P "$COMPPID" -f mesmerize-upscaler; }
COMPPID=$(sed -n 's/^compositor pid \([0-9]*\).*/\1/p' "$OUT/run.txt")
echo "1. pace"; "$CL" 1920 1080 1000000 lowres.game "" 9000 & sleep 8; status; wait $!
echo "2. gone after the window closes: $(sleep 1; U | wc -l) upscalers"; status
echo "3. the upscaler is killed twice"; "$CL" 1920 1080 1000000 lowres.game "" 12000 > /dev/null & c=$!; sleep 3; kill -9 $(U); sleep 1.5; echo "restarted: $(U | wc -l)"; status; kill -9 $(U); sleep 1.5; echo "not again: $(U | wc -l)"; status; shot after-kill; kill -0 "$COMPPID" && echo "desktop lives"; wait $c
echo "4. the upscaler hangs"; "$CL" 1920 1080 1000000 lowres.game "" 9000 & c=$!; sleep 2; p=$(U); kill -STOP $p; sleep 1; kill -0 "$COMPPID" && echo "desktop lives"; set_ games false; sleep 4; echo "after switching off: $(U | wc -l)"; set_ games true; wait $c
echo "5. native"; "$CL" 3840 2160 20 lowres.game "" 3000 >/dev/null; status; echo "upscalers $(U | wc -l)"
echo "6. media switch only"; set_ games false; set_ media true; "$CL" 1920 1080 100 lowres.game "" 2500 > /dev/null; "$CL" 1920 1080 1000 mpv "" 3000 > /dev/null & sleep 2.5; echo "mpv: $(U | wc -l)"; status; wait $!
echo "7. never for this one"; set_ games true; set_ apps '{"lowres.game": false}'; "$CL" 1920 1080 1000 lowres.game "" 2500 > /dev/null & sleep 2; echo "$(U | wc -l)"; wait $!; set_ apps '{}'
echo "8. 1440p, 720p, 21:9 inside"; for s in "2560 1440" "1280 720" "1720 720"; do "$CL" $s 1000 lowres.game "" 3500 > /dev/null & sleep 3; status; wait $!; done
echo "9. two at once, one hidden"; "$CL" 1920 1080 1000000 a.game "" 12000 >/dev/null & a=$!; sleep 2; "$CL" 1920 1080 1000000 b.game "" 9500 >/dev/null & b=$!; sleep 2; echo "both: $(U | wc -l)"; sleep 6; echo "after 6 s: $(U | wc -l)"; wait $a $b
