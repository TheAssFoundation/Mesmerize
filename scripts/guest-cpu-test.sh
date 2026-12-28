#!/bin/sh
# In a guest: do all processors come up, does the guest see cores with two threads, and how much work gets done with
# 1, 2, 4 ... processes. Run: scripts/guest-run.sh scripts/guest-cpu-test.sh OUTDIR ; the numbers are in OUTDIR/serial.log.
B=/bin/busybox
$B mount -t proc p /proc; $B mount -t sysfs s /sys; $B mount -t devtmpfs d /dev; $B mount -t tmpfs t /tmp
n=$($B nproc)
echo "@ kernel $($B uname -r), $n processors, SMT active $($B cat /sys/devices/system/cpu/smt/active), siblings of cpu0: $($B cat /sys/devices/system/cpu/cpu0/topology/thread_siblings_list)"
echo "@ clock: $($B cat /sys/devices/system/clocksource/clocksource0/current_clocksource)"
work() { # hash 8 MiB pieces for 5 s, write down how many
  end=$(( $($B cut -d. -f1 /proc/uptime) + 5 )); i=0
  while [ "$($B cut -d. -f1 /proc/uptime)" -lt $end ]; do $B dd if=/dev/zero bs=1M count=8 2>/dev/null | $B md5sum >/dev/null; i=$((i+1)); done
  echo $i > /tmp/w$1; }
k=1; one=
while [ $k -le $n ]; do
  $B rm -f /tmp/w*; j=0; while [ $j -lt $k ]; do work $j & j=$((j+1)); done; wait
  sum=$($B cat /tmp/w* | $B awk '{s+=$1} END {print s}'); one=${one:-$sum}
  echo "@ $k processes: $sum pieces, $($B awk "BEGIN {printf \"%.1f\", $sum/$one}") times one"
  k=$((k*2))
done
echo END TEST; $B poweroff -f
