#!/bin/bash
# run-settings.sh PAGE NAME: open one Settings page in the private nested session and dump its accessible controls
# (audit.py). Needs private networking (loopback) like every nested test. Output: OUTDIR = /ram/a11y/NAME.
set -u
M=/home/gamer/Documents/Mesmerize; A=$(dirname "$(readlink -f "$0")")
PAGE=$1; N=$2; OUT=/ram/a11y/$N; rm -rf "$OUT"; mkdir -p /ram/a11y
SEED="/scratch/a11y-bin/at-spi-bus-launcher --launch-immediately >\"\$OUT/atspi.log\" 2>&1 &
sleep 2
# Orca announces itself to the bus (what it does when it starts): toolkits then expose their controls
busctl --address="\$DBUS_SESSION_BUS_ADDRESS" set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b false >>\"\$OUT/atspi.log\" 2>&1 || true
busctl --address=\"\$DBUS_SESSION_BUS_ADDRESS\" get-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled >>\"\$OUT/atspi.log\" 2>&1 || true
busctl --address=\"\$DBUS_SESSION_BUS_ADDRESS\" list >>\"\$OUT/atspi.log\" 2>&1 || true
# Orca starts after the application is up (the toolkit reacts to the change, as it does on the real desktop)
(sleep 15; busctl --address=\"\$DBUS_SESSION_BUS_ADDRESS\" set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true >>\"\$OUT/atspi.log\" 2>&1) &
python3 -I $A/audit.py --app cosmic-settings --out \"\$OUT/controls.json\" --wait 90 --label \"$PAGE\" >\"\$OUT/audit.log\" 2>&1 &
sleep 1"
export SEED OUT
PAGE=$PAGE NESTED_TIMEOUT=300 OUT_W=1280 OUT_H=1000 bash "$M/upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh" /usr/bin/cosmic-comp /usr/lib/cosmic-hdr/cosmic-settings "$M/dist-local/tools/shot" "$M/dist-local/tray/eip" "$A/steps-none.txt" "$OUT" > /ram/a11y/$N.console 2>&1
echo "run exit $?"; cat "$OUT/audit.log" 2>/dev/null | tail -3
