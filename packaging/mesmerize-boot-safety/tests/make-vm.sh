#!/bin/bash
# make-vm.sh DIR: an Arch system like the real one (btrfs subvolumes, snapper, snap-pac, Limine and its two helpers) as a
# virtual disk, built without root from the package cache. Kernel 7.3.10 first, so that a test can update to 7.4.0.
set -euo pipefail; W=$(realpath -m "$1"); H=$(dirname "$(readlink -f "$0")"); mkdir -p "$W"
[ $EUID = 0 ] || exec unshare --map-auto --map-root-user --mount --pid --fork bash "$0" "$@"
C=/var/cache/pacman/pkg; T=$W/root; rm -rf "$T"; mkdir -p "$T"/{var/lib/pacman,var/cache/pacman/pkg,etc,boot,home,root,srv,dev,proc,sys,run,tmp}
printf '[options]\nArchitecture = x86_64 x86_64_v3 x86_64_v4\nSigLevel = Never\nDisableSandbox\n[core]\nInclude = /etc/pacman.d/mirrorlist\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n' > "$W/pacman.conf"
mount -t proc proc "$T/proc"; mount --rbind /dev "$T/dev"
P=(pacman --root "$T" --config "$W/pacman.conf" --cachedir "$W/pkg" --noconfirm --noprogressbar); mkdir -p "$W/pkg"
"${P[@]}" -Sy base mkinitcpio snapper snap-pac limine btrfs-progs dosfstools efibootmgr rsync bup python python-pyxattr python-fuse git openssh vim libnotify sudo binutils kbd > "$W/pacstrap.log" 2>&1 || { tail -20 "$W/pacstrap.log"; exit 1; }
"${P[@]}" -U --assume-installed kernel-dummy "$C"/linux-cachyos-deckify-7.3.10-1-*.zst "$C"/limine-mkinitcpio-hook-1.41.2-1-*.zst "$C"/limine-snapper-sync-1.33.3-1-*.zst >> "$W/pacstrap.log" 2>&1 || { tail -20 "$W/pacstrap.log"; exit 1; }
umount -l "$T/dev" "$T/proc"
ls "$T/usr/lib/modules"; du -sh "$T"
