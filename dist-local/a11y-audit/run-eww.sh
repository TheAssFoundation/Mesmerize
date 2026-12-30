#!/bin/bash
# run-eww.sh EWW_BINARY NAME: a test eww window (yuck in the directory EWW_TEST_CFG) in the private nested session
# with Orca "on"; the audit reads its controls as app "eww". Run with private_net true.
set -u
M=/home/gamer/Documents/Mesmerize; A=$(dirname "$(readlink -f "$0")"); BIN=$1; N=$2; CFG=${EWW_TEST_CFG:?set EWW_TEST_CFG}
OUT=/ram/a11y/$N; rm -rf "$OUT"; mkdir -p /ram/a11y
LAUNCH=/ram/a11y/$N.launch.py
cat > "$LAUNCH" <<PY
import subprocess, time
d = subprocess.Popen(["$BIN", "--config", "$CFG", "daemon", "--no-daemonize"], stdout=open("/ram/a11y/$N.eww.log", "w"), stderr=subprocess.STDOUT)
time.sleep(4)
subprocess.run(["$BIN", "--config", "$CFG", "open", "test"], stdout=open("/ram/a11y/$N.open.log", "w"), stderr=subprocess.STDOUT)
d.wait()
PY
SEED="/scratch/a11y-bin/at-spi-bus-launcher --launch-immediately >\"\$OUT/atspi.log\" 2>&1 &
sleep 2
busctl --address=\"\$DBUS_SESSION_BUS_ADDRESS\" set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true >>\"\$OUT/atspi.log\" 2>&1 || true
python3 -I $A/audit.py --app eww --out \"\$OUT/controls.json\" --wait 60 --label $N >\"\$OUT/audit.log\" 2>&1 &
sleep 1"
export SEED OUT
SETTINGS=/usr/bin/python3 APP_ARGS="-I $LAUNCH" PAGE=- NESTED_TIMEOUT=200 OUT_W=800 OUT_H=500 bash "$M/upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh" /usr/bin/cosmic-comp /usr/bin/python3 "$M/dist-local/tools/shot" "$M/dist-local/tray/eip" "$A/steps-none.txt" "$OUT" > "/ram/a11y/$N.console" 2>&1
echo "run exit $?"; tail -3 "$OUT/audit.log" 2>/dev/null; cat "$OUT/controls.json" 2>/dev/null | head -c 1500; echo; tail -5 "/ram/a11y/$N.eww.log" 2>/dev/null
