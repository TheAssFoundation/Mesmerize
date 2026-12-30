#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# The release test for Fedora and Ubuntu, as arch-guest.sh is for Arch: a clean system (the official container image,
# updated from its own repositories, with its own kernel, SDDM and a new user) installs the one package, is started as
# a whole computer, logs in to Mesmerize, fetches AMD's library, locks and unlocks, tries the login screen and removes
# everything again.
#
#   foreign-guest.sh fedora|ubuntu RELEASE_DIR OUTDIR [STAGE...]    stages: install remove image boot (default: all); clean
#
# RELEASE_DIR/SYSTEM holds the .rpm or .deb (packaging/release/foreign/pack.sh). Everything else is in RAM
# (/dev/shm/mz-rel-SYSTEM, shared with the build). Runs on the desktop (podman, KVM); touches nothing of this
# computer's system. Fedora's login screen is SDDM with its Wayland greeter, as Fedora ships it (FEDORA_GREETER='sddm-x11
# xorg-x11-server-Xorg xorg-x11-drv-libinput' for the old X11 one: there Xorg hung in 2 of 6 logouts, 29 Dec 2026).
# SELINUX=1 (Fedora): one more start before the test labels every file, then the test runs enforcing.
# Written with AI assistance (Claude).
set -euo pipefail
sys=${1:?fedora or ubuntu}; here=$(dirname "$(readlink -f "$0")"); repo=$(readlink -f "$here/../../.."); rel=$(readlink -f "$2"); out=$(readlink -m "$3"); shift 3
R=/dev/shm/mz-rel-$sys; mkdir -p "$R"/{store,run,test} "$out"
[ "$(findmnt -T "$R" -n -o FSTYPE)" = tmpfs ] || { echo "$R is not in RAM" >&2; exit 2; }
P=(podman --root "$R/store" --runroot "$R/run"); c=mz-$sys-test
case $sys in
  fedora) IMG=registry.fedoraproject.org/fedora:45; pkg=$(ls "$rel/$sys"/mesmerize-desktop-*.rpm) ;;
  ubuntu) IMG=docker.io/library/ubuntu:26.10; pkg=$(ls "$rel/$sys"/mesmerize-desktop_*.deb) ;;
  *) echo "no system $sys" >&2; exit 2 ;;
