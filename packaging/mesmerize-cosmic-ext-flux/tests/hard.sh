#!/bin/bash
# inside bench.sh: hard.sh DAEMON VIDEO1 VIDEO2 : changes in quick order, pause in the middle of a fade, a broken file, a GIF, the fade off, stop; what stays behind
D=$1; A=$2; B=$3; F=$XDG_CONFIG_HOME/cosmic/io.github.franz_net.CosmicExtAppletFlux/v5
mkdir -p $F; echo '"zoom"' >$F/fit_mode; echo true >$F/autostart; echo "\"$A\"" >$F/source_path; echo 1000 >$F/crossfade_ms; echo true > $F/crossfade
export GST_REGISTRY=/ram/f/reg; $D > $OUT/daemon.log 2>&1 & P=$!; sleep 3
call(){ busctl --user call io.github.franz_net.CosmicExtFlux1 /io/github/franz_net/CosmicExtFlux io.github.franz_net.CosmicExtFlux1 "$@"; }
prop(){ busctl --user get-property io.github.franz_net.CosmicExtFlux1 /io/github/franz_net/CosmicExtFlux io.github.franz_net.CosmicExtFlux1 $1; }
see(){ kill -0 $P || echo DEAD; echo "$1: $(ls /proc/$P/task | wc -l) threads, $(ls /proc/$P/fd | wc -l) files, $(awk '/VmRSS/{print int($2/1024)}' /proc/$P/status) MB, $(call GetState)"; }
S(){ $SHOT $OUT/$1.ppm >/dev/null 2>&1; }
see start; echo "length: $(prop Crossfade)"
for r in 1 2 3; do for i in $(seq 40); do call SetSource s $([ $((i%2)) = 1 ] && echo $B || echo $A); sleep 0.$((RANDOM%9))$((RANDOM%9)); done; sleep 4; see "after $((r*40)) quick changes"; done
call SetSource s $B; sleep 0.7; call Pause; sleep 0.3; S p1; sleep 1.5; S p2; cmp $OUT/p1.ppm $OUT/p2.ppm && echo "pause in a fade: stands still"; call Play; sleep 2; S p3; see "played on"
echo nonsense > $OUT/broken.mp4; call SetSource s $OUT/broken.mp4; sleep 1.5; S b1; sleep 0.4; S b2; cmp -s $OUT/b1.ppm $OUT/b2.ppm || echo "a broken file: the old video plays on"; see "broken"; prop Source
ffmpeg -v error -y -f lavfi -i testsrc=s=500x300:r=10:d=2 $OUT/t.gif; call SetSource s $OUT/t.gif; sleep 0.6; S g1; sleep 1.5; S g2; see gif; call SetSource s $A; sleep 0.6; S g3; sleep 2
call SetCrossfade u 0; call SetSource s $B; sleep 1; S o1; see "no fade"; call SetCrossfade u 2001 2>&1 | tail -n 1
call SetCrossfade u 1000; call SetSource s $A; sleep 0.5; call Stop; sleep 1; S s1; see stopped; call Play; sleep 2; see "started again"
kill $P; grep -aE 'WARN|ERROR|panic|CRITICAL' $OUT/daemon.log | grep -v UPower | cut -c1-230 | sort | uniq -c | head
