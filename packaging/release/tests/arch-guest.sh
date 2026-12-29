#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# The release test for Arch: a clean Arch Linux (the official container image, updated from Arch's own mirrors) builds
# the AUR recipe, installs the result with pacman, is started as a whole computer (its own kernel, SDDM, a new user),
# logs in to Mesmerize, fetches AMD's library, tries the login screen and removes everything again.
#
#   arch-guest.sh RELEASE_DIR OUTDIR [STAGE...]      stages: build install remove image boot (default: all, in turn)
#
# RELEASE_DIR  dist-local/release/VERSION (holds mesmerize-desktop-VERSION-arch-x86_64.tar, from scripts/release-arch.py)
# OUTDIR       results: the built AUR packages, .SRCINFO, namcap.txt, logs, pictures
# The clean system gets what any computer with a screen has before a desktop is added: a graphics driver (Mesa's, for a
# virtual machine) and a font; without them pacman picks providers by itself (it took NVIDIA's driver) and keeps them.
# Everything else is in RAM (/dev/shm/mz-rel-arch, also podman's store) and is gone after `arch-guest.sh ... clean`.
# Runs on the desktop (podman, KVM); touches nothing of this computer's system. Needs podman, qemu, virtiofsd, e2fsprogs.
# Written with AI assistance (Claude).
set -euo pipefail
here=$(dirname "$(readlink -f "$0")"); repo=$(readlink -f "$here/../../.."); rel=$(readlink -f "$1"); out=$(readlink -m "$2"); shift 2
R=/dev/shm/mz-rel-arch; mkdir -p "$R"/{store,run,pkg} "$out"
[ "$(findmnt -T "$R" -n -o FSTYPE)" = tmpfs ] || { echo "$R is not in RAM" >&2; exit 2; }
P=(podman --root "$R/store" --runroot "$R/run"); IMG=docker.io/library/archlinux:latest
[ $# -gt 0 ] || set -- build install remove image boot
for stage; do
echo "=== $stage $(date +%T)"
case $stage in
build)
  "${P[@]}" run --rm --pull=newer -v "$rel:/rel:ro" -v "$repo/packaging/aur/mesmerize-desktop-bin:/aur:ro" -v "$R/pkg:/out" $IMG bash -ec '
    pacman -Syu --noconfirm --needed base-devel namcap > /out/build-pacman.log 2>&1
    useradd -m b; cp -r /aur /home/b/a; ln -s /rel/mesmerize-desktop-*-arch-x86_64.tar /home/b/a/; chown -R b /home/b/a; cd /home/b/a
    runuser -u b -- makepkg --printsrcinfo > /out/.SRCINFO
    runuser -u b -- makepkg -f --nodeps 2>&1 | tee /out/makepkg.log | tail -5
    (namcap PKGBUILD *.pkg.tar.zst || true) > /out/namcap.txt 2>&1
    cp *.pkg.tar.zst /out/; sha256sum *.pkg.tar.zst | tee /out/aur-packages.sha256'
  cp "$R"/pkg/{.SRCINFO,namcap.txt,makepkg.log,aur-packages.sha256} "$out/"
  ;;
