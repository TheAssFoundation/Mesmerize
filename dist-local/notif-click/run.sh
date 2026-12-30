#!/bin/bash
# run.sh BIN MODE NAME STEPS : the notification click test (NCLK30) in a private nested session at 1280x800.
#   BIN    the cosmic-notifications build under test (it is copied to /ram, so the copy is what ran; sha256 in run.txt)
#   MODE   focus | arch (see driver.sh)
#   NAME   output folder under /ram/notif-click (must not exist)
#   STEPS  the steps file for nested-settings-test.sh (shot NAME, click X Y, sleep S)
# Needs bash with private_net: true (the headless host and the compositor use loopback sockets only).
set -u
D=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); M=$(readlink -f "$D/../..")
BIN=$(readlink -f "$1"); MODE=$2; N=$3; STEPS=$(readlink -f "$4")
O=/ram/notif-click/$N
[ ! -e "$O" ] || { echo "refusing: $O exists" >&2; exit 1; }
mkdir -p "$O/bin"
cp -- "$BIN" "$O/bin/cosmic-notifications" && chmod +x "$O/bin/cosmic-notifications"
W=1280; H=800
export W H OUT_W=$W OUT_H=$H COSMIC_BACKEND=x11 COSMIC_X11_SIZE=${W}x$H XRESIZE=$M/dist-local/tools/xresize
export MODE NOTIF_BIN="$O/bin/cosmic-notifications"
# the sequence is a copy of the steps, for the record
cp -- "$STEPS" "$O/steps.txt"
# the harness runs its client as a program: a wrapper in RAM keeps that working when the sandbox drops the execute bit
printf '#!/bin/bash\nexec bash "%s/driver.sh" "$@"\n' "$D" > "$O/client.sh" && chmod +x "$O/client.sh"
bash "$M/upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh" /usr/lib/cosmic-hdr/cosmic-comp \
  "$O/client.sh" "$M/dist-local/tools/shot" "$M/dist-local/tray/eip" "$O/steps.txt" "$O/out" 2>&1 | tail -5
echo "exit ${PIPESTATUS[0]}; output in $O/out"
