#!/bin/bash
# run-calibration.sh NAME: the calibration window (calib-gtk4.py) in the private nested session with Orca "on".
set -u
M=/home/gamer/Documents/Mesmerize; A=$(dirname "$(readlink -f "$0")"); N=$1; OUT=/ram/a11y/$N; rm -rf "$OUT"; mkdir -p /ram/a11y
SEED="/scratch/a11y-bin/at-spi-bus-launcher --launch-immediately >\"\$OUT/atspi.log\" 2>&1 &
sleep 2
busctl --address=\"\$DBUS_SESSION_BUS_ADDRESS\" set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true >>\"\$OUT/atspi.log\" 2>&1 || true
python3 -I $A/audit.py --app python3 --out \"\$OUT/controls.json\" --wait 60 --label calibration >\"\$OUT/audit.log\" 2>&1 &
sleep 1"
export SEED OUT
SETTINGS=/usr/bin/python3 APP_ARGS="-I $A/calib-gtk4.py" PAGE=- NESTED_TIMEOUT=300 OUT_W=800 OUT_H=500 bash "$M/upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh" /usr/bin/cosmic-comp /usr/bin/python3 "$M/dist-local/tools/shot" "$M/dist-local/tray/eip" "$A/steps-none.txt" "$OUT" > /ram/a11y/$N.console 2>&1
echo "run exit $?"; cat "$OUT/audit.log" 2>/dev/null | tail -3
