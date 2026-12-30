#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# Guest init for the crate abuse tests: a throwaway KVM guest, /usr read-only from the host, no network. Sets up a fake
# session bus and Wayland socket for uid 1000, a secret file, and runs abuse.py as uid 1000 with the crate code.
# Run: scripts/guest-run.sh packaging/mesmerize-crate/tests/abuse/guest-abuse.sh OUTDIR \
#        packaging/mesmerize-crate/crate packaging/mesmerize-crate/tests/abuse/abuse.py
# Written with AI assistance (Claude).
B=/bin/busybox
$B mount -t proc p /proc; $B mount -t sysfs s /sys; $B mount -t devtmpfs d /dev
$B mkdir -p /dev/shm /dev/pts; $B mount -t tmpfs t /dev/shm; $B mount -t devpts x /dev/pts
$B mount -t tmpfs t /run; $B mount -t tmpfs t /tmp; $B chmod 1777 /tmp
$B mount -t virtiofs -o ro usr /usr || $B poweroff -f
$B ln -s usr/lib /lib; $B ln -s usr/lib /lib64
export PATH=/usr/bin:/bin LANG=C
$B mkdir -p /run/user/1000 /home/t /var/lib /etc/cups /root /tmp/abuse-out
$B chown 1000:1000 /run/user/1000 /home/t /tmp/abuse-out; $B chmod 700 /run/user/1000 /home/t
printf 'root:x:0:0:root:/root:/bin/sh\nt:x:1000:1000:t:/home/t:/bin/sh\nnobody:x:65534:65534:nobody:/:/bin/false\n' > /etc/passwd
printf 'root:x:0:\nt:x:1000:\n' > /etc/group
printf 'root:$6$secret$notarealhash:19000:0:::::\n' > /etc/shadow; $B chmod 600 /etc/shadow
printf 'top secret\n' > /root/secret.txt; $B chmod 600 /root/secret.txt
chmod 755 /extra/crate
cd /tmp/abuse-out || $B poweroff -f
/usr/bin/setpriv --reuid 1000 --regid 1000 --clear-groups /usr/bin/env HOME=/home/t XDG_RUNTIME_DIR=/run/user/1000 \
  PATH=/usr/bin:/bin /usr/bin/python3 -I /extra/abuse.py /extra/crate; status=$?
echo "abuse.py exit $status"
echo 'END TEST'; $B poweroff -f
