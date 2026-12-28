#!/usr/bin/python3
"""The test computer: real UEFI firmware, the menu driven with real key presses, no window on the desktop."""
import os, re, shutil, socket, subprocess, sys, time
W = os.path.expanduser("~/.cache/mesmerize-boot-vm"); SHARE = W + "/share"; F = "/usr/share/edk2/x64/OVMF_"
class VM:
    all = []
    def __init__(s, name, script="", disk="system.img", backup=True, usb=None, first=False, vars="vars.fd", files=(), nvme=False):
        s.name = name; shutil.rmtree(SHARE, ignore_errors=True); os.makedirs(SHARE); os.makedirs(W + "/shots", exist_ok=True)
        open(SHARE + "/run.sh", "w").write(script)
        for f in files: subprocess.run(["cp", "--reflink=auto", f, SHARE], check=True)
        if not os.path.exists(f"{W}/{vars}"): shutil.copy(F + "VARS.4m.fd", f"{W}/{vars}")
        s.mon = f"{W}/mon"; s.serial = f"{W}/serial-{name}.log"
        for f in (s.mon, s.serial):
            if os.path.exists(f): os.unlink(f)
        a = ["qemu-system-x86_64", "-enable-kvm", "-cpu", "host", "-m", "4096", "-smp", os.environ.get("GUEST_CPUS") or str(os.cpu_count()), "-display", "none", "-vga", "std", "-nic", "none",
             "-drive", f"if=pflash,format=raw,readonly=on,file={F}CODE.4m.fd", "-drive", f"if=pflash,format=raw,file={W}/{vars}",
             "-monitor", f"unix:{s.mon},server,nowait", "-serial", f"file:{s.serial}",
             "-virtfs", f"local,path={SHARE},mount_tag=share,security_model=none"]
        if disk: a += ["-drive", f"if=none,id=d0,format=raw,cache=unsafe,file={W}/{disk}", "-device", ("nvme,serial=1" if nvme else "virtio-blk-pci") + ",drive=d0,bootindex=2"]
        if nvme: a += ["-device", "qemu-xhci,id=x2", "-device", "usb-kbd,bus=x2.0"]  # like the real one: NVMe disk, USB keyboard
        if backup: a += ["-drive", f"if=virtio,format=raw,cache=unsafe,file={W}/backup.img"]
        if usb: a += ["-device", "qemu-xhci", "-drive", f"if=none,id=u0,format=raw,file={W}/{usb}", "-device", "usb-storage,drive=u0,bootindex=1"]
        if first: a += ["-kernel", W + "/first/vmlinuz", "-initrd", W + "/first/initrd", "-append",
                        "root=UUID=11111111-2222-3333-4444-555555555555 rootflags=subvol=/@ rw console=tty0 console=ttyS0"]
        s.p = subprocess.Popen(a, stderr=open(f"{W}/qemu-{name}.err", "w")); s.n = 0; VM.all.append(s)
        for _ in range(100):
            try: s.m = socket.socket(socket.AF_UNIX); s.m.connect(s.mon); break
            except OSError: time.sleep(.1)
        s.m.settimeout(.3); s.cmd("")
    def cmd(s, c):
        s.m.sendall((c + "\n").encode()); time.sleep(.12)
        try: return s.m.recv(65536).decode(errors="replace")
        except TimeoutError: return ""
    def shot(s, label):
        out = f"{W}/shots/{s.name}-{s.n:02d}-{label}.png"; s.n += 1
        s.cmd(f"screendump {out} -f png"); time.sleep(.5); return out
    def keys(s, *ks):
        for k in ks: s.cmd("sendkey " + k); time.sleep(.25)
    def type(s, text):
        t = {" ": "spc", "-": "minus", "/": "slash", ".": "dot", "\n": "ret", ">": "shift-dot", "=": "equal", ",": "comma", ";": "semicolon", "_": "shift-minus", "|": "shift-backslash", ":": "shift-semicolon", '"': "shift-apostrophe", "$": "shift-4", "*": "shift-8", "&": "shift-7"}
        s.keys(*[t.get(c, "shift-" + c.lower() if c.isupper() else c) for c in text])
    def look(s, box):
        from PIL import Image
        f = W + "/look.png"
        for _ in range(20):
            s.cmd(f"screendump {f} -f png"); time.sleep(.3)
            try: return Image.open(f).convert("RGB").crop(box)
            except OSError: continue
    def cyan(s, box, secs):
        for _ in range(secs * 2):
            if sum(r < 120 and g > 150 and b > 150 for r, g, b in s.look(box).getdata()) > 200: time.sleep(.5); return True
        return False
    def until_rescue(s, secs=180): return s.cyan((0, 0, 260, 40), secs)
    def menu(s, *ks, label="menu"):
        """wait for Limine's menu, then press the keys; each has to change the screen, or it is pressed again"""
        if not s.cyan((400, 8, 900, 36), 60): s.shot("no-menu"); raise RuntimeError("Limine's menu did not appear")
        s.shot(label); s.go(*ks)
    def go(s, *ks):
        for k in ks:
            was = s.look((0, 100, 1280, 740)).tobytes()
            for _ in range(4):
                s.cmd("sendkey " + k); end = time.time() + 4
                while time.time() < end and s.look((0, 100, 1280, 740)).tobytes() == was: pass
                if s.look((0, 100, 1280, 740)).tobytes() != was: break
    def reset(s): s.cmd("system_reset"); time.sleep(1.5)
    def log(s): return re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]", "", open(s.serial, errors="replace").read()) if os.path.exists(s.serial) else ""
    def wait(s, secs=420):
        """The test script inside has finished: (what started, what the script printed)."""
        end = time.time() + secs
        while time.time() < end and s.p.poll() is None:
            if os.path.exists(SHARE + "/done"): return open(SHARE + "/booted").read(), open(SHARE + "/run.log").read() if os.path.exists(SHARE + "/run.log") else ""
            time.sleep(1)
        s.shot("timeout"); return None, s.log()[-1500:]
    def off(s):
        s.cmd("system_powerdown")
        try: s.p.wait(60)
        except subprocess.TimeoutExpired: s.cmd("quit"); s.p.wait(10)
