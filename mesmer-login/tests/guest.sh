#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# A whole computer in memory that starts SDDM with this login screen; its display is filmed from outside.
#
#   guest.sh OVERLAY OUTDIR [SCENARIO]
#
# OVERLAY   a folder laid over this computer's /usr (read only) in the guest: OVERLAY/usr/bin/mesmer-login and so on
# SCENARIO  python file for drive.py (default login.py beside this)
# env: NEW=1 (nobody has logged in yet, no video), BREAK_COMP=1 (a compositor that ends at once), VIDEO (default: a counting test picture), LOGIN_ON=0 (start with the previous login screen), GUEST_CPUS, GUEST_W/H
# Needs KVM, qemu-system-x86_64, virtiofsd, busybox. Nothing touches this computer; its own files outside /usr are not
# seen, but for the settings files named below. Software rendering, a 60 Hz bochs display.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")"); over=$(readlink -f "$1"); out=$(readlink -m "$2"); scenario=$(readlink -f "${3:-$here/login.py}")
[ ! -e "$out" ] || { echo "$out exists" >&2; exit 2; }
W=${GUEST_W:-1280} H=${GUEST_H:-720}
w=$(mktemp -d /dev/shm/mz-guest.XXXXXX); pids=()
trap '[ ${#pids[@]} = 0 ] || kill "${pids[@]}" 2>/dev/null || true; sleep 0.3; rm -rf -- "$w"' EXIT
mkdir -p "$out" "$w"/work/{etc,home/.config/cosmic,home/Videos,home/.local/state/mesmer-login} "$w"/ini/{bin,dev,proc,sys,new}
cp -r "$over" "$w/work/over"
E=$w/work/etc
for f in pam.d security nsswitch.conf login.defs profile profile.d bash.bashrc shells fonts ld.so.cache locale.conf localtime vconsole.conf dbus-1 environment os-release xdg/menus; do
  [ -e "/etc/$f" ] && { mkdir -p "$E/$(dirname "$f")"; cp -rL "/etc/$f" "$E/$f" 2>/dev/null || true; }
done
mkdir -p "$E/sddm.conf.d"; cp /etc/sddm.conf.d/10-*.conf "$E/sddm.conf.d/"
[ "${LOGIN_ON:-1}" = 0 ] || cp "$over/usr/share/mesmer-login/sddm.conf" "$E/sddm.conf.d/20-mesmer-login.conf"
awk -F: '$3 < 1000 || $3 > 60000' /etc/passwd > "$E/passwd"; echo 'kim:x:1000:1000:Kim:/home/kim:/bin/bash' >> "$E/passwd"
awk -F: '{print $1":"$2":"$3":"}' /etc/group | grep -v ':1000:' > "$E/group"; echo 'kim:x:1000:' >> "$E/group"
{ awk -F: '$1 != "kim" {print $1":!*:20000::::::"}' "$E/passwd"; echo "kim:$(openssl passwd -6 test):20000:0:99999:7:::"; } > "$E/shadow"
echo 0123456789abcdef0123456789abcdef > "$E/machine-id"; echo guest > "$E/hostname"; echo RUST_LOG=warn,cosmic_comp=info >> "$E/environment"
for d in com.system76.CosmicPanel com.system76.CosmicPanel.Panel com.system76.CosmicPanel.Dock com.system76.CosmicTheme.Dark com.system76.CosmicTheme.Mode com.system76.CosmicAppletTime net.mesmerize.Glass; do
  cp -r "$HOME/.config/cosmic/$d" "$w/work/home/.config/cosmic/" 2>/dev/null || true