install)
  "${P[@]}" rm -f mz-arch > /dev/null 2>&1 || true
  "${P[@]}" run --name mz-arch -v "$R/pkg:/out" $IMG bash -ec '
    pacman -Syu --noconfirm > /out/install-base.log 2>&1
    pacman -S --noconfirm --needed linux mkinitcpio sddm sudo mesa vulkan-swrast noto-fonts >> /out/install-base.log 2>&1
    pacman -Qq > /root/packages-before.txt
    find / -xdev \( -path /proc -o -path /sys -o -path /dev -o -path /run -o -path /tmp -o -path /out -o -path /var/cache -o -path /var/log -o -path /var/lib/pacman -o -path /root \) -prune -o -print | sort > /root/files-before.txt
    pacman -U --noconfirm /out/mesmerize-desktop-bin-*.pkg.tar.zst /out/mesmerize-login-bin-*.pkg.tar.zst > /out/install.log 2>&1 || { tail -40 /out/install.log; exit 1; }
    tail -32 /out/install.log
    pacman -Qq > /root/packages-after.txt; pacman -Qkk mesmerize-desktop-bin mesmerize-login-bin 2>&1 | tail -8
    useradd -m -G wheel kim; echo kim:test | chpasswd; echo root:test | chpasswd
    systemctl enable sddm.service > /dev/null 2>&1; systemctl set-default graphical.target > /dev/null 2>&1
    systemctl mask systemd-firstboot.service > /dev/null 2>&1
    echo mesmerize-test > /etc/hostname; echo "work /work virtiofs defaults,nofail 0 0" >> /etc/fstab; mkdir -p /work
    printf "[Match]\nName=en*\n[Network]\nDHCP=yes\n" > /etc/systemd/network/20-wired.network
    systemctl enable systemd-networkd.service systemd-resolved.service > /dev/null 2>&1
    printf "[Unit]\nAfter=work.mount\n[Service]\nExecStart=/bin/sh /work/loop.sh\n[Install]\nWantedBy=multi-user.target\n" > /etc/systemd/system/loop.service
    systemctl enable loop.service > /dev/null 2>&1
    mkdir -p /var/lib/sddm; printf "[Last]\nSession=/usr/share/wayland-sessions/cosmic.desktop\nUser=kim\n" > /var/lib/sddm/state.conf; chown -R sddm:sddm /var/lib/sddm
    k=$(ls /usr/lib/modules | head -1)
    printf "MODULES=(virtio_blk virtio_pci virtio_net ext4 virtiofs bochs)\nBINARIES=()\nFILES=()\nHOOKS=(base udev modconf block filesystems fsck)\n" > /etc/mkinitcpio-test.conf
    mkinitcpio -c /etc/mkinitcpio-test.conf -k "$k" -g /boot/initramfs-test.img > /out/mkinitcpio.log 2>&1 || tail -5 /out/mkinitcpio.log
    cp /usr/lib/modules/$k/vmlinuz /out/vmlinuz; cp /boot/initramfs-test.img /out/initramfs.img; cp /root/packages-*.txt /out/
    echo "packages before $(wc -l < /root/packages-before.txt), after $(wc -l < /root/packages-after.txt)"'
  cp "$R"/pkg/{install.log,install-base.log,packages-before.txt,packages-after.txt} "$out/"
  ;;
remove)   # in a copy of the installed system: everything that came goes, nothing else changes
  "${P[@]}" commit -q mz-arch mz-installed > /dev/null
  "${P[@]}" run --rm -v "$R/pkg:/out" mz-installed bash -ec '
    pacman -Rns --noconfirm mesmerize-login-bin mesmerize-desktop-bin > /out/remove.log 2>&1 || { tail -30 /out/remove.log; exit 1; }
    tail -4 /out/remove.log
    pacman -Qq > /root/packages-removed.txt
    find / -xdev \( -path /proc -o -path /sys -o -path /dev -o -path /run -o -path /tmp -o -path /out -o -path /var/cache -o -path /var/log -o -path /var/lib/pacman -o -path /root \) -prune -o -print | sort > /root/files-removed.txt
    { echo "packages that differ from before the install:"; diff /root/packages-before.txt /root/packages-removed.txt || true
      for q in $(comm -13 /root/packages-before.txt /root/packages-removed.txt); do pacman -Qi $q | grep -E "^(Name|Required By|Install Reason)"; done
      echo "files that differ from before the install (< gone, > new), apart from the test user and the guest setup:"
      diff /root/files-before.txt /root/files-removed.txt | grep "^[<>]" | grep -vE "/home/kim|/var/lib/sddm|loop.service|mkinitcpio-test|initramfs-test|/work$|20-wired|/etc/systemd/system/|/etc/(passwd|shadow|group|gshadow|hostname|subuid|subgid)-?$|/var/spool/mail/kim|ld.so.cache|\.cache$" || true; } > /out/removal.txt
    cat /out/removal.txt | head -60'
  cp "$R"/pkg/{remove.log,removal.txt} "$out/"; "${P[@]}" rmi -f mz-installed > /dev/null
  ;;
