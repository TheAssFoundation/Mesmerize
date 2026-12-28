#!/usr/bin/bash
# Prints the qemu arguments for a guest's processors, one per line:  mapfile -t smp < <(scripts/guest-cpus.sh)
# Every thread of this computer by default, GUEST_CPUS=N for fewer. An even number becomes cores with two threads each
# when SMT is on, and an AMD guest is told so (topoext), so its scheduler fills whole cores first as the real one does.
n=${GUEST_CPUS:-$(nproc)}; smt=$(cat /sys/devices/system/cpu/smt/active 2>/dev/null || echo 0); cpu=host
if (( smt == 1 && n > 1 && n % 2 == 0 )); then
  grep -qm1 '^vendor_id.*AuthenticAMD' /proc/cpuinfo && cpu=host,topoext=on
  t="$n,sockets=1,cores=$((n / 2)),threads=2"
else t="$n,sockets=1,cores=$n,threads=1"; fi
printf '%s\n' -cpu "$cpu" -smp "$t"
