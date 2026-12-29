# Frame generation for films in the desktop, for nested.sh: env FILM=... MEDIA=true (with FSR) SCALE=1.4 HERTZ=144 START=seconds SECONDS_=40
# COMP_RUST_LOG=warn,cosmic_comp::backend::render::auto_fsr=debug,auto_fsr_shown=debug. Then spacing.py OUT tells when each picture was
# shown; RECORD=144 records the screen, and pan.py makes a film that moves evenly and reads from the recording whether it still does.
set_ media "${MEDIA:-false}"; set_ games false; set_ frames false; set_ apps '{}'
[ -z "${SCALE:-}" ] || cosmic-randr mode X11-0 $OUT_W $OUT_H --scale $SCALE; sleep 1
for on in ${ONS:-false true}; do
  set_ film_frames $on; echo "== film frames $on"
  mpv --no-config --vo=dmabuf-wayland --hwdec=vaapi --fs --no-audio --loop --osd-level=0 --start=${START:-0} --input-ipc-server=$OUT/mpv.sock ${MPV_ARGS:-} "$FILM" > "$OUT/mpv-$on.log" 2>&1 & p=$!
  sleep 5; echo "MARK $on start $(date -u +%FT%T.%6N)"; sleep 6; echo "MARK $on end $(date -u +%FT%T.%6N)"; status
  [ -z "${RECORD:-}" ] || ffmpeg -v error -y -f x11grab -framerate "$RECORD" -video_size ${OUT_W:-3840}x${OUT_H:-2160} -i ":${XDISPLAY_NUM:-71}" -t 4 ${GRAB:-} -c:v ffv1 "$OUT/$on.mkv"
  for i in 1 2 3; do shot $on-$i; done
  kill $p; wait $p; sleep 1
done
echo "helpers left: $(upscalers)"
