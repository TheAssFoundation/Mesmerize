#!/bin/bash
# Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
# A whole Arch computer, three weeks old, updated by a person at the screen: run.sh PACKAGES_DIR OUTDIR [image] [cut] [off]
#   image   build it (podman, btrfs, snapper; the packages of 2026-12-10, the sources of today)
#   cut     [CUT_AT=20: after that many programs; CUT_DISK=CUT_AT: the disk has the first so many, 0: none, all of it was still in memory] what a normal user may not do; an update; logged out; the power goes in the middle; finished after the start
#   off     switched off properly in the middle of an update
# Needs podman, qemu, virtiofsd, btrfs-progs and KVM. Everything is in RAM (/dev/shm/mz-updater); "clean" removes it.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")"); repo=$(readlink -f "$here/../../../.."); pk=$(readlink -f "$1"); out=$(readlink -m "$2"); shift 2
R=/dev/shm/mz-updater; mkdir -p "$R"/{store,run,pkg} "$out"; P=(podman --root "$R/store" --runroot "$R/run"); DAY=2026/12/10
[ "$(findmnt -T "$R" -n -o FSTYPE)" = tmpfs ] || exit 2
for stage; do echo "=== $stage"; case $stage in
image)
  rm -f "$R"/pkg/*; cp "$pk"/*.pkg.tar.zst "$R/pkg/"; "${P[@]}" rm -f upd > /dev/null 2>&1 || true
  "${P[@]}" run --name upd -v "$R/pkg:/out" docker.io/library/archlinux:latest bash -ec '
    cp /etc/pacman.d/mirrorlist /root/mirrors; echo "Server=https://archive.archlinux.org/repos/'$DAY'/\$repo/os/\$arch" > /etc/pacman.d/mirrorlist
    sed -i "s/^NoExtract.*//; s/^#\?ParallelDownloads.*/ParallelDownloads = 10/" /etc/pacman.conf
    pacman -Syyuu --noconfirm > /out/base.log 2>&1
    pacman -S --noconfirm --needed linux mkinitcpio snapper btrfs-progs sudo polkit mesa curl python pacman-contrib libnotify xdg-utils vim git kbd >> /out/base.log 2>&1
    pacman -U --noconfirm --assume-installed arch-update=4.7.1 /out/mesmerize-update-*.zst /out/mesmerize-updater-*.zst > /out/own.log 2>&1 || { tail /out/own.log; exit 1; }
    cp /root/mirrors /etc/pacman.d/mirrorlist; sed -i "s/^#Server/Server/" /etc/pacman.d/mirrorlist; grep -q "^Server" /etc/pacman.d/mirrorlist || echo "Server = https://geo.mirror.pkgbuild.com/\$repo/os/\$arch" > /etc/pacman.d/mirrorlist
    useradd -m -G wheel kim; echo kim:test | chpasswd; echo root:test | chpasswd
    sed "s|^SUBVOLUME=.*|SUBVOLUME=\"/\"|; s|^TIMELINE_CREATE=.*|TIMELINE_CREATE=\"no\"|" /usr/share/snapper/config-templates/default > /etc/snapper/configs/root; echo "SNAPPER_CONFIGS=\"root\"" > /etc/conf.d/snapper
    mkdir -p /work /etc/systemd/system/getty@tty1.service.d; echo "work /work virtiofs defaults,nofail 0 0" > /etc/fstab
    printf "[Service]\nExecStart=\nExecStart=-/usr/bin/agetty --autologin kim --noclear %%I linux\n" > /etc/systemd/system/getty@tty1.service.d/auto.conf
    echo "[ \"\$(tty)\" = /dev/tty1 ] && exec python3 /work/loop.py u" > /home/kim/.bash_profile; chown kim:kim /home/kim/.bash_profile
    printf "[Match]\nName=en*\n[Network]\nDHCP=yes\n" > /etc/systemd/network/20-wired.network
    printf "[Unit]\nAfter=work.mount\n[Service]\nExecStart=/usr/bin/python3 /work/loop.py r\n[Install]\nWantedBy=multi-user.target\n" > /etc/systemd/system/loop.service
    systemctl enable loop.service systemd-networkd.service systemd-resolved.service > /dev/null 2>&1; systemctl mask systemd-firstboot.service > /dev/null 2>&1; echo guest > /etc/hostname
    k=$(ls /usr/lib/modules | head -1); printf "MODULES=(virtio_blk virtio_pci virtio_net btrfs virtiofs)\nBINARIES=()\nFILES=()\nHOOKS=(base udev modconf block filesystems)\n" > /etc/mkinitcpio-test.conf
    mkinitcpio -c /etc/mkinitcpio-test.conf -k "$k" -g /boot/test.img > /out/mkinitcpio.log 2>&1 || tail -5 /out/mkinitcpio.log
    cp /usr/lib/modules/$k/vmlinuz /out/vmlinuz; cp /boot/test.img /out/initramfs.img; chmod a+r /out/*; pacman -Q | wc -l'
  "${P[@]}" unshare bash -ec 'm=$('"$(printf '%q ' "${P[@]}")"' mount upd); rm -f "$m"/etc/resolv.conf; ln -s /run/systemd/resolve/stub-resolv.conf "$m/etc/resolv.conf"; rm -f "$m/.dockerenv" "$m/run/.containerenv"
    rm -f '"$R"'/root.img; truncate -s 20G '"$R"'/root.img; mkfs.btrfs -q -L root --rootdir "$m" '"$R"'/root.img; '"$(printf '%q ' "${P[@]}")"' umount upd > /dev/null'
  du -h "$R/root.img" ;;
cut|off) "$repo"/scripts/guest-cpus.sh > "$R/cpus"; python3 "$here/scenario.py" "$stage" "$R" "$out" ;;
clean) "${P[@]}" rm -af > /dev/null 2>&1 || true; "${P[@]}" unshare bash -c 'umount "$1/store/overlay" 2> /dev/null; rm -rf "$1/store" "$1/run"' - "$R"; umount "$R/store/overlay" 2> /dev/null || true; rm -rf "$R" ;;
esac; done
