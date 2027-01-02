#!/bin/bash
# tests/real.sh MESMER-MODE OUT : this processor, a Proton game on a screen nobody sees (bench/game.sh) and a kernel build.
# The service runs as a unit for this test only, unless it is installed. While the game runs, your programs are limited as they will be.
set -u
here=$(dirname "$(readlink -f "$0")"); bin=$(dirname "$(readlink -f "$1")"); out=$(readlink -m "$2"); export PATH="$bin:$PATH"
mine=; if ! systemctl --user -q is-active mesmer-mode; then
  mine=1; systemctl --user set-property --runtime mesmer.slice CPUWeight=1000
  systemd-run --user -q --unit=mesmer-mode --slice=session.slice -p Type=dbus -p BusName=net.mesmerize.MesmerMode1 -p Restart=on-failure -p RestartSec=1 \
    --setenv=XDG_CONFIG_HOME="$out/own/config" --setenv=XDG_STATE_HOME="$out/own/state" \
    -p ExecStopPost="$bin/mesmer-mode put-back" "$bin/mesmer-mode" service
fi
for kill in ${KILLS:-game mode}; do for wayland in ${WAYLANDS:-1}; do
  o=$out/$kill-$wayland; mkdir -p "$o"
  systemd-run --user --wait --collect -q --pipe --unit=mesmer-bench-game -p RuntimeMaxSec=260 --setenv=PATH="$PATH" --setenv=KILL=$kill \
    --setenv=WAYLAND=$wayland --setenv=STEPS="$here/real.steps" bash "$here/../bench/game.sh" "$o" 1 mesmer-mode
  echo "== kill -9 the $kill, Proton on $([ "$wayland" = 1 ] && echo Wayland || echo XWayland)"; cat "$o/promises.txt"; sleep 5
done; done
[ -z "$mine" ] || { systemctl --user stop mesmer-mode; systemctl --user revert mesmer.slice 2>/dev/null; }
echo "app.slice afterwards: $(cat "/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value app.slice)/cpuset.cpus.effective")"
