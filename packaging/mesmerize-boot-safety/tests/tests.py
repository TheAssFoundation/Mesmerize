#!/usr/bin/python3
"""The six ways to break the start, and the way back from each. Every test begins with the same healthy disk (base.img).
tests.py [NAME…]   results in results.txt"""
import sys; from vm import *
OK = []
def say(ok, what): OK.append(ok); t = f"  {'PASS' if ok else 'FAIL'}  {what}"; print(t, flush=True); open(W + "/results.txt", "a").write(t + "\n")
def fresh(): subprocess.run(["cp", "--reflink=auto", W + "/base.img", W + "/system.img"], check=True); shutil.copy(W + "/base-vars.fd", W + "/vars.fd")
def do(name, script, keys=("ret",), **k):
    v = VM(name, script, **k); v.menu(*keys); b, l = v.wait(); v.off(); return b or "", l
def lines(b): return b.split("\n") + ["", "", ""]
NEW, OLD = "7.4.0-1", "7.3.10-1"
STATUS = "sleep 3; mesmerize-boot status; mesmerize-boot check\n"
def healthy(b, l, kernel, what): say(lines(b)[0].startswith(kernel) and lines(b)[1] == "/@", f"{what}: the system starts, kernel {lines(b)[0]}"); say(not re.search(r"^  NO ", l, re.M) and "complete and current" in l, "status afterwards: everything in order")
def rescue_menu(v): t = time.time(); say(v.until_rescue(), f"the rescue menu is there after {time.time() - t:.0f} s"); v.shot("rescue")
def from_copy(v, number):
    v.keys("1", "ret"); time.sleep(8); v.shot("copies"); v.keys(str(number), "ret"); time.sleep(6); v.shot("sure"); v.keys("1", "ret"); time.sleep(15); v.shot("back"); v.keys("ret"); time.sleep(1)

def kernel():
    """1. The kernel and its boot image are deleted. Back from the copy inside a snapshot."""
    b, l = do("kernel-break", "rm -v /boot/*/linux-cachyos-deckify/*; mesmerize-boot save; echo save=$?; mesmerize-boot status"); print(l)
    say("save=1" in l and "DAMAGED" in l, "the damage is seen, and the good copy is not overwritten with it")
    v = VM("kernel-back", STATUS); v.menu("ret"); time.sleep(3); v.shot("does-not-start"); v.reset()
    v.menu("down", "down", "down", "ret"); rescue_menu(v); from_copy(v, 2); v.keys("4", "ret"); time.sleep(3); v.menu("ret", label="menu-again"); b, l = v.wait(); v.shot("end"); v.off(); healthy(b or "", l, NEW, "after Rescue")

def config():
    """2. The boot menu file is garbage. The fallback loader has its own menu."""
    do("config-break", "head -c 3000 /dev/urandom > /boot/limine.conf")
    v = VM("config-back", "mesmerize-boot restore; echo restore=$?\n" + STATUS); time.sleep(3.5); v.shot("broken-menu"); v.cmd("quit"); v.p.wait(10)
    os.unlink(W + "/vars.fd")  # what choosing the disk ("UEFI OS") in the firmware's boot menu does: EFI/BOOT/BOOTX64.EFI
    v = VM("config-fallback", "mesmerize-boot restore; echo restore=$?\n" + STATUS); v.menu("ret", label="fallback-menu"); b, l = v.wait(); v.off()
    say(lines(b or "")[0].startswith(NEW), f"the fallback menu starts the system: {lines(b or '')[0]}"); say("restore=0" in l, "and the menu file is put back from there")
    shutil.copy(W + "/base-vars.fd", W + "/vars.fd"); healthy(*do("config-end", STATUS), NEW, "the normal menu again")

