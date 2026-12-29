#!/bin/bash
# run.sh COMPOSITOR STEPS NAME : one private nested session (headless host, nothing on the desktop) with COMPOSITOR,
# three windows (client.sh) and the steps file. Pictures and logs go to /ram/tile29/NAME (too big for the project).
# Run with private_net: true in the sandbox, ram_scope: small.
set -u; D=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); M=$(readlink -f "$D/../..")
COMP=$(readlink -f "$1"); STEPS=$(readlink -f "$2"); N=$3; O=/ram/tile29/$N
mkdir -p /ram/tile29; rm -rf -- "$O"
export W=${W:-1280} H=${H:-800} EIKEYS=$D/eikeys-super
bash "$M/upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh" "$COMP" "$D/client.sh" \
  "$M/dist-local/tools/shot" "$M/dist-local/tray/eip" "$STEPS" "$O" > "/ram/tile29/$N.console" 2>&1
rc=$?
echo "$N: harness exit $rc (console /ram/tile29/$N.console, run record $O/run.txt)"
exit $rc