image)
  rm -f "$R/root.img"
  "${P[@]}" unshare bash -ec 'm=$('"$(printf '%q ' "${P[@]}")"' mount mz-arch); truncate -s 24G '"$R"'/root.img; mkfs.ext4 -q -F -L root -d "$m" '"$R"'/root.img; '"$(printf '%q ' "${P[@]}")"' umount mz-arch > /dev/null'
  du -h "$R/root.img"
  ;;
boot)
  scenario=${SCENARIO:-$here/arch-login.py}; W=${GUEST_W:-1920} H=${GUEST_H:-1080}; run=$out/boot-${W}x$H; [ ! -e "$run" ] || { echo "$run exists" >&2; exit 2; }
  mkdir -p "$run"; w=$(mktemp -d "$R/boot.XXXXXX"); pids=()
  trap '[ ${#pids[@]} = 0 ] || kill "${pids[@]}" 2>/dev/null || true; sleep 0.3; rm -rf -- "$w"' EXIT
  mkdir "$w/work"; cp --reflink=auto --sparse=always "$R/root.img" "$w/root.img"
  cat > "$w/work/loop.sh" <<'G'
journalctl -b -f -n all -o short-monotonic > /work/journal.log 2>&1 &
n=1
while sleep 0.05; do
  [ -f /work/cmd$n ] && { sh /work/cmd$n > /work/cmd$n.out 2>&1; : > /work/cmd$n.done; n=$((n+1)); }
done
G
  /usr/lib/virtiofsd --socket-path="$w/work.sock" --shared-dir="$w/work" --sandbox=none > "$run/virtiofsd.log" 2>&1 & pids+=($!)
  sleep 1; M=${GUEST_MEM:-10G}; mapfile -t smp < <("$repo/scripts/guest-cpus.sh")
  qemu-system-x86_64 -enable-kvm -cpu host "${smp[@]}" -m $M -object memory-backend-memfd,id=m,size=$M,share=on -numa node,memdev=m \
    -nodefaults -no-reboot -display none -device "VGA,edid=on,xres=$W,yres=$H,vgamem_mb=64" -serial "file:$run/serial.log" -qmp "unix:$w/qmp,server=on,wait=off" \
    -drive "file=$w/root.img,if=virtio,format=raw,cache=unsafe" -nic user,model=virtio-net-pci \
    -chardev socket,id=b,path="$w/work.sock" -device vhost-user-fs-pci,chardev=b,tag=work \
    -kernel "$R/pkg/vmlinuz" -initrd "$R/pkg/initramfs.img" \
    -append "root=/dev/vda rw console=ttyS0 loglevel=4 panic=-1 audit=0 video=${W}x$H" > "$run/qemu.log" 2>&1 & pids+=($!)
  status=0
  PYTHONPATH="$repo/mesmer-login/tests" timeout "${GUEST_TIMEOUT:-900}" python3 "$scenario" "$w/qmp" "$w/work" "$run" 2>&1 | tee "$run/result.txt" || status=$?
  cp "$w/work/journal.log" "$run/" 2>/dev/null || true
  for f in "$run"/*.ppm; do [ -e "$f" ] && magick "$f" -quality 88 "${f%.ppm}.jpg" && rm "$f"; done
  rm -rf "$run"/film*; trap - EXIT; kill "${pids[@]}" 2>/dev/null || true; rm -rf -- "$w"
  [ $status = 0 ] || exit $status
  ;;
clean) "${P[@]}" rm -af > /dev/null 2>&1 || true; "${P[@]}" unshare rm -rf "$R/store" "$R/run"; rm -rf "$R" ;;
*) echo "no stage $stage" >&2; exit 2 ;;
esac
done