def rollback():
    """3. Back across a kernel update: an older snapshot starts with its own kernel."""
    v = VM("rollback", "ls /usr/lib/modules; lsmod | wc -l; findmnt -no OPTIONS /boot; mesmerize-boot status; mesmerize-boot check"); v.menu("down", "ret", "down", "down"); v.shot("snapshots"); v.go("ret", "down"); v.shot("chosen"); v.go("ret"); b, l = v.wait(); print(b, l); v.shot("end"); v.off(); say(lines(b or "")[0].startswith(OLD) and lines(b)[1] != "/@" and "A snapshot is running" in l, f"the snapshot from before the update starts with kernel {lines(b or '')[0]}")
    v = VM("rollback-restore", "(sleep 3; echo r; sleep 5; echo y; sleep 60) | timeout 200 limine-snapper-restore; echo restore=$?"); v.menu("down", "ret", "down", "down", "ret", "down", "ret"); b, l = v.wait(); print(l); v.off()
    b, l = do("rollback-end", "ls /usr/lib/modules; sleep 5; mesmerize-boot tidy; mesmerize-boot save; mesmerize-boot status"); print(b, l); healthy(b, l, OLD, "restored for good with Limine's own tool")

def fstab():
    """4. fstab of the running system is broken. Older snapshots are not affected, and not called broken."""
    b, l = do("fstab-break", r"""snapper create -d 'good one'; sed -i 's/^UUID=[^ ]* \/srv/UUID=99999999-0000-0000-0000-000000000000 \/srv/' /etc/fstab
snapper create -d 'with the broken fstab'; sleep 8; mesmerize-boot status; mesmerize-boot check --mark; sleep 6; snapper list; grep -c "WON'T" /boot/limine.conf"""); print(l)
    say("fstab: the drive for /srv is not there" in l, "status names the broken line"); c = l[l.index("Would it"):]
    flagged = re.findall(r"^\s+(\d+)\s.*  NO ", c, re.M); say(flagged == ["1", "9"], f"flagged: {flagged} (1 was never in the menu, 9 has the broken fstab); none wrongly")
    v = VM("fstab-back", STATUS); v.menu("ret"); time.sleep(115); v.shot("does-not-start"); say(not os.path.exists(SHARE + "/booted"), "the installed system does not start"); v.reset(); v.menu("down", "ret", "down"); v.shot("marked"); v.go("down"); v.shot("good"); v.go("ret", "down", "ret")
    b, l = v.wait(); print(b, l); v.shot("end"); v.off(); say(lines(b or "")[0].startswith(NEW) and lines(b)[1] != "/@", "the snapshot before it starts")

def full():
    """5. The copy cannot be made: the update must not begin."""
    b, l = do("full", rf"""rm -rf /.bootbackup; dd if=/dev/zero of=/filler bs=1M 2>/dev/null; df -h / | tail -1
pacman -U --noconfirm /share/linux-*.zst 2>&1 | tail -25; echo; pacman -Q linux-cachyos-deckify; ls /usr/lib/modules; ls -a / | grep bootbackup; snapper list | wc -l
rm /filler; sync; mesmerize-boot save; echo save=$?; rm /boot/*/linux-cachyos-deckify/vmlinuz; echo ==== damaged; pacman -U --noconfirm /share/linux-*.zst 2>&1 | tail -12; pacman -Q linux-cachyos-deckify
echo ==== repaired; mesmerize-boot restore; pacman -U --noconfirm /share/linux-*.zst 2>&1 | tail -12; pacman -Q linux-cachyos-deckify; mesmerize-boot status; grep '^/' /boot/limine.conf""", files=["/var/cache/pacman/pkg/linux-cachyos-deckify-7.3.10-1-x86_64_v4.pkg.tar.zst"]); print(l)
    a, _, d = l.partition("==== damaged"); d, _, e = d.partition("==== repaired"); say("Nothing was updated" in a and "deckify " + NEW in a, "full disk: refused, the kernel is unchanged"); say("save=0" in a, "with space again the copy works"); say("Nothing was updated" in d and "deckify " + NEW in d, "damaged boot partition: refused too")
    say("deckify " + OLD in e and not re.search(r"^  NO ", e, re.M), "repaired: the update goes through, here back to the version that was kept"); healthy(*do("full-end", STATUS), OLD, "after that")

