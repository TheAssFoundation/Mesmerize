# the network graph with invented traffic (a sandbox has none): MW=... bench.sh OUT traffic.sh
python3 "$M/widgets/frontend/tests/stage.py" "$S/stage" & st=$!; sleep 1.5; . "$S/stage/env"
export MESMERIZE_WIDGETS_NATIVE=$MW LANG=en_US.UTF-8; mkdir -p "$XDG_CONFIG_HOME/mesmerize"
echo '{"version":1,"widgets":[{"id":"traffic-1","kind":"traffic","screen":0,"anchor":"top left","x":40,"y":40,"w":600,"h":320,"display":"","settings":{}}]}' > "$XDG_CONFIG_HOME/mesmerize/widgets.json"
python3 - <<P > "$OUT/watch.log" 2>&1 & w=$!
import sys,time,math; sys.path.insert(0,"$M/widgets/frontend")
from mesmerize_widgets import feeds,cli
real=feeds.read; t0=time.time()
def read(p,*a):
    if str(p)!='/proc/net/dev': return real(p,*a)
    t=time.time()-t0; d=int(4e7*(t-math.sin(t/2)*1.6)); u=int(4e6*(t+math.cos(t/3)*2)+1e7)
    return 'x\nx\n enp5s0: %d 0 0 0 0 0 0 0 %d 0 0 0 0 0 0 0\n'%(d,u)
ex=feeds.os.path.exists; feeds.os.path.exists=lambda p: str(p)=="/sys/class/net/enp5s0/device" or ex(p)
feeds.read=read; sys.exit(cli.main(['watch']))
P
sleep 45; ffmpeg -v error -y -f x11grab -video_size ${W}x$H -draw_mouse 0 -i :$XN -frames:v 1 -vf crop=700:420:0:0 "$OUT/traffic.png"; kill $w; wait $w; kill $st
