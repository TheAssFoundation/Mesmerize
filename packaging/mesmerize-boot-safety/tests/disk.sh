#!/bin/bash
# disk.sh DIR PACKAGE: turns DIR/root into DIR/system.img (GPT: EFI partition, btrfs with the subvolumes of the real system)
set -euo pipefail; W=$(realpath "$1"); PK=$(realpath "$2"); [ $EUID = 0 ] || exec unshare --map-auto --map-root-user --mount --pid --fork bash "$0" "$@"
T=$W/root; U=11111111-2222-3333-4444-555555555555; V=ABCD-1234; D=$W/top; mkdir -p "$W/share"
{ echo "UUID=$V /boot vfat defaults,umask=0077 0 2"; for s in "@ /" "@home /home" "@root /root" "@srv /srv" "@cache /var/cache" "@tmp /var/tmp" "@log /var/log"; do set -- $s; echo "UUID=$U $2 btrfs subvol=/$1,defaults,noatime,compress=zstd:1 0 0"; done
echo 'tmpfs /tmp tmpfs defaults,noatime,mode=1777 0 0'; echo 'LABEL=backup /mnt/backup ext4 nofail,x-systemd.device-timeout=5s 0 2'; } > "$T/etc/fstab"; mkdir -p "$T/mnt/backup" "$T/share"
printf 'ESP_PATH="/boot"\nKERNEL_CMDLINE[default]+="rw rootflags=subvol=/@ root=UUID=%s console=ttyS0 console=tty0"\nBOOT_ORDER="*, *lts, *fallback, Snapshots"\nTARGET_OS_NAME="Test"\n' $U > "$T/etc/default/limine"
echo 'NAME="Test"' > "$T/etc/lsb-release"; echo vm > "$T/etc/hostname"; systemd-machine-id-setup --root="$T" >/dev/null 2>&1 || true
sed -i 's/^HOOKS=.*/HOOKS=(base systemd autodetect microcode modconf keyboard sd-vconsole block filesystems)/; s/^MODULES=.*/MODULES=(virtio_blk virtio_pci btrfs 9p 9pnet_virtio)/' "$T/etc/mkinitcpio.conf"; echo KEYMAP=us > "$T/etc/vconsole.conf"
echo 'HOOKS+=(sd-btrfs-overlayfs)' > "$T/etc/mkinitcpio.conf.d/10-limine-snapper-sync.conf"
sed -i 's/^root:[^:]*:/root::/' "$T/etc/shadow"; cp "$PK" "$T/opt/"; cp "$W/pacman.conf" "$T/opt/pacman-test.conf"
cat > "$T/usr/lib/systemd/system/vmtest.service" <<'I'
[Unit]
After=multi-user.target
[Service]
Type=oneshot
ExecStart=/bin/bash -c 'mount -t 9p -o trans=virtio,version=9p2000.L share /share || exit 1; { uname -r; findmnt -no FSROOT /; findmnt -no FSROOT -t btrfs / ; systemctl --failed --no-legend; } > /share/booted; [ -e /share/run.sh ] && bash /share/run.sh > /share/run.log 2>&1; touch /share/done; sync'
[Install]
WantedBy=multi-user.target
I
ln -sf ../vmtest.service "$T/usr/lib/systemd/system/multi-user.target.wants/" 2>/dev/null || { mkdir -p "$T/usr/lib/systemd/system/multi-user.target.wants"; ln -sf ../vmtest.service "$T/usr/lib/systemd/system/multi-user.target.wants/"; }
mkdir -p "$W/first"; K=$(ls "$T/usr/lib/modules"); mount -t proc proc "$T/proc"; mount --rbind /dev "$T/dev"; mount -t tmpfs t "$T/tmp"
chroot "$T" /usr/bin/mkinitcpio -k "$K" -S autodetect,microcode -g /tmp/i > "$W/first.log" 2>&1 || tail -5 "$W/first.log"; cp "$T/tmp/i" "$W/first/initrd"; cp "$T/usr/lib/modules/$K/vmlinuz" "$W/first/"; umount "$T/tmp"; umount -l "$T/dev" "$T/proc"
rm -rf "$D"; mkdir -p "$D"/{@home,@root,@srv,@cache,@tmp,@log}; mv "$T" "$D/@"; chmod 700 "$D/@root"
rm -f "$W"/{b,system,backup}.img; truncate -s 12G "$W/b.img"; mkfs.btrfs -q -U $U --rootdir "$D" $(for s in @ @home @root @srv @cache @tmp @log; do echo --subvol $s; done) "$W/b.img"; truncate -s 12G "$W/b.img"
mv "$D/@" "$T"; rm -rf "$D"
truncate -s 13316M "$W/system.img"; printf 'label: gpt\nstart=2048, size=1G, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B\nsize=12G\n' | sfdisk -q "$W/system.img"
truncate -s 1G "$W/e.img"; mkfs.vfat -F32 -i ${V/-/} "$W/e.img" > /dev/null; dd if="$W/e.img" of="$W/system.img" bs=1M seek=1 conv=notrunc,sparse status=none; dd if="$W/b.img" of="$W/system.img" bs=1M seek=1025 conv=notrunc,sparse status=none; rm "$W"/{b,e}.img
truncate -s 3G "$W/backup.img"; mkfs.ext4 -q -L backup "$W/backup.img"; ls -lsh "$W"/*.img
