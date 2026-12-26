#!/usr/bin/python3
"""First start: snapper, Limine and its helpers set up like on the real computer, then our package."""
import sys; from vm import *
v = VM("setup", first=True, script=r"""
set -x; cp /opt/pacman-test.conf /etc/pacman.conf
mount /mnt/backup; mount | grep -E ' /boot | /mnt'
limine-install; limine-mkinitcpio
umount /.snapshots 2>/dev/null; snapper --no-dbus -c root create-config / ; sed -i 's/^TIMELINE_CREATE=.*/TIMELINE_CREATE="no"/' /etc/snapper/configs/root
systemctl enable --now limine-snapper-sync.service
snapper create -d 'before anything'; sleep 8
cat /boot/limine.conf; find /boot -type f | xargs ls -l; efibootmgr
pacman -U --noconfirm /opt/mesmerize-boot-safety-*.zst; echo "pacman: $?"
sleep 5; mesmerize-boot save; mesmerize-boot check; mesmerize-boot status; du -sh /.bootbackup /boot; ls -la /.bootbackup /boot/EFI/* ; cat /boot/limine.conf
""")
b, l = v.wait(600); print(b); print(l); v.shot("end"); v.off()