esac
cp "$pkg" "$R/test/"
# the same for both: a user, SDDM with Mesmerize as the session to offer, the way in for the test's commands
COMMON='
useradd -m kim 2> /dev/null || useradd -m -s /bin/bash kim; echo kim:test | chpasswd; echo root:test | chpasswd
systemctl enable sddm.service > /dev/null 2>&1; systemctl set-default graphical.target > /dev/null 2>&1
systemctl mask systemd-firstboot.service > /dev/null 2>&1
echo mesmerize-test > /etc/hostname; echo "work /work virtiofs defaults,nofail 0 0" >> /etc/fstab; mkdir -p /work
printf "[Match]\nName=en*\n[Network]\nDHCP=yes\n" > /etc/systemd/network/20-wired.network
systemctl enable systemd-networkd.service systemd-resolved.service > /dev/null 2>&1 || true
printf "[Unit]\nAfter=work.mount\n[Service]\nExecStart=/bin/sh /work/loop.sh\n[Install]\nWantedBy=multi-user.target\n" > /etc/systemd/system/loop.service
systemctl enable loop.service > /dev/null 2>&1
mkdir -p /var/lib/sddm; printf "[Last]\nSession=/usr/share/wayland-sessions/cosmic.desktop\nUser=kim\n" > /var/lib/sddm/state.conf; chown -R sddm:sddm /var/lib/sddm
'
FILES='find / -xdev \( -path /proc -o -path /sys -o -path /dev -o -path /run -o -path /tmp -o -path /out -o -path /var/cache -o -path /var/log -o -path /var/lib/rpm -o -path /var/lib/dnf -o -path /var/lib/dpkg -o -path /var/lib/apt -o -path /usr/lib/sysimage -o -path /root \) -prune -o -print | sort'
[ $# -gt 0 ] || set -- install remove image boot
for stage; do
echo "=== $sys $stage $(date +%T)"
case $sys-$stage in
fedora-install)
  "${P[@]}" rm -f $c > /dev/null 2>&1 || true
  "${P[@]}" run --name $c --pull=newer -v "$R/test:/out" $IMG bash -ec '
    dnf -y -q upgrade > /out/install-base.log 2>&1
    dnf -y -q install kernel-core kernel-modules-core dracut sddm '"${FEDORA_GREETER:-sddm-wayland-generic}"' mesa-dri-drivers mesa-vulkan-drivers \
      google-noto-sans-fonts systemd-networkd systemd-resolved passwd sudo util-linux selinux-policy-targeted policycoreutils glibc-gconv-extra >> /out/install-base.log 2>&1
    rpm -qa --qf "%{name}\n" | sort > /root/packages-before.txt; '"$FILES"' > /root/files-before.txt
    dnf -y install /out/mesmerize-desktop-*.rpm > /out/install.log 2>&1 || { tail -40 /out/install.log; exit 1; }
    tail -24 /out/install.log
    rpm -qa --qf "%{name}\n" | sort > /root/packages-after.txt
    '"$COMMON"'
    k=$(ls /usr/lib/modules | head -1)
    dracut --force --no-hostonly --add-drivers "virtio_blk virtio_pci virtio_net ext4 virtiofs bochs" /boot/initramfs-test.img "$k" > /out/initramfs.log 2>&1 || tail -5 /out/initramfs.log
    cp /usr/lib/modules/$k/vmlinuz /out/vmlinuz; cp /boot/initramfs-test.img /out/initramfs.img; chmod a+r /out/vmlinuz /out/initramfs.img; cp /root/packages-*.txt /out/
    echo "packages before $(wc -l < /root/packages-before.txt), after $(wc -l < /root/packages-after.txt)"'
  ;;
ubuntu-install)
  "${P[@]}" rm -f $c > /dev/null 2>&1 || true
  "${P[@]}" run --name $c --pull=newer -e DEBIAN_FRONTEND=noninteractive -e UBUNTU_GREETER="${UBUNTU_GREETER-}" -v "$R/test:/out" $IMG bash -ec '
    apt-get update -qq; apt-get -y -qq dist-upgrade > /out/install-base.log 2>&1
    apt-get install -y -qq --no-install-recommends linux-image-generic initramfs-tools systemd-sysv systemd-resolved dbus udev sudo kmod \
      sddm xserver-xorg-core xserver-xorg-input-libinput xserver-xorg-video-fbdev libgl1-mesa-dri mesa-vulkan-drivers fonts-noto-core passwd ca-certificates >> /out/install-base.log 2>&1
    # What every installed Ubuntu has and this bare image lacks: packages that the ones above recommend or suggest. apt keeps
    # such a package when it came with something else (29 stayed after the removal on 29 Dec 2026, none of them ours), and
    # purging "locales" takes /etc/default/locale with it. With them in the base the removal check sees only what is ours.
    apt-get install -y -qq --no-install-recommends locales bash-completion bsdextrautils dbus-user-session dmsetup fonts-urw-base35 libnss-systemd libpam-systemd \
      libglib2.0-data qt6-svg-plugins libgcrypt20 libgpg-error-l10n libgpm2 ${UBUNTU_GREETER-} psmisc tpm-udev xdg-user-dirs xfonts-utils libcryptsetup12 libbpf1 libtss2-esys-3.0.2-0t64 libtss2-rc0t64 \
      libtss2-tcti-cmd0t64 libtss2-tcti-device0t64 libtss2-tcti-mssim0t64 libtss2-tcti-swtpm0t64 >> /out/install-base.log 2>&1
    # UBUNTU_GREETER=weston tries the Wayland greeter of SDDM as in the Fedora test: in this bare system it drew nothing (29 Dec 2026),
    # so the default is the X11 greeter that the sddm package of Ubuntu uses
    [ -z "${UBUNTU_GREETER-}" ] || { mkdir -p /etc/sddm.conf.d; printf "[General]\nDisplayServer=wayland\n[Wayland]\nCompositorCommand=weston --shell=kiosk\n" > /etc/sddm.conf.d/10-wayland.conf; }
    dpkg-query -W -f "\${Package}\n" | sort > /root/packages-before.txt; '"$FILES"' > /root/files-before.txt
    apt-get install -y /out/mesmerize-desktop_*.deb > /out/install.log 2>&1 || { tail -40 /out/install.log; exit 1; }
    tail -24 /out/install.log
    dpkg-query -W -f "\${Package}\n" | sort > /root/packages-after.txt
    '"$COMMON"'
    k=$(ls /usr/lib/modules | head -1)
    printf "virtio_blk\nvirtio_pci\nvirtio_net\next4\nvirtiofs\nbochs\n" >> /etc/initramfs-tools/modules
    update-initramfs -c -k "$k" > /out/initramfs.log 2>&1 || update-initramfs -u -k "$k" >> /out/initramfs.log 2>&1 || tail -5 /out/initramfs.log
    cp /boot/vmlinuz-$k /out/vmlinuz; cp /boot/initrd.img-$k /out/initramfs.img; chmod a+r /out/vmlinuz /out/initramfs.img; cp /root/packages-*.txt /out/
    echo "packages before $(wc -l < /root/packages-before.txt), after $(wc -l < /root/packages-after.txt)"'
  ;;
