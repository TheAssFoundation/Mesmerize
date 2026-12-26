# The same 48 pictures of a film with and without Auto FSR, stepped one by one, as crops at the screen's own resolution. FILM=clip
cat > "$OUT/step.py" <<'P'
import json,os,socket,subprocess,sys,time
from PIL import Image
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1]); out=sys.argv[2]; n=int(sys.argv[3])
def cmd(*a): s.sendall((json.dumps({"command":a})+"\n").encode())
t=[]
for i in range(n):  # ten pictures at film speed before each one: after a pause of 400 ms FSR starts anew
    cmd("seek",0.5+i/24,"absolute","exact"); time.sleep(.45)
    for _ in range(10): cmd("frame-step"); time.sleep(.042)
    time.sleep(.1); a=time.time(); p=f"{out}-{i:03}"
    subprocess.run([os.environ["SHOT"],"/dev/shm/afsr-film.ppm"],stdout=subprocess.DEVNULL); t.append(time.time()-a)
    Image.open("/dev/shm/afsr-film.ppm").convert("RGB").crop((1440,810,2400,1350)).save(p+".png",compress_level=1)
print("seconds per shot",sum(t)/n)
P
set_ media true; mkdir -p "$OUT/f"
mpv --no-config --vo=dmabuf-wayland --hwdec=vaapi --fs --pause --no-audio --keep-open --input-ipc-server="$S/mpv" "$FILM" > "$OUT/mpv.log" 2>&1 & p=$!; sleep 4
python3 "$OUT/step.py" "$S/mpv" "$OUT/f/on" 36; status; set_ media false; sleep 1; python3 "$OUT/step.py" "$S/mpv" "$OUT/f/off" 36; status; kill $p; wait $p; rm -f /dev/shm/afsr-film.ppm
