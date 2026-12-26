#!/bin/bash
# all.sh DIR: package, test computer and every test, about 20 minutes, nothing touches the real system. First once: make-vm.sh DIR
set -e; cd "$(dirname "$0")"; W=$HOME/.cache/mesmerize-boot-vm; P=$(bash build.sh); rm -f $W/results.txt $W/shots/* $W/vars.fd
[ "$1" = keep ] && shift || { bash disk.sh $W "$P"; python3 setup.py > $W/setup.out 2>&1; cp --reflink=auto $W/system.img $W/setup.img; cp $W/vars.fd $W/setup-vars.fd; }
cp --reflink=auto $W/setup.img $W/system.img; cp $W/setup-vars.fd $W/vars.fd; python3 base.py "$P" > $W/base.out 2>&1; grep -E 'Traceback|^  NO |bup=|LOOP=|USBSTORAGE=' $W/base.out || true; python3 tests.py "$@"