*-remove)   # in a copy of the installed system: everything that came goes, nothing else changes
  "${P[@]}" commit -q $c $c-installed > /dev/null
  case $sys in
    fedora) gone='dnf -y remove mesmerize-desktop'; list='rpm -qa --qf "%{name}\n"' ;;
    ubuntu) gone='apt-get -y purge mesmerize-desktop && apt-get -y autoremove --purge'; list='dpkg-query -W -f "\${Package}\n"' ;;
  esac
  "${P[@]}" run --rm -e DEBIAN_FRONTEND=noninteractive -v "$R/test:/out" $c-installed bash -ec '
    { '"$gone"'; } > /out/remove.log 2>&1 || { tail -30 /out/remove.log; exit 1; }
    tail -4 /out/remove.log
    '"$list"' | sort > /root/packages-removed.txt; '"$FILES"' > /root/files-removed.txt
    { echo "packages that differ from before the install:"; diff /root/packages-before.txt /root/packages-removed.txt || true
      echo "files that differ from before the install (< gone, > new), apart from the test user and the guest setup:"
      diff /root/files-before.txt /root/files-removed.txt | grep "^[<>]" | grep -vE "/home/kim|/var/lib/sddm|loop.service|initramfs-test|initrd.img|/work$|20-wired|/etc/systemd/system/|/etc/(passwd|shadow|group|gshadow|hostname|subuid|subgid|fstab)-?$|/var/spool/mail/kim|ld.so.cache|\.cache$|/etc/initramfs-tools/modules" || true; } > /out/removal.txt
    head -70 /out/removal.txt'
  "${P[@]}" rmi -f $c-installed > /dev/null
  ;;
*-image)
  rm -f "$R/root.img"
  "${P[@]}" unshare bash -ec 'm=$('"$(printf '%q ' "${P[@]}")"' mount '$c'); truncate -s 24G '"$R"'/root.img; mkfs.ext4 -q -F -L root -d "$m" '"$R"'/root.img; '"$(printf '%q ' "${P[@]}")"' umount '$c' > /dev/null'
  du -h "$R/root.img"
  "${P[@]}" rm -f $c > /dev/null    # the drive has it all; the container's copy would only fill the RAM folder
  ;;
*-boot)
  scenario=${SCENARIO:-$here/foreign-login.py}; W=${GUEST_W:-1920} H=${GUEST_H:-1080}; run=$out/boot-${W}x$H; [ ! -e "$run" ] || { echo "$run exists" >&2; exit 2; }
  mkdir -p "$run"; w=$(mktemp -d "$R/boot.XXXXXX"); pids=()
  trap '[ ${#pids[@]} = 0 ] || kill "${pids[@]}" 2>/dev/null || true; sleep 0.3; rm -rf -- "$w"' EXIT
  mkdir "$w/work"; cp --sparse=always "$R/root.img" "$w/root.img"
  cat > "$w/work/loop.sh" <<'G'
