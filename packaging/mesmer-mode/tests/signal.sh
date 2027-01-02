#!/bin/bash
# tests/signal.sh MESMER-MODE COSMIC-COMP OUT : a real Proton game in a cosmic-comp of its own, started like any other program. WAYLANDS="1 0":
# on Wayland and on XWayland.
set -u
here=$(dirname "$(readlink -f "$0")"); mode=$(readlink -f "$1"); comp=$(readlink -f "$2"); out=$(readlink -m "$3"); PATH=$(dirname "$mode"):$PATH
systemctl --user -q is-active mesmer-mode && { echo "Mesmer Mode runs here already"; exit 2; }
for wayland in ${WAYLANDS:-1 0}; do
  o=$out/wayland-$wayland; rm -rf "$o"; mkdir -p "$o"
  systemd-run --user --wait --collect -q --pipe --slice=app.slice --unit=mesmer-bench-game -p RuntimeMaxSec=260 --setenv=PATH="$PATH" --setenv=WAYLAND=$wayland --setenv=DESKTOP="$comp" \
    --setenv=STEPS="$here/signal.steps" --setenv=READY="systemd-run --user -q --unit=mesmer-mode --slice=session.slice -p Type=dbus -p BusName=net.mesmerize.MesmerMode1 --setenv=XDG_CONFIG_HOME='$o/own/config' --setenv=XDG_STATE_HOME='$o/own/state' -p ExecStopPost='$mode put-back' '$mode' service --compositor \"\$BUS\"" \
    bash "$here/../bench/game.sh" "$o" 1 ${WRAPPER:-}
  echo "== $([ $wayland = 1 ] && echo Wayland || echo XWayland)"; cat "$o/signal.txt" "$o/own/state/mesmer-mode/games.json"; systemctl --user stop mesmer-mode; sleep 3
done
echo "app.slice afterwards: $(cat "/sys/fs/cgroup$(systemctl --user show -p ControlGroup --value app.slice)/cpuset.cpus.effective")"
