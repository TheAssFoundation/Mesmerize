# Frame generation in the desktop: a film with FILM's few pictures a second, fullscreen, with and without it. For nested.sh, on the
# usual 60 Hz test screen: env FILM=30-fps.mp4 OUT_W=1920 OUT_H=1080 SECONDS_=36. Counts the pictures that differ from the one before.
set_ media false; set_ games false; set_ apps '{"mpv": true}'
for frames in false true; do
  set_ frames $frames
  mpv --no-config --vo=dmabuf-wayland --hwdec=vaapi --fs --no-audio --loop --osd-level=0 "$FILM" > "$OUT/mpv-$frames.log" 2>&1 & p=$!
  sleep 5; ffmpeg -v error -y -f x11grab -framerate 60 -video_size 1280x720 -i ":${XDISPLAY_NUM:-71}" -t 4 -c:v ffv1 "$OUT/$frames.mkv"; status
  kill $p; wait $p; sleep 1
  ffmpeg -v error -i "$OUT/$frames.mkv" -vf scale=320:180 -f framemd5 - | awk -F, '/^0/{print $6}' | uniq -c | awk -v f=$frames '{n+=$1} END{print "frame generation " f ": " NR " different of " n " pictures"}'
done