journalctl -b -f -n all -o short-monotonic > /work/journal.log 2>&1 &
n=1
while sleep 0.05; do
  [ -f /work/cmd$n ] && { sh /work/cmd$n > /work/cmd$n.out 2>&1; : > /work/cmd$n.done; n=$((n+1)); }
done
G
  /usr/lib/virtiofsd --socket-path="$w/work.sock" --shared-dir="$w/work" --sandbox=none > "$run/virtiofsd.log" 2>&1 & pids+=($!)
  sleep 1; M=${GUEST_MEM:-10G}; mapfile -t smp < <("$repo/scripts/guest-cpus.sh")
  guest() {   # guest SERIAL-LOG KERNEL-ARGUMENTS...
    local log=$1; shift
    ${GUEST_LIMIT:+timeout "$GUEST_LIMIT"} qemu-system-x86_64 -enable-kvm -cpu host "${smp[@]}" -m $M -object memory-backend-memfd,id=m,size=$M,share=on -numa node,memdev=m \
      -nodefaults -no-reboot -display none -device "VGA,edid=on,xres=$W,yres=$H,vgamem_mb=64" -serial "file:$log" -qmp "unix:$w/qmp,server=on,wait=off" \
      -drive "file=$w/root.img,if=virtio,format=raw,cache=unsafe" -nic user,model=virtio-net-pci \
      -chardev socket,id=b,path="$w/work.sock" -device vhost-user-fs-pci,chardev=b,tag=work \
      -kernel "$R/test/vmlinuz" -initrd "$R/test/initramfs.img" \
      -append "root=/dev/vda rw console=ttyS0 loglevel=4 panic=-1 audit=0 video=${W}x$H $*"
  }
  se='selinux=0'
  if [ "$sys" = fedora ] && [ -n "${SELINUX:-}" ]; then
    echo "    labelling every file for SELinux (one start that ends by itself)"
    GUEST_LIMIT=900 guest "$run/serial-relabel.log" selinux=1 enforcing=0 autorelabel=1 > "$run/qemu-relabel.log" 2>&1 || echo "    the labelling start did not end by itself"
    grep -a -i -E "relabel" "$run/serial-relabel.log" | tail -3 | cut -c1-160
    se='selinux=1 enforcing=1'; rm -f "$w/qmp"
    # virtiofsd ends with the guest it served: a new one for the test's start
    rm -f "$w/work.sock"; /usr/lib/virtiofsd --socket-path="$w/work.sock" --shared-dir="$w/work" --sandbox=none >> "$run/virtiofsd.log" 2>&1 & pids+=($!); sleep 1
    rm -f "$w"/work/cmd* "$w/work/journal.log"
  fi
  echo "    kernel arguments for the test: $se" | tee "$run/result.txt"
  guest "$run/serial.log" $se > "$run/qemu.log" 2>&1 & pids+=($!)
  status=0
  MZ_SYSTEM=$sys PYTHONPATH="$repo/mesmer-login/tests" timeout "${GUEST_TIMEOUT:-900}" python3 "$scenario" "$w/qmp" "$w/work" "$run" 2>&1 | tee -a "$run/result.txt" || status=$?
  cp "$w/work/journal.log" "$run/" 2>/dev/null || true
  for f in "$run"/*.ppm; do [ -e "$f" ] && magick "$f" -quality 88 "${f%.ppm}.jpg" && rm "$f"; done
  trap - EXIT; kill "${pids[@]}" 2>/dev/null || true; rm -rf -- "$w"
  [ $status = 0 ] || exit $status
  ;;
*-clean) "${P[@]}" rm -f $c > /dev/null 2>&1 || true; rm -rf "$R/test" "$R/root.img" ;;
*) echo "no stage $stage" >&2; exit 2 ;;
esac
[ ! -d "$R/test" ] || cp "$R"/test/*.log "$R"/test/*.txt "$out/" 2>/dev/null || true
done
