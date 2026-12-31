# What glass over a moving film costs the compositor, for nested.sh: PANES="0 1 4" of SIZE pixels (as on the screen), ON="false true".
mkdir -p $C/net.mesmerize.Glass/v1; [ -z "${GLASS:-}" ] || cp "$GLASS"/* $C/net.mesmerize.Glass/v1/  # GLASS: a folder of glass settings to use
[ -z "${SCALE:-}" ] || cosmic-randr mode X11-0 $OUT_W $OUT_H --scale $SCALE; sleep 1
eww() { /usr/lib/mesmer-widgets/mesmer-engine "$@"; }      # the engine of Mesmer Widgets is eww
set_ media false; set_ games false; set_ frames false; set_ apps '{}'; comp=$(sed -n 's/^compositor pid \([0-9]*\).*/\1/p' $OUT/run.txt); E=$OUT/eww; mkdir -p $E
python3 - <<'P'
import os; e=os.environ; s=float(e.get("SCALE") or 1); w,h=(int(v) for v in e["SIZE"].split("x")); W,H=int(e["OUT_W"]),int(e["OUT_H"]); o=open(e["OUT"]+"/eww/eww.yuck","w")
cols=max(1,W//(w+20))
for i in range(12): x,y=20+(i%cols)*(w+20),60+(i//cols)*(h+20); o.write(f'(defwindow p{i} :monitor 0 :geometry (geometry :x "{int(x/s)}px" :y "{int(y/s)}px" :width "{int(w/s)}px" :height "{int(h/s)}px" :anchor "top left") :stacking "overlay" :exclusive false (box :class "pane" ""))\n')
open(e["OUT"]+"/eww/eww.scss","w").write("window{background:transparent}.pane{background-color:rgba(20,20,30,.15);border-radius:20px}")
P
eww --config $E daemon --no-daemonize > $OUT/eww.log 2>&1 & ew=$!; sleep 1
mpv --no-config --vo=dmabuf-wayland --hwdec=vaapi --fs --no-audio --loop --osd-level=0 "$FILM" > "$OUT/mpv.log" 2>&1 & p=$!; sleep 3
for on in ${ON:-false true}; do set_ film_frames $on; sleep 2; have=0
  for n in ${PANES:-0 1 4}; do while [ $have -lt $n ]; do eww --config $E open p$have; have=$((have+1)); done; while [ $have -gt $n ]; do have=$((have-1)); eww --config $E close p$have; done; sleep 2
    python3 - $comp "$n panes, frame generation $on" <<'P'
import os,sys,time
def eng(p):
    o={};seen=set()
    for f in os.listdir(f'/proc/{p}/fdinfo'):
        try: d=dict(l.split(':',1) for l in open(f'/proc/{p}/fdinfo/{f}').read().splitlines() if ':' in l)
        except OSError: continue
        i=d.get('drm-client-id')
        if not i or i in seen: continue
        seen.add(i)
        for k,v in d.items():
            if k.startswith('drm-engine-') and 'ns' in v: o[k[11:]]=o.get(k[11:],0)+int(v.split()[0])
    return o
def cpu(p): s=open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split(); return (int(s[11])+int(s[12]))/os.sysconf('SC_CLK_TCK')
p=sys.argv[1]; a,c,t=eng(p),cpu(p),time.time(); time.sleep(4); b,d,u=eng(p),cpu(p),time.time()
print(f"{sys.argv[2]}: card drawing {sum(b[k]-a.get(k,0) for k in b)/(u-t)/1e7:.1f} %, processor {100*(d-c)/(u-t):.0f} % of a thread")
P
    [ "$n" = "${PANES##* }" ] && shot glass-$on; done
  while [ $have -gt 0 ]; do have=$((have-1)); eww --config $E close p$have; done
done
kill $p $ew; wait $p $ew
