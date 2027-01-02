#!/bin/bash
# run.sh OUT ROUNDS SECONDS ARM... : every arm once per round, in turn, so that a slow drift of the machine hits all of
# them. Arms: nothing, gamemode, cache (a group limit to the big-cache cores, nothing else), fast (the same with the other cores), mesmer (through Mesmer Mode); with "+build" behind
# it a kernel build runs on all threads at the same time. The table is OUT/table.txt.
H=$(dirname "$(realpath "$0")"); OUT=$(realpath -m "$1"); ROUNDS=$2; SECS=$3; shift 3
mkdir -p "$OUT"
one() { # NAME wrapper...
  local out=$1; shift
  systemd-run --user --wait --collect --quiet --pipe --unit=mesmer-bench-game -p RuntimeMaxSec=260 "${LIMIT[@]}" \
    --setenv=PATH="$PATH" --setenv=WAYLAND="${WAYLAND:-1}" --setenv=BEFORE="$BEFORE" bash "$H/game.sh" "$out" "$SECS" "$@"
}
arms=("$@")
for r in $(seq "$ROUNDS"); do
  for arm in "${arms[@]}"; do
    out=$OUT/$arm.$r; rm -rf "$out"; mkdir -p "$out"; BEFORE= LIMIT=()
    case $arm in *+build) BEFORE="$H/build-load.sh start > $out/compilers; $H/build-load.sh count > $out/c0" ;; esac
    case ${arm%+build} in
      nothing) set -- ;; gamemode) set -- gamemoderun ;; mesmer) set -- mesmer-mode ;;
      cache) set --; LIMIT=(-p "AllowedCPUs=$(cat /sys/devices/system/cpu/cpu0/cache/index3/shared_cpu_list)") ;;
      fast) set --; LIMIT=(-p "AllowedCPUs=$(cat /sys/devices/system/cpu/cpu8/cache/index3/shared_cpu_list)") ;;
    esac
    uptime > "$out/load"
    one "$out" "$@"
    if [ -s "$out/c0" ]; then echo $(( $("$H/build-load.sh" count) - $(cat "$out/c0") )) > "$out/compiled"; "$H/build-load.sh" stop; fi
    sleep 5
  done
done
"$H/table.py" "$OUT" | tee "$OUT/table.txt"
