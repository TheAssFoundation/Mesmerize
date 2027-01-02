#!/bin/bash
# tests/vm/run.sh PACKAGES OUT : (PACKAGES: a folder with the two built packages) Mesmer Mode on a throwaway computer with a login of its own, a fake game and a fake
# compile. Needs podman, KVM, qemu and virtiofsd, so it runs on the desktop; everything is in RAM and gone afterwards, and nothing of
# this computer is touched. Run it in a capped scope. KEEP=1 keeps the disk for the next run; LOGINS=20 logs in that often
# and starts a game at once.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")"); mode=$here/../..; packages=$(readlink -f "$1"); out=$(readlink -m "$2"); R=/dev/shm/mesmer-mode-vm
mkdir -p "$R/store" "$R/run" "$out"; [ "$(findmnt -T "$R" -n -o FSTYPE)" = tmpfs ] || exit 2
P=(podman --root "$R/store" --runroot "$R/run"); pids=()
trap '[ ${#pids[@]} = 0 ] || kill "${pids[@]}" 2>/dev/null || true; [ -n "${KEEP:-}" ] || { podman unshare rm -rf "$R/store"; rm -rf -- "$R"; }' EXIT
if [ ! -f "$R/root.img" ]; then
  "${P[@]}" run --name mm --pull=newer -v "$R:/out" docker.io/library/archlinux:latest bash -ec '
    printf "[multilib]\nInclude = /etc/pacman.d/mirrorlist\n" >> /etc/pacman.conf
    pacman -Syu --noconfirm --needed linux mkinitcpio lib32-dbus lib32-gcc-libs > /out/install.log 2>&1
    useradd -m kim; systemctl mask systemd-firstboot.service systemd-networkd-wait-online.service >/dev/null 2>&1
    mkdir -p /work; echo "work /work virtiofs defaults 0 0" >> /etc/fstab
    printf "[Unit]\nAfter=work.mount multi-user.target\nRequires=work.mount\n[Service]\nExecStart=/bin/bash /work/inside.sh\nExecStopPost=/usr/bin/systemctl poweroff --no-block\n[Install]\nWantedBy=graphical.target\n" > /etc/systemd/system/inside.service
    systemctl enable inside.service >/dev/null 2>&1; systemctl set-default graphical.target >/dev/null 2>&1
    printf "MODULES=(virtio_blk virtio_pci ext4 virtiofs)\nHOOKS=(base udev modconf block filesystems fsck)\n" > /etc/mk.conf
    k=$(ls /usr/lib/modules | head -1); mkinitcpio -c /etc/mk.conf -k "$k" -g /out/initramfs.img > /out/mkinitcpio.log 2>&1 || true; cp "/usr/lib/modules/$k/vmlinuz" /out/; rm -rf /var/cache/pacman/pkg/*'
  "${P[@]}" unshare bash -ec 'm=$('"$(printf '%q ' "${P[@]}")"' mount mm); truncate -s 8G '"$R"'/new.img; mkfs.ext4 -q -F -L root -d "$m" '"$R"'/new.img; '"$(printf '%q ' "${P[@]}")"' umount mm >/dev/null'
  mv "$R/new.img" "$R/root.img"
fi
w=$R/work; rm -rf "$w"; mkdir -p "$w"; cp "$here/inside.sh" "$mode/../mesmerize-tuning/delegate.conf" "$packages"/{,lib32-}mesmer-mode-[0-9]*.pkg.tar.zst "$w/"; gcc -O1 -pthread -static -o "$w/fake-game" "$here/fake-game.c"
bsdtar -xf "$w"/mesmer-mode-[0-9]*.pkg.tar.zst -C "$w" --strip-components 2 usr/include/gamemode_client.h; gcc -I"$w" -o "$w/client64" "$here/gamemode-client.c"; gcc -m32 -I"$w" -o "$w/client32" "$here/gamemode-client.c"
gcc -O1 -o "$w/pretend" "$here/pretend.c" -lsystemd
echo "${LOGINS:-0}" > "$w/logins"
processor() { # DIR SIZE-OF-0-3 SIZE-OF-4-7
  for c in $(seq 0 7); do d=$w/$1/devices/system/cpu/cpu$c/cache/index3; mkdir -p "$d"; echo 3 > "$d/level"; [ "$c" -lt 4 ] && { echo 0-3 > "$d/shared_cpu_list"; echo "$2" > "$d/size"; } || { echo 4-7 > "$d/shared_cpu_list"; echo "$3" > "$d/size"; }; done
  echo 0-7 > "$w/$1/devices/system/cpu/online"
}
processor sys 98304K 32768K; processor same 32768K 32768K
cp --sparse=always "$R/root.img" "$R/run.img"
/usr/lib/virtiofsd --socket-path="$R/work.sock" --shared-dir="$w" --sandbox=none > "$out/virtiofsd.log" 2>&1 & pids+=($!); sleep 1
timeout "${GUEST_TIMEOUT:-400}" qemu-system-x86_64 -enable-kvm -cpu host -smp 8 -m 3G -object memory-backend-memfd,id=m,size=3G,share=on -numa node,memdev=m \
  -nodefaults -display none -no-reboot -serial "file:$out/serial.log" -drive "file=$R/run.img,if=virtio,format=raw,cache=unsafe" -nic none \
  -chardev socket,id=b,path="$R/work.sock" -device vhost-user-fs-pci,chardev=b,tag=work -kernel "$R/vmlinuz" -initrd "$R/initramfs.img" \
  -append "root=/dev/vda rw console=ttyS0 loglevel=4 audit=0" || echo "the guest did not finish"
cp "$w"/{result.txt,service.log,slow.*} "$out/" 2>/dev/null || true; cat "$out/result.txt"; grep -q ", 0 wrong" "$out/result.txt"
