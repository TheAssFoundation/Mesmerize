export LOOP=24
for on in false true; do set_ games $on; echo "Auto FSR $on"; "$CL" 1920 1080 1000000 lowres.game "" 9000 & sleep 6; for i in 1 2 3 4; do timeout 1 cat /sys/class/drm/card*/device/gpu_busy_percent; sleep .5; done | tr '\n' ' '; status; wait $!; done
echo hang; "$CL" 1920 1080 1000000 lowres.game "" 6000 > /dev/null & sleep 2.5; kill -STOP $(pgrep -P $(sed -n 's/^compositor pid \([0-9]*\).*/\1/p' "$OUT/run.txt") -f mesmerize-upscaler); sleep 2; status; shot hang; wait $!