done
if [ -n "${VIDEO:-}" ]; then cp "$VIDEO" "$w/work/home/Videos/video.mp4"
else ffmpeg -v error -f lavfi -i "testsrc2=size=${W}x$H:rate=30" -t 40 -c:v libx264 -preset veryfast -g 30 -pix_fmt yuv420p "$w/work/home/Videos/video.mp4"; fi
chmod o+r "$w/work/home/Videos/video.mp4"
[ -z "${BREAK_COMP:-}" ] || printf '#!/bin/sh\nexit 1\n' > "$w/work/over/usr/lib/cosmic-hdr/cosmic-comp"
[ -n "${NEW:-}" ] || echo /home/kim/Videos/video.mp4 > "$w/work/home/.local/state/mesmer-login/wallpaper"
cp /usr/bin/busybox "$w/ini/bin/"; ln -s busybox "$w/ini/bin/sh"
cat > "$w/ini/init" <<'I'
#!/bin/sh
B=/bin/busybox
$B mount -t proc p /proc; $B mount -t sysfs s /sys; $B mount -t devtmpfs d /dev
$B mount -t tmpfs -o mode=755 root /new; cd /new
$B mkdir -p lower usr up dev proc sys run tmp var/lib/sddm root home work etc mnt
$B mount -t virtiofs work work
$B mount -t virtiofs -o ro usr lower
$B ln -s /new/lower/lib /lib; $B ln -s /new/lower/lib /lib64
LD_LIBRARY_PATH=/new/lower/lib /new/lower/bin/modprobe overlay
$B rm /lib /lib64
$B mount -t tmpfs -o mode=755 up up; $B mkdir up/u up/w
$B mount -t overlay -o lowerdir=lower,upperdir=up/u,workdir=up/w o usr
for l in bin sbin lib lib64; do $B ln -s usr/${l#s} $l; done; $B rm sbin lib64; $B ln -s usr/bin sbin; $B ln -s usr/lib lib64
$B cp -r work/over/usr/. usr/
$B cp -r work/etc/. etc/; $B chmod 600 etc/shadow; $B chmod 1777 tmp
$B cp -r work/home home/kim; $B chown -R 1000:1000 home/kim; $B chmod 700 home/kim
$B chown -R 947:947 var/lib/sddm; $B chmod 750 var/lib/sddm
[ -f work/home/.local/state/mesmer-login/wallpaper ] && $B printf '[Last]\nSession=/usr/share/wayland-sessions/cosmic.desktop\nUser=kim\n' > var/lib/sddm/state.conf; $B chown -R 947:947 var/lib/sddm
$B mkdir -p etc/systemd/system/graphical.target.wants etc/systemd/user
$B ln -s /usr/lib/systemd/system/sddm.service etc/systemd/system/display-manager.service
$B ln -s /usr/lib/systemd/system/graphical.target etc/systemd/system/default.target
for u in mesmerize-boot-modules.service systemd-resolved.service systemd-timesyncd.service systemd-homed.service ldconfig.service systemd-hwdb-update.service systemd-journal-catalog-update.service systemd-update-done.service bluetooth.service; do $B ln -s /dev/null etc/systemd/system/$u; done
$B mkdir -p etc/systemd/user/graphical-session.target.wants; $B ln -s /usr/lib/systemd/user/cosmic-ext-flux-daemon.service etc/systemd/user/graphical-session.target.wants/
$B printf '[Service]\nExecStart=/bin/sh /work/loop.sh\n' > etc/systemd/system/loop.service
$B ln -s ../loop.service etc/systemd/system/graphical.target.wants/loop.service
$B umount /proc; $B umount /sys; $B mount --move /dev dev
exec $B switch_root /new /usr/lib/systemd/systemd
I
chmod +x "$w/ini/init"
cat > "$w/work/loop.sh" <<'G'
# runs what drive.py asks for, and keeps the journal outside
journalctl -b -f -n all -o short-monotonic > /work/journal.log 2>&1 &
n=1
while sleep 0.05; do
  [ -f /work/cmd$n ] && { sh /work/cmd$n > /work/cmd$n.out 2>&1; : > /work/cmd$n.done; n=$((n+1)); }
done
G
i=0
for s in "usr:/usr:--readonly" "work:$w/work:"; do
  IFS=: read -r tag dir opt <<< "$s"
  /usr/lib/virtiofsd --socket-path="$w/$tag.sock" --shared-dir="$dir" --sandbox=none $opt > "$out/virtiofsd-$tag.log" 2>&1 & pids+=($!)
done
(cd "$w/ini" && find . | cpio -o -H newc 2>/dev/null | gzip -1 > ../initrd)
sleep 1
M=${GUEST_MEM:-6G}
mapfile -t smp < <("$here/../../scripts/guest-cpus.sh")
qemu-system-x86_64 -enable-kvm "${smp[@]}" -m $M -object memory-backend-memfd,id=m,size=$M,share=on -numa node,memdev=m \
  -nodefaults -no-reboot -display none -device "VGA,edid=on,xres=$W,yres=$H,vgamem_mb=64" -serial "file:$out/serial.log" -qmp "unix:$w/qmp,server=on,wait=off" \
  -chardev socket,id=a,path="$w/usr.sock" -device vhost-user-fs-pci,chardev=a,tag=usr \
  -chardev socket,id=b,path="$w/work.sock" -device vhost-user-fs-pci,chardev=b,tag=work \
  -kernel "/usr/lib/modules/$(uname -r)/vmlinuz" -initrd "$w/initrd" \
  -append "console=ttyS0 loglevel=4 panic=-1 audit=0 systemd.show_status=0 video=${W}x$H ${GUEST_APPEND:-}" > "$out/qemu.log" 2>&1 & q=$!; pids+=($q)
status=0
PYTHONPATH="$here" timeout "${GUEST_TIMEOUT:-300}" python3 "$scenario" "$w/qmp" "$w/work" "$out" || status=$?
cp "$w/work/journal.log" "$out/" 2>/dev/null || true
exit $status
