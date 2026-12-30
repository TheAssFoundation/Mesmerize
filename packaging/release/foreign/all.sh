#!/bin/bash
# Everything that is still to compile, one system after the other (never two at once: both live in RAM):
#   all.sh OUT_BASE        builds OUT_BASE/fedora, then OUT_BASE/ubuntu; safe to start again after a stop or a restart.
set -uo pipefail
here=$(dirname "$(readlink -f "$0")"); base=$(readlink -m "${1:?the release folder}")
while pgrep -f "foreign/build.sh (fedora|ubuntu)" > /dev/null; do sleep 20; done     # a run that is still going finishes first
for sys in fedora ubuntu; do
  bash "$here/build.sh" $sys "$base/$sys" 2>&1 | tee -a "$base/$sys-build.log"
done
