# Frame generation for films when things happen, for nested.sh: pause, seek, a helper that dies, the switch while it plays, the scale.
say() { echo "$*  $(status)"; }
ipc() { python3 - "$1" <<'P'
import socket,sys,os; s=socket.socket(socket.AF_UNIX); s.connect(os.environ["OUT"]+"/mpv.sock"); s.sendall((sys.argv[1]+"\n").encode()); s.recv(4096)
P
}
helper() { pgrep -P "$(sed -n 's/^compositor pid \([0-9]*\).*/\1/p' "$OUT/run.txt")" -f mesmerize-upscaler | head -1; }
set_ media "${MEDIA:-false}"; set_ games false; set_ frames false; set_ film_frames true; set_ apps '{}'
mpv --no-config --vo=dmabuf-wayland --hwdec=vaapi --fs --no-audio --loop --osd-level=0 --input-ipc-server=$OUT/mpv.sock --start=${START:-0} "$FILM" > "$OUT/mpv.log" 2>&1 & p=$!
sleep 5; say playing
ipc '{"command":["set_property","pause",true]}'; sleep 1; shot pause-1; sleep 1; shot pause-2; cmp -s "$OUT/pause-1.ppm" "$OUT/pause-2.ppm" && echo "paused: the picture stands still"
set_ film_frames false; sleep 2; shot pause-off; python3 - <<'P'
import os; o=os.environ["OUT"]; r=lambda n: open(f"{o}/{n}.ppm","rb").read()
a,b=r("pause-2")[20:],r("pause-off")[20:]; s=[abs(x-y) for x,y in zip(a[::997],b[::997])]; print(f"paused, made against the film's own picture: largest difference {max(s)} of 255, average {sum(s)/len(s):.2f}")
P
echo "switched off: helpers $(upscalers)"; set_ film_frames true; ipc '{"command":["set_property","pause",false]}'; sleep 3; say "on again, playing"
for s in 5 20 11; do ipc "{\"command\":[\"seek\",$s,\"absolute\"]}"; sleep .7; done; say "after seeking"
for s in ${SCALES:-2 1.4 1}; do cosmic-randr mode X11-0 ${OUT_W:-3840} ${OUT_H:-2160} --scale $s >/dev/null 2>&1; sleep 3; say "scale $s"; shot scale-$s; done
for i in 1 2 3 4 5 6; do set_ film_frames false; sleep .15; set_ film_frames true; sleep .3; done; sleep 2; say "switched twelve times quickly"
h=$(helper); kill -9 "$h"; sleep 3; say "helper killed, now $(helper | wc -l) running"
kill $p; wait $p; sleep 2; echo "closed: helpers $(upscalers)"
