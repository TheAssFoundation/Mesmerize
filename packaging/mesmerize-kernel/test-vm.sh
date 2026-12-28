#!/bin/bash
# test-vm.sh VMLINUZ SCHEDULER: starts a kernel in a virtual machine with nothing but busybox, prints its complaints about sched_ext and
# TDX, and lets a sched_ext scheduler (a program of scx-scheds, unpacked anywhere) run it for some seconds. Installs nothing.
set -euo pipefail
here=$(dirname "$(readlink -f "$0")"); k=$(readlink -f "$1") s=$(readlink -f "$2"); w=$(mktemp -d /tmp/mz-kernel-vm.XXXXXX); trap 'rm -rf -- "$w"' EXIT
mkdir -p "$w"/r/{bin,proc,sys,dev,tmp,run,usr}; ln -s ../lib "$w/r/usr/lib"; ln -s lib "$w/r/lib64"; mkdir "$w/r/lib"; ln -s ../lib "$w/r/usr/lib64"
cp /usr/bin/busybox "$w/r/bin/"; cp "$s" "$w/r/bin/scheduler"
for l in $(ldd /usr/bin/busybox "$s" 2>/dev/null | grep -oE '/[^ ]*\.so[^ ]*' | sort -u); do cp -Ln "$l" "$w/r/lib/" 2>/dev/null || true; done
cat > "$w/r/init" <<'I'
#!/bin/busybox sh
b=/bin/busybox; $b mount -t proc p /proc; $b mount -t sysfs s /sys; $b mount -t devtmpfs d /dev; $b mount -t bpf b /sys/fs/bpf
echo 1 > /proc/sys/kernel/printk; echo "@ kernel $($b uname -r)"
echo "@ complaints: $($b dmesg | $b grep -cE 'Failed to register kfunc|virt/tdx')"; $b dmesg | $b grep -E 'Failed to register kfunc|virt/tdx|sched_ext' | $b sed 's/^/@   /'
/bin/scheduler > /tmp/log 2>&1 & p=$!
i=0; while [ $i -lt 4 ]; do $b sh -c 'x=0; while [ $x -lt 3000000 ]; do x=$((x+1)); done' & i=$((i+1)); done
$b sleep 6; echo "@ sched_ext: $($b cat /sys/kernel/sched_ext/state 2>&1), scheduler: $($b cat /sys/kernel/sched_ext/root/ops 2>&1)"
$b kill -INT $p 2>/dev/null; $b sleep 1; $b tail -n 6 /tmp/log | $b sed 's/^/@   log: /'
echo "@ after it: $($b cat /sys/kernel/sched_ext/state 2>&1)"; $b poweroff -f
I
chmod +x "$w/r/init"; (cd "$w/r" && find . | cpio -o -H newc --quiet) > "$w/i"
mapfile -t smp < <("$here/../../scripts/guest-cpus.sh")
timeout 90 qemu-system-x86_64 -enable-kvm "${smp[@]}" -m 2G -nographic -no-reboot -net none -kernel "$k" -initrd "$w/i" \
  -append "console=ttyS0 quiet panic=-1 rdinit=/init" < /dev/null 2>&1 | tr -d '\r' | grep -aoE '@.*|Kernel panic.*'
