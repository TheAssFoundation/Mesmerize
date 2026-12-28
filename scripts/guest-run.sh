#!/usr/bin/bash
# Run a script as the first program of a throwaway KVM guest that sees this computer's /usr read-only.
# For trying programs that must not touch the real system (a printer driver, a service started as root, a kernel
# interface): nothing the guest does reaches the host, and the guest is gone when the script ends.
#
# Usage: scripts/guest-run.sh GUEST_SCRIPT OUTDIR [FILE...]
#   GUEST_SCRIPT  /bin/sh script, runs as root with only busybox mounted; it mounts /usr itself (see the example
#                 packaging/mesmerize-canon-lbp/guest-test.sh), prints "END TEST" when it got to the end and powers off
#   OUTDIR        must not exist; gets serial.log (everything the guest printed) and fs.log
#   FILE...       copied into the guest as /extra/NAME
# Exit status 0 only if the guest printed END TEST. Limit: 150 s (GUEST_TIMEOUT), 2 GiB (GUEST_MEM in MiB), no
# network. The guest gets every processor thread of this computer, as cores with two threads each (GUEST_CPUS=N for fewer).
#
# Needs qemu-system-x86, virtiofsd and busybox (installed 25 December 2026) and /dev/kvm. From an agent's sandbox
# virtiofsd cannot open its socket ("Operation not permitted"): run it on the desktop.
# /usr is served by an unprivileged virtiofsd: files only root may read (cupsd, for one) cannot be read in the guest.
# A writable /usr: mount the share on /lower, load overlay with
#   LD_LIBRARY_PATH=/lower/lib /lower/bin/modprobe overlay   (after linking /lib and /lib64 to lower/lib for a moment)
# and mount an overlay with a tmpfs upper folder on /usr.
#
# After Mesmerize's cosmic-hdr tools/kms-guest-test.sh. GPL-3.0-only.
set -euo pipefail
g=$(realpath "${1:?guest script}"); test ! -e "${2:?output folder}"; mkdir -p "$2"; out=$(realpath "$2"); shift 2
w=$(mktemp -d /dev/shm/guest-run.XXXXXX)
trap 'if [[ -n ${p:-} ]] && kill -0 "$p" 2>/dev/null; then kill -TERM "$p"; wait "$p" || :; fi; rm -rf -- "$w"' EXIT
mkdir -p "$w/ini"/{bin,dev,proc,sys,usr,etc,run,tmp,root,var,extra}
cp /usr/bin/busybox "$w/ini/bin/"; ln -s busybox "$w/ini/bin/sh"
for f in "$@"; do cp -- "$f" "$w/ini/extra/"; done
cp /etc/ld.so.cache "$w/ini/etc/"
printf 'root:x:0:0:root:/root:/bin/sh\nlp:x:209:209:lp:/:/bin/false\nnobody:x:65534:65534:nobody:/:/bin/false\n' > "$w/ini/etc/passwd"
printf 'root:x:0:\nlp:x:209:\nsys:x:3:root\nnobody:x:65534:\n' > "$w/ini/etc/group"
cp "$g" "$w/ini/init"; chmod +x "$w/ini/init"
(cd "$w/ini" && find . | cpio -o -H newc 2>/dev/null | gzip -1 > ../initrd)
/usr/lib/virtiofsd --socket-path="$w/usr.sock" --shared-dir=/usr --sandbox=none --readonly > "$out/fs.log" 2>&1 & p=$!
sleep 1; kill -0 "$p" || { echo "virtiofsd did not start: $(tail -1 "$out/fs.log")" >&2; exit 1; }
mem=${GUEST_MEM:-2048}; mapfile -t smp < <("$(dirname "$0")/guest-cpus.sh")
"$(dirname "$0")/step" --usual 60 "Running $(basename "$g") in a throwaway guest" -- timeout ${GUEST_TIMEOUT:-150} qemu-system-x86_64 -accel kvm "${smp[@]}" -m "${mem}M" \
  -object memory-backend-memfd,id=m,size="${mem}M",share=on -numa node,memdev=m -nodefaults -nographic -nic none -no-reboot \
  -monitor none -serial "file:$out/serial.log" -chardev socket,id=a,path="$w/usr.sock" \
  -device vhost-user-fs-pci,chardev=a,tag=usr -kernel "/usr/lib/modules/$(uname -r)/vmlinuz" -initrd "$w/initrd" \
  -append 'console=ttyS0 loglevel=3 panic=-1' || true
grep -aq 'END TEST' "$out/serial.log"
