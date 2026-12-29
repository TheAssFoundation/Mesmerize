#!/bin/bash
# inside bench.sh (matrix.sh starts it): change.sh DAEMON VIDEO1 VIDEO2 SCALE FADE_MS
# one change of video on an invisible desktop: pictures during the fade, a film (FILM=1), pictures a second and the longest wait
D=$1; A=$2; B=$3; S=$4; L=$5; F=$XDG_CONFIG_HOME/cosmic/io.github.franz_net.CosmicExtAppletFlux/v5
mkdir -p $F; echo '"zoom"' >$F/fit_mode; echo true >$F/autostart; echo "\"$A\"" >$F/source_path; echo $L >$F/crossfade_ms; echo true > $F/crossfade; echo ${SPAN:-false} > $F/span_mode
O=$(cosmic-randr list --kdl 2>/dev/null | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1)
[ "$S" = 1 ] || cosmic-randr mode "$O" $W $H --scale $S || echo "scale not set"
sleep 1
export RUST_LOG=cosmic_ext_flux_daemon=debug GST_REGISTRY=/ram/f/reg
WAYLAND_DEBUG=1 $D > $OUT/daemon.log 2>&1 & P=$!
call(){ busctl --user call io.github.franz_net.CosmicExtFlux1 /io/github/franz_net/CosmicExtFlux io.github.franz_net.CosmicExtFlux1 "$@"; }
sleep 3
ticks(){ awk '{print $14+$15}' /proc/$P/stat; }
if [ -n "${FILM:-}" ]; then ffmpeg -v error -y -f x11grab -framerate 60 -video_size ${W}x$H -draw_mouse 0 -i :$XN -t 5 -c:v libx264 -preset ultrafast -crf 14 $OUT/film.mp4 & f=$!; sleep 1.5; fi
[ $L = 0 ] && gap=0.05 || gap=$(bc <<<"scale=3;$L/8000")
call SetSource s "$B"; grep -c '' $OUT/daemon.log > $OUT/line
if [ -n "${QUIET:-}" ]; then # no pictures: they slow the desktop down. Which threads work during the fade, in % of one processor thread
  sleep 0.3; for t in /proc/$P/task/*; do echo "${t##*/} $(awk '{print $14+$15}' $t/stat)"; done > $OUT/t0; n=$(wc -l < $OUT/t0); sleep $(bc <<<"scale=2;$L/1000-0.5")
  for t in /proc/$P/task/*; do echo "${t##*/} $(awk '{print $14+$15}' $t/stat 2>/dev/null) $(cat $t/comm 2>/dev/null)"; done > $OUT/t1
  echo "during the fade: $n threads; $(join $OUT/t0 $OUT/t1 | awk -v s=$(bc <<<"scale=2;$L/1000-0.5") '{u=($3-$2)/s; a+=u; if(u>0.9) x=x" "$4"="int(u)"%"} END{print int(a)"% in all:"x}')"
  i=9; else i=1; fi; while [ $i -le 8 ]; do $SHOT $OUT/fade$i.ppm >/dev/null 2>&1; [ $i -le 8 ] && sleep $gap; i=$((i+1)); done
echo "threads now $(ls /proc/$P/task | wc -l)"
[ -n "${FILM:-}" ] && wait $f; sleep 2; $SHOT $OUT/end.ppm > /dev/null 2>&1; a=$(ticks); sleep 4; b=$(ticks)
echo "after: $(bc <<<"scale=1;($b-$a)/4") % of a thread, threads $(ls /proc/$P/task | wc -l), $(call GetState)"
kill -0 $P && echo alive; kill $P
