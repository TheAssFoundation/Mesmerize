#!/bin/bash
# loading.sh MESMER-MODE COSMIC-COMP OUT ROUNDS : loading times and fps, all in a cosmic-comp of its own. Three ways, in turn:
#   nothing   Mesmer Mode is not there
#   early     started by hand with it: on its cores from the first moment
#   late      nobody does anything: it moves when its window is there
H=$(dirname "$(realpath "$0")"); mode=$(realpath "$1"); comp=$(realpath "$2"); OUT=$(realpath -m "$3"); export PATH=$(dirname "$mode"):$PATH
serve="systemd-run --user -q --unit=mesmer-mode --slice=session.slice -p Type=dbus -p BusName=net.mesmerize.MesmerMode1 -p ExecStopPost='$mode put-back' --setenv=XDG_CONFIG_HOME='$OUT/own/config' --setenv=XDG_STATE_HOME='$OUT/own/state' '$mode' service --compositor \"\$BUS\""
for r in $(seq "$4"); do for arm in nothing early late; do
  out=$OUT/$arm.$r; rm -rf "$out"; mkdir -p "$out"; w=; ready=$serve; [ $arm = nothing ] && ready=; [ $arm = early ] && w=mesmer-mode
  systemd-run --user --wait --collect -q --pipe --slice=app.slice --unit=mesmer-bench-game -p RuntimeMaxSec=260 --setenv=PATH="$PATH" --setenv=LOG_FROM=65 --setenv=DESKTOP="$comp" \
    --setenv=READY="$ready" --setenv=STEPS="$H/loading.steps" bash "$H/game.sh" "$out" 20 $w > "$out/run.log" 2>&1
  [ $arm = nothing ] || systemctl --user stop mesmer-mode; echo "$arm.$r $(tr '\n' ' ' < "$out/loading")"; sleep 3
done; done
"$H/table.py" "$OUT"
