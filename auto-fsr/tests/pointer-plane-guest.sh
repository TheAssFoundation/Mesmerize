#!/bin/bash
# kite-guest.sh COMPOSITOR OUT [CURSOR_THEME_DIR]: the pointer on the cursor plane of a pretended HDR output, in a guest with the kernel's virtual display.
# What goes on the plane is written out by the debug build (COSMIC_HDR_CURSOR_DUMP) and collected after each step.
set -euo pipefail; comp=$(readlink -f "$1"); rm -rf "$2"; mkdir -p "$2"; out=$(readlink -f "$2"); w=$(mktemp -d /dev/shm/kite.XXXXXX); pids=()
trap '[ ${#pids[@]} = 0 ] || kill "${pids[@]}" 2>/dev/null || true; rm -rf -- "$w"' EXIT
mkdir -p "$w"/ini/{bin,dev,proc,sys,usr,etc,run,tmp,root,work,var}; cp /usr/bin/busybox "$w/ini/bin/"; ln -s busybox "$w/ini/bin/sh"
cp /etc/ld.so.cache "$w/ini/etc/"; printf 'root:x:0:0:root:/root:/bin/sh\nmessagebus:x:81:81::/:/bin/false\nnobody:x:65534:65534:nobody:/:/bin/false\n' > "$w/ini/etc/passwd"
printf 'root:x:0:\nseat:x:975:\ninput:x:994:\nvideo:x:985:\nrender:x:989:\nmessagebus:x:81:\n' > "$w/ini/etc/group"; echo 'passwd: files
group: files
hosts: files' > "$w/ini/etc/nsswitch.conf"; cp -rL /etc/fonts "$w/ini/etc/" 2>/dev/null || true
cp "$comp" "$out/cosmic-comp"; cp -rL "$3" "$out/theme"; cp /home/gamer/Documents/Mesmerize/upstream/cosmic-hdr/tools/uinput-mouse.py "$out/"; cp -L /home/gamer/Documents/Mesmerize/upstream/libdisplay-info-0.3-prefix/lib/libdisplay-info.so* "$out/"
python3 - "$out" <<'P'
import sys,numpy as np; from PIL import Image
o=sys.argv[1]; W,H=1920,1080; y,x=np.mgrid[0:H,0:W]
a=np.zeros((H,W,3),np.uint8); a[...,0]=np.where((x//24)%2,230,40); a[...,1]=np.where((y//24)%2,200,60); a[...,2]=120  # squares, so bending shows
Image.fromarray(a).save(o+"/a.png"); Image.fromarray(255-a).save(o+"/b.png")
P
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
echo "SC=${SC:-1.4}" > "$out/env"
cat > "$out/guest.sh" <<'G'
. /work/env
/usr/lib/systemd/systemd-udevd --daemon
/usr/bin/modprobe uinput; /usr/bin/modprobe vkms; mkdir -p -m1777 /tmp/.X11-unix; udevadm trigger; udevadm settle -t 10; ls /dev/dri /dev/uinput
C=/root/.config/cosmic; export XDG_RUNTIME_DIR=/run/u LIBSEAT_BACKEND=seatd LANG=en_US.UTF-8 LD_LIBRARY_PATH=/work RUST_LOG=info; mkdir -m700 /run/u
mkdir -p /root/.icons $C/net.mesmerize.Glass/v1 $C/com.system76.CosmicComp/v1 $C/com.system76.CosmicTk/v1 $C/com.system76.CosmicTheme.Dark/v1; cp -r /work/theme /root/.icons/MineralKiteMesh
export XCURSOR_THEME=MineralKiteMesh XCURSOR_SIZE=32 XCURSOR_PATH=/root/.icons:/usr/share/icons COSMIC_HDR_PRETEND=1 COSMIC_HDR_CURSOR_DUMP=/run/dump; mkdir /run/dump
G=$C/net.mesmerize.Glass/v1; put() { echo "$2" > $G/.t; mv $G/.t $G/$1; }
put cursor_plane true; put material '"liquid"'; put refraction 0.3
echo '{"Virtual-1":(enabled:true,sdr_brightness_nits:200,peak_nits:1000,sdr_gamut_wideness:0,force:true)}' > $C/com.system76.CosmicComp/v1/hdr_outputs
echo '(idle_timeout:None,fullscreen_idle_timeout:None,while_typing:false,after_touch:false)' > $C/com.system76.CosmicComp/v1/cursor_hide
seatd -l error & sleep 1
dbus-run-session /work/cosmic-comp > /work/comp.log 2>&1 &
i=0; while [ $i -lt 60 ] && ! ls /run/u/wayland-*.lock >/dev/null 2>&1; do sleep 0.5; i=$((i+1)); done; sleep 4
export WAYLAND_DISPLAY=$(ls /run/u | grep -m1 -E '^wayland-[0-9]+$'); cosmic-randr list | head -12
python3 /work/uinput-mouse.py ${MOUSE:-sleep=2 300,200 sleep=30 40,0 sleep=2 0,60 sleep=2 25,25 sleep=60} > /work/mouse.log 2>&1 &
grab() { sleep 1.5; mkdir -p /work/g/$1; mv /run/dump/* /work/g/$1/ 2>/dev/null; cosmic-screenshot --interactive=false --modal=false --notify=false --save-dir /work/g/$1 > /dev/null 2>&1; grep -c 'encoded for the cursor' /work/comp.log; ls /work/g/$1; }
mpv --no-config --cursor-autohide=no --vo=wlshm --fs --image-display-duration=inf --osd-level=0 --input-ipc-server=/run/m /work/a.png > /work/mpv.log 2>&1 &
sleep 10; for q in $(pidof cosmic-comp); do [ "$(cat /proc/$q/comm)" = cosmic-comp ] && echo $q > /run/pid; done; cat /run/pid
echo "== glass over a"; grab a
echo "== the picture under it changes, pointer still"; python3 -c 'import socket;s=socket.socket(socket.AF_UNIX);s.connect("/run/m");s.sendall(b"loadfile /work/b.png\n");s.recv(999)'; grab b
for m in pumice labradorite slime; do put material "\"$m\""; echo "== $m"; grab $m; done; put material '"liquid"'; put cursor_glass false; echo "== glass off"; grab off; put cursor_glass true; sleep 1
rm -f /run/dump/*; p=$(cat /run/pid); a=$(cut -d" " -f14 /proc/$p/stat); sleep 3; b=$(cut -d" " -f14 /proc/$p/stat); echo "at rest: $((b-a)) ticks in 3 s; files written anew: $(ls /run/dump | wc -l)"
put cursor_plane false; echo "== in the frame"; grab frame
cosmic-randr mode Virtual-1 1920 1080 --scale ${SC:-1.4}; cosmic-randr list | head -12; put cursor_plane true; sleep 1; rm -f /run/dump/*; put refraction 0.1; grab scale14low; put refraction 0.3; grab scale14
cat /sys/kernel/debug/dri/*/state 2>/dev/null | head -5; mount -t debugfs d /sys/kernel/debug; cat /sys/kernel/debug/dri/*/state | grep -A14 "^plane" > /work/planes.txt
[ -n "$(pidof cosmic-comp)" ] || echo "THE COMPOSITOR IS GONE"; echo "panics: $(grep -c panicked /work/comp.log)"; echo END TEST
G
i=0; for s in usr:/usr work:"$out"; do i=$((i+1)); /usr/lib/virtiofsd --socket-path="$w/${s%%:*}.sock" --shared-dir="${s#*:}" --sandbox=none > "$out/virtiofsd-$i.log" 2>&1 & pids+=($!); done
(cd "$w/ini" && find . | cpio -o -H newc 2>/dev/null | gzip -1 > ../initrd); sleep 1
mapfile -t smp < <(GUEST_CPUS=${ASSCODE_JOBS:-8} /home/gamer/Documents/Mesmerize/scripts/guest-cpus.sh); k=$(uname -r)
timeout ${KMS_TIMEOUT:-200} qemu-system-x86_64 -accel kvm "${smp[@]}" -m 4G -object memory-backend-memfd,id=m,size=4G,share=on -numa node,memdev=m -nodefaults -nographic -no-reboot -monitor none -serial "file:$out/serial.log" \
 -chardev socket,id=a,path="$w/usr.sock" -device vhost-user-fs-pci,chardev=a,tag=usr -chardev socket,id=b,path="$w/work.sock" -device vhost-user-fs-pci,chardev=b,tag=work \
 -kernel "/usr/lib/modules/$k/vmlinuz" -initrd "$w/initrd" -append "console=ttyS0 loglevel=4 panic=-1" || true
rm -rf "$out"/{cosmic-comp,theme}; cat "$out/guest.log"; tail -5 "$out/serial.log"; grep -q "END TEST" "$out/guest.log"