def wiped():
    """6. The boot partition is gone completely. Back with the USB stick and the bup drive."""
    os.path.exists(W + "/usb.img") and os.unlink(W + "/usb.img"); subprocess.run(["truncate", "-s", "8G", W + "/usb.img"]); b, l = do("usb-make", "D=$(ls /dev/sd?); echo type=7 | sfdisk -q $D; mkfs.exfat -q -L Ventoy ${D}1; udevadm settle; mount ${D}1 /mnt; umount /mnt; mesmerize-boot usb; echo yes | mesmerize-boot usb $D; echo usb=$?; udevadm settle; lsblk -no LABEL,FSTYPE $D; umount /boot; dd if=/dev/zero of=/dev/disk/by-uuid/ABCD-1234 bs=1M count=1024 conv=fsync; rm -r /.bootbackup", usb="usb.img"); print(l); say("usb=0" in l and "RESCUE vfat" in l and "FILES  exfat" in l.replace("FILES exfat", "FILES  exfat"), "the stick is made, with the rest for files"); say(open(W + "/system.img", "rb").read(600 << 20)[1 << 20:].count(0) == 599 << 20, "the boot partition is only zeros now")
    os.unlink(W + "/vars.fd"); v = VM("wiped-nothing"); time.sleep(12); v.shot("nothing-starts"); v.cmd("quit"); v.p.wait(10)
    v = VM("wiped-usb", STATUS, usb="usb.img", nvme=True); rescue_menu(v); v.keys("2", "ret"); time.sleep(15); v.shot("found"); v.keys("1", "ret"); time.sleep(20); v.shot("back"); v.cmd("quit"); v.p.wait(10)
    v = VM("wiped-end", "mesmerize-boot save\nefibootmgr\n" + STATUS); v.menu("ret"); b, l = v.wait(); print(l); v.off(); healthy(b or "", l, NEW, "after the USB stick")
    say("limine_x64.efi" in l, "the firmware has its Limine entry again")

def previous():
    """7. The kernel from before the update still starts the installed system."""
    b, l = do("previous", "lsmod | wc -l; findmnt -no TARGET,SOURCE /usr/lib/modules/$(uname -r); modprobe -v loop; echo loop=$?; journalctl -b -p err --no-pager | tail\nmesmerize-boot tidy", ("down", "down", "ret")); print(l); say(lines(b)[0].startswith(OLD) and lines(b)[1] == "/@" and "loop=0" in l, f"Previous kernel: {lines(b)[0]} on the installed system, its modules load")

def stay():
    """8. Previous kernel, and staying with it."""
    b, l = do("stay", "cp /share/linux-*.zst /var/cache/pacman/pkg/; mesmerize-boot status; yes | mesmerize-boot stay 2>&1 | tail -20; pacman -Q linux-cachyos-deckify; mesmerize-boot status", ("down", "down", "ret"), files=["/var/cache/pacman/pkg/linux-cachyos-deckify-7.3.10-1-x86_64_v4.pkg.tar.zst"]); print(l); say("deckify " + OLD in l, "installed again"); healthy(*do("stay-end", STATUS), OLD, "the normal entry")

def remove():
    """9. Taking the package away leaves a system that starts, and its own entries are gone."""
    b, l = do("remove", "pacman -R --noconfirm mesmerize-boot-safety 2>&1 | tail -8; grep -E '^/' /boot/limine.conf"); print(l); say("/Rescue" not in l and "/+Test" in l, "only our entries went"); b, l = do("remove-end", ""); say(lines(b)[0].startswith(NEW), "and it still starts")

for t in [globals()[n] for n in sys.argv[1:]] or [kernel, config, rollback, fstab, full, wiped, previous, stay, remove]:
    h = "\n" + t.__doc__.strip(); print(h, flush=True); open(W + "/results.txt", "a").write(h + "\n"); fresh()
    try: t()
    except Exception as e: say(False, f"the test itself broke: {e!r}")
    for v in VM.all:
        if v.p.poll() is None: v.p.terminate(); v.p.wait(20)
print(f"\n{sum(OK)} of {len(OK)} passed"); sys.exit(not all(OK))
