#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# The compositor on a real display driver without touching the display: a diskless guest with this machine's
# kernel, the kernel's virtual display (vkms, atomic, 60 Hz) and software rendering. Nothing needs root.
#
#   kms-guest-test.sh COMPOSITOR FRAME-PACING-CLIENT OUTDIR
#
# Needs KVM, qemu-system-x86_64, virtiofsd, a static busybox, seatd and wayland-info. The first three may be
# unpacked packages instead of installed ones: QEMU_ROOT=folder. LAVAPIPE=libvulkan_lvp.so adds vkcube, which
# paces its frames through Mesa with fifo, commit timing and tearing control.
# vkms has no variable refresh rate and no tearing flips; those need a real display.
set -euo pipefail
ALIVE='Testing the compositor in a guest'; . "$(dirname "$(readlink -f "$0")")/../packaging/arch-mesmerize/alive.sh"
comp=$(readlink -f "$1") client=$(readlink -f "$2") out=$(readlink -m "$3") r=${QEMU_ROOT:-}
[ ! -e "$out" ] || { echo "$out exists" >&2; exit 2; }
w=$(mktemp -d /dev/shm/kms-guest.XXXXXX); pids=()
trap '[ ${#pids[@]} = 0 ] || kill "${pids[@]}" 2>/dev/null || true; rm -rf -- "$w"' EXIT
mkdir -p "$out" "$w"/ini/{bin,dev,proc,sys,usr,etc,run,tmp,root,work,var}
cp "$r/usr/bin/busybox" "$w/ini/bin/"; ln -s busybox "$w/ini/bin/sh"
cp /etc/ld.so.cache /etc/passwd /etc/group /etc/nsswitch.conf "$w/ini/etc/"; cp -rL /etc/fonts "$w/ini/etc/"
cp "$comp" "$out/cosmic-comp"; cp "$client" "$out/client"
if [ -n "${LAVAPIPE:-}" ]; then
    cp "$LAVAPIPE" "$out/libvulkan_lvp.so"
    echo '{"ICD":{"api_version":"1.4.0","library_path":"/work/libvulkan_lvp.so"},"file_format_version":"1.0.1"}' > "$out/icd.json"
fi
cat > "$w/ini/init" <<'I'
#!/bin/sh
B=/bin/busybox
$B mount -t proc p /proc; $B mount -t sysfs s /sys; $B mount -t devtmpfs d /dev
$B mkdir -p /dev/shm /dev/pts; $B mount -t tmpfs t /dev/shm; $B mount -t devpts x /dev/pts
$B mount -t tmpfs t /run; $B mount -t tmpfs t /tmp
$B mount -t virtiofs -o ro usr /usr; $B mount -t virtiofs work /work
$B ln -s usr/lib /lib; $B ln -s usr/lib /lib64
export PATH=/usr/bin:/bin HOME=/root
$B sh /work/guest.sh > /work/guest.log 2>&1
$B sync; $B poweroff -f
I
chmod +x "$w/ini/init"
cat > "$out/guest.sh" <<'G'
/usr/lib/systemd/systemd-udevd --daemon
/usr/bin/modprobe vkms; udevadm trigger; udevadm settle -t 10; ls /dev/dri
export XDG_RUNTIME_DIR=/run/u LIBSEAT_BACKEND=seatd RUST_LOG=info LANG=en_US.UTF-8; mkdir -m700 /run/u
mkdir -p /root/.config/cosmic/net.mesmerize.Display/v1; echo true > /root/.config/cosmic/net.mesmerize.Display/v1/tearing
seatd -l error & sleep 1
dbus-run-session /work/cosmic-comp > /work/comp.log 2>&1 &
i=0; while [ $i -lt 40 ] && ! ls /run/u/wayland-*.lock >/dev/null 2>&1; do sleep 0.5; i=$((i+1)); done; sleep 3
export WAYLAND_DISPLAY=$(ls /run/u | grep -m1 -E '^wayland-[0-9]+$'); bad=0
wayland-info > /work/wayland-info.txt
for m in plain fifo timing hidden small; do echo "== $m"; timeout 60 /work/client $m || bad=1; done
if [ -f /work/icd.json ]; then
    export VK_DRIVER_FILES=/work/icd.json
    for m in 0 2; do echo "== vkcube, present mode $m"; WAYLAND_DEBUG=1 timeout 60 vkcube --wsi wayland --width 1024 --height 768 --present_mode $m --c 600 > /work/vkcube$m.log 2>&1 || bad=1
    grep -oE 'wp_(fifo|commit_timer|tearing_control|presentation_feedback)_?v?1?[@#][0-9]+\.[a-z_]+' /work/vkcube$m.log | sed 's/[@#][0-9]*//' | sort | uniq -c; done
fi
[ -n "$(pidof cosmic-comp)" ] || { echo "the compositor is gone"; bad=1; }
grep -q panicked /work/comp.log && bad=1
[ $bad = 0 ] && echo "KMS GUEST PASSED"
G
export LD_LIBRARY_PATH=${r:+$r/usr/lib}
i=0
for s in usr:/usr work:"$out"; do
    i=$((i+1)); "$r/usr/lib/virtiofsd" --socket-path="$w/${s%%:*}.sock" --shared-dir="${s#*:}" --sandbox=none > "$out/virtiofsd-$i.log" 2>&1 & pids+=($!)
done
(cd "$w/ini" && find . | cpio -o -H newc 2>/dev/null | gzip -1 > ../initrd)
sleep 1
timeout "${KMS_TIMEOUT:-300}" "$r/usr/bin/qemu-system-x86_64" ${r:+-L "$r/usr/share/qemu"} -enable-kvm -cpu host -smp 8 -m 4G \
    -object memory-backend-memfd,id=m,size=4G,share=on -numa node,memdev=m -nodefaults -nographic -no-reboot -monitor none -serial "file:$out/serial.log" \
    -chardev socket,id=a,path="$w/usr.sock" -device vhost-user-fs-pci,chardev=a,tag=usr \
    -chardev socket,id=b,path="$w/work.sock" -device vhost-user-fs-pci,chardev=b,tag=work \
    -kernel "/usr/lib/modules/$(uname -r)/vmlinuz" -initrd "$w/initrd" -append "console=ttyS0 loglevel=4 panic=-1"
rm -f "$out"/{cosmic-comp,client,libvulkan_lvp.so,icd.json}
cat "$out/guest.log"; grep -q '^KMS GUEST PASSED$' "$out/guest.log"
