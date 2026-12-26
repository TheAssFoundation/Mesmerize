#!/usr/bin/python3
"""Installs the package again and updates the kernel from 7.3.10 to 7.4.0, then keeps that disk as base.img for every test"""
import sys, glob; from vm import *
K = "/var/cache/pacman/pkg/linux-cachyos-deckify-7.4.0-1-x86_64_v4.pkg.tar.zst"
v = VM("update", files=[sys.argv[1], K, sorted(glob.glob("/var/cache/pacman/pkg/exfatprogs-*.zst"))[-1]], script=r"""
pacman -U --noconfirm /share/exfatprogs-*.zst > /dev/null 2>&1; echo exfat=$?
pacman -U --noconfirm /share/mesmerize-boot-safety-*.zst 2>&1 | grep -vE '^  -> |^==> '; sleep 4
echo ======== KERNEL UPDATE; pacman -U --noconfirm /share/linux-*.zst 2>&1 | grep -vE '^  -> |^==> '
modprobe loop; echo LOOP=$?; modprobe usb-storage; echo USBSTORAGE=$?; findmnt -no TARGET /usr/lib/modules/$(uname -r); lsblk -o PATH,TRAN
sleep 5; ls /usr/lib/modules /boot /boot/mesmerize /.bootbackup; mesmerize-boot tidy; mesmerize-boot status; grep -vE '^(#|$)' /boot/limine.conf | cut -c1-120; cat /boot/EFI/BOOT/limine.conf; ls -l /boot/EFI/*; du -sh /boot; snapper list
sed -i 's/^timeout: 3/timeout: 20/' /boot/limine.conf; mesmerize-boot save
rm -rf /mnt/backup/MesmerizeBoot; mkdir /mnt/backup/MesmerizeBoot; export BUP_DIR=/mnt/backup/MesmerizeBoot; bup init; bup index -u /.bootbackup; bup save -q -n boot /.bootbackup; echo bup=$?
""")
b, l = v.wait(600); print(b); print(l); v.shot("end"); v.off(); subprocess.run(["cp", "--reflink=auto", W + "/system.img", W + "/base.img"]); shutil.copy(W + "/vars.fd", W + "/base-vars.fd")
