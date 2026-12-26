set_ games true
"$CL" 1920 1080 150 lowres.game "$OUT/true.ppm" 14000 > "$OUT/client.log" 2>&1 &
sleep 10; status; shot fsr; echo "upscalers $(upscalers)"
set_ games false; sleep 1; shot plain; echo "off: upscalers $(upscalers)"; status; cat "$OUT/client.log"
