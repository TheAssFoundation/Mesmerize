# Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
"""The steps of run.sh: root (loop r) and kim at the screen (loop u) get their commands through a shared folder."""
import json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path
what, R, OUT = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]); bad = 0
img = R / f"{what}.img"; subprocess.run(["cp", "--sparse=always", R / "root.img", img], check=True)
AT = int(os.environ.get("CUT_AT", 20)); DISK = int(os.environ.get("CUT_DISK", AT)); LIB = "/usr/lib/mesmerize-updater"; ST = "/var/lib/mesmerize-updater"


def ok(text, good, seen=""):
    global bad; bad += not good; print(("PASS  " if good else "FAIL  ") + text + ("" if good else f"\n      {str(seen)[-900:]}"), flush=True)


# In the guest. One program that stays loaded: while the system library is exchanged no other can be started, `sleep` neither.
LOOP = r"""import os, re, signal, subprocess, sys, time
me = sys.argv[1]; n = 1; EVENTS = "/run/mesmerize-updater/events"
if me == "r": subprocess.Popen("exec journalctl -b -f -n all > /work/journal.log 2>&1", shell=True)
def programs():
    try: return len(re.findall(r'"text": "(?:upgrading|installing|removing) ', open(EVENTS).read()))
    except OSError: return 0
def midway(n):
    while programs() < n: time.sleep(.003)
def sure(cmd):   # again until the program could be started at all
    while True:
        try: p = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=20)
        except (OSError, subprocess.TimeoutExpired) as e: out, rc = str(e), 126
        else: out, rc = p.stdout.decode(errors="replace"), p.returncode
        if not re.search("shared librar|cannot execute|symbol lookup|Exec format|No such file", out) and rc >= 0 and rc != 126: return f"{rc} after {programs()} programs: {out}"
        time.sleep(.02)
def note(f, t):
    with open(f, "w") as o: o.write(t); o.flush(); os.fsync(o.fileno())
if os.fork() == 0:   # what a step does in the middle of the update, when it is told to
    while not os.path.exists(f"/work/then-{me}"): time.sleep(.05)
    exec(open(f"/work/then-{me}").read()); os._exit(0)
while True:
    f = f"/work/{me}{n}"
    if not os.path.exists(f): time.sleep(.05); continue
    n += 1
    with open(f + ".out", "w") as o: rc = subprocess.run(["sh", f], stdout=o, stderr=subprocess.STDOUT).returncode
    note(f + ".rc", f"{rc}\n")
"""


class Guest:
    starts = 0
    def __init__(s):
        Guest.starts += 1; s.n = {"r": 0, "u": 0}; s.w = Path(tempfile.mkdtemp(dir=R)); (s.w / "work").mkdir(); (s.w / "work").chmod(0o777)
        (s.w / "work/loop.py").write_text(LOOP)
        s.fs = subprocess.Popen(["/usr/lib/virtiofsd", f"--socket-path={s.w}/sock", f"--shared-dir={s.w}/work", "--sandbox=none"], stderr=open(OUT / f"{what}-virtiofsd-{Guest.starts}.log", "w")); time.sleep(1)
        s.q = subprocess.Popen(["qemu-system-x86_64", "-enable-kvm", "-cpu", "host", *(R / "cpus").read_text().split(), "-m", "6G", "-object", "memory-backend-memfd,id=m,size=6G,share=on", "-numa", "node,memdev=m",
            "-nodefaults", "-no-reboot", "-display", "none", "-vga", "std", "-serial", f"file:{OUT}/{what}-serial-{Guest.starts}.log", "-drive", f"file={img},if=virtio,format=raw,cache=unsafe", "-nic", "user,model=virtio-net-pci",
            "-chardev", f"socket,id=b,path={s.w}/sock", "-device", "vhost-user-fs-pci,chardev=b,tag=work", "-kernel", R / "pkg/vmlinuz", "-initrd", R / "pkg/initramfs.img", "-append", "root=/dev/vda rw console=ttyS0 loglevel=4 panic=-1 audit=0"])
    def go(s, who, cmd):
        s.n[who] += 1; f = s.w / "work" / f"{who}{s.n[who]}"; f.with_suffix(".new").write_text(cmd); f.with_suffix(".new").rename(f); return f
    def then(s, who, code): (s.w / "work/new").write_text(code); (s.w / "work/new").rename(s.w / f"work/then-{who}")
    def run(s, who, cmd, secs=120):
        f = s.go(who, cmd); end = time.time() + secs
        while time.time() < end:
            rc = Path(f"{f}.rc")
            if rc.exists() and rc.read_text().strip(): return int(rc.read_text()), Path(f"{f}.out").read_text(errors="replace")
            time.sleep(0.1)
        return None, "no answer in time"
    def root(s, cmd, secs=120): return s.run("r", cmd, secs)
    def kim(s, cmd, secs=120): return s.run("u", cmd, secs)
    def json(s, f):
        rc, t = s.root(f"cat {ST}/{f}")
        try: return json.loads(t)
        except ValueError: return None
    def until(s, cmd, secs):
        end = time.time() + secs
        while time.time() < end:
            if s.root(cmd)[0] == 0: return True
            time.sleep(0.4)
        return False
    def cut(s):
        s.q.kill(); s.q.wait(); s.end()
    def end(s):
        s.fs.kill(); j = s.w / "work/journal.log"
        if j.exists(): shutil.copy(j, OUT / f"{what}-journal-{Guest.starts}.log")
        shutil.rmtree(s.w, ignore_errors=True)


def checked(g):
    before = (g.json("check.json") or {}).get("when", 0)
    rc, t = g.kim(f"pkexec {LIB}/updater-request check"); ok("kim at the screen may look for updates, no password", rc == 0, t)
    g.until(f"""python3 -c 'import json; exit(json.load(open("{ST}/check.json"))["when"] <= {before})'""", 300)
    g.until("[ $(systemctl show -P ActiveState mesmerize-updater-check.service) = inactive ]", 900)   # the download after it
    return g.json("check.json")


g = Guest(); rc, t = g.kim("id; loginctl show-session $XDG_SESSION_ID -p Active -p Remote -p Seat", 120); print(t.replace("\n", " "))
g.root("btrfs subvolume create /.snapshots; mkdir -p /var/log/journal; systemctl restart systemd-journald")
missing = lambda: {l for l in g.root("pacman -Qkq 2>/dev/null")[1].splitlines() if "/usr/share/" not in l}   # the image comes without manuals
before = missing()
have = g.root("pacman -Q; md5sum /var/lib/pacman/sync/*.db")[1]
c = checked(g); ok("a real set from Arch was found and judged", c and c["plan"]["changes"] and not c["problem"], c)
if not c: print(g.root("journalctl -u mesmerize-updater-check --no-pager | tail -40")[1]); g.cut(); sys.exit(1)
(OUT / f"{what}-check.json").write_text(json.dumps(c, indent=1))
print(f"      {c['kind']}, {len(c['plan']['changes'])} programs, {len(c['plan']['replaces'])} renamed, reasons {[next(iter(r)) for r in c['reasons']]}, fetched ahead: {c['downloaded']}, way back: {c['way_back']}")
ok("everything was fetched ahead, signatures checked", c["downloaded"], g.root("journalctl -u mesmerize-updater-check --no-pager | tail -20")[1])
ok("and nothing of the system changed by looking", g.root("pacman -Q; md5sum /var/lib/pacman/sync/*.db")[1] == have)
inst = "install-other" if any("Other" in r for r in c["reasons"]) else "install"

if what == "cut":
    no = lambda text, cmd, who="u": (lambda r: ok(text, r[0] not in (0, None), r))(g.run(who, 'setsid -w ' + cmd if cmd[0] not in 'e' else cmd, 30))
    no("the program itself cannot be started as root", f"pkexec {LIB}/updaterd check < /dev/null")
    no("no other word", f"pkexec {LIB}/updater-request remove bash < /dev/null"); no("no third word", f"pkexec {LIB}/updater-request install {c['id']} --root=/tmp < /dev/null")
    no("no path instead of a fingerprint", f"pkexec {LIB}/updater-request install ../../../tmp/x < /dev/null"); no("no fingerprint nobody checked", f"pkexec {LIB}/updater-request install 0123456789abcdef < /dev/null")
    no("other sources need a password", f"pkexec {LIB}/updater-request install-other {c['id']} < /dev/null")
    no("without pkexec it can do nothing", f"{LIB}/updater-request check < /dev/null"); no("the unit cannot be started directly", f"systemctl --no-ask-password start mesmerize-updater-install@{c['id']}.service < /dev/null")
    no("nor made anew with another program", f"systemd-run --no-ask-password --unit=mesmerize-updater-install@{c['id']}.service /usr/bin/touch /root/x < /dev/null")
    no("the records cannot be written", f"echo x > {ST}/check.json"); no("nor the lock taken", "flock -n /run/mesmerize-updater/lock true")
    no("someone who is not at the screen needs a password", f"runuser -u kim -- pkexec {LIB}/updater-request check < /dev/null", "r")
    ok("nothing came of all that", g.root("[ ! -e /root/x ] && ! systemctl is-active -q 'mesmerize-updater-install@*'")[0] == 0)

# The update is quick: the guest itself acts at an exact moment of it.
if what == "cut":
    g.then("r", f"""midway(3); note("/root/out", sure(["loginctl", "terminate-user", "kim"])); {f"midway({DISK}); os.sync(); " if DISK else ""}midway({AT}); note("/root/events", open(EVENTS).read()); open("/proc/sysrq-trigger", "w").write("b")""")
else:   # kim tries; then the system is told directly, past everybody who could object
    g.then("u", """midway(5); note("/home/kim/out", sure(["systemctl", "poweroff", "--no-ask-password"]))""")
    g.then("r", """midway(8)\nwhile not os.path.exists("/home/kim/out"): time.sleep(.01)\nnote("/root/out", str(programs())); os.kill(1, signal.SIGRTMIN + 4)""")
rc, t = g.kim(f"pkexec {LIB}/updater-request {inst} {c['id']}"); ok("the click: kim installs exactly this set, no password", rc == 0, t)
t0 = time.time()
try: g.q.wait(900); ok("in the middle of it: " + {"cut": "the power is cut", "off": "switched off"}[what], True)
except subprocess.TimeoutExpired: ok("the computer goes off", False, g.root("systemctl status then; tail /run/mesmerize-updater/events")[1]); g.q.kill()
print(f"      off {time.time() - t0:.0f} s after the click"); g.end(); g = Guest()
if what == "cut":
    t0 = time.time()
    try: g.q.wait(600); ok("finished at the start, and started once more by itself", True)
    except subprocess.TimeoutExpired: ok("finished at the start, and started once more by itself", False, g.root("journalctl -b -u mesmerize-updater-finish --no-pager | tail")[1]); g.q.kill()
    print(f"      {time.time() - t0:.0f} s, from the power to the restart"); g.end(); g = Guest()
ok("afterwards kim can log in", g.kim("loginctl show-session $XDG_SESSION_ID -p Active", 120)[1].strip() == "Active=yes")
if what == "off":
    print("      " + g.root("journalctl -b -1 -o short-monotonic --no-pager | grep -iE 'stopping timed|stop-sig|SIGKILL|Killing' | head -5")[1])
    t = g.root("cat /home/kim/out")[1]; ok("kim cannot switch it off by mistake", "nhibit" in t or "denied" in t, t); print("      " + t.strip().replace("\n", " ")[:200])
    n = int(g.root("cat /root/out")[1] or 999); ok("it was told to go off in the middle", n < len(c["plan"]["changes"]), n); print(f"      after {n} of {len(c['plan']['changes'])} programs")
    ok("switching off waited for the end of it", (g.json("result.json") or {}).get("end") == "Done" and g.root(f"[ ! -e {ST}/running.json ]")[0] == 0)
    ok("nothing was left to finish at the start", "finish the update" not in g.root("journalctl -b -u mesmerize-updater-finish -o cat --grep Starting")[1])
else:
    ok("kim was logged out before, and it went on", g.root("[ -s /root/out ]")[0] == 0 and int(g.root("grep -cE '(upgrading|installing) ' /root/events")[1] or 0) >= AT)
    t = g.root("journalctl -b -1 -o cat --no-pager")[1]; ok("nobody could log in between", "LOGIN ON" not in t and "The computer starts once more" in t, t)
    print("      " + g.root("journalctl -b -1 -t updaterd -o cat --no-pager")[1].strip().replace("\n", "\n      "))
    ok("once only", "An update was cut off" not in g.root("journalctl -b -o cat --no-pager")[1])
    h = [json.loads(l) for l in g.root(f"cat {ST}/history.jsonl")[1].splitlines()]; ok("the history tells the truth: " + ("half way" if DISK else "nothing was in") + ", then done", [x["end"] for x in h] == ["HalfWay" if DISK else "Untouched", "Done"], [x["end"] for x in h])

ok("it ends", g.until(f"[ -e {ST}/result.json ] && [ ! -e {ST}/running.json ] && [ $(systemctl list-units --state=activating 'mesmerize-updater-install@*' --no-legend | wc -l) = 0 ]", 900))
r = g.json("result.json"); ok("done", r and r["end"] == "Done", r and {k: v for k, v in r.items() if k != "changes"} or g.root(f"tail -30 {ST}/log/last-lines.txt; journalctl -u 'mesmerize-updater-install@*' --no-pager | tail")[1])
ok("every program is complete, none is missing a part", not missing() - before, sorted(missing() - before)[:10])
ok("pacman has nothing left and its records fit together", not [l for l in g.root("pacman -Qu; pacman -Dk")[1].splitlines() if "arch-update" not in l and "No database errors" not in l], g.root("pacman -Qu; pacman -Dk")[1])
ok("the boot image was built by the closing steps, after the last start of pacman", g.root("find /boot/initramfs-linux.img -newermt \"$(grep 'transaction started' /var/log/pacman.log | tail -1 | cut -c2-20)\" | grep -q .")[0] == 0, g.root("ls -l --time-style=full-iso /boot; grep transaction /var/log/pacman.log | tail -4")[1])
ok("a copy to go back to was made before", "before update" in g.root("snapper --no-dbus -c root list")[1], g.root("snapper --no-dbus -c root list; grep -A3 snapshot /var/log/mesmerize/* | tail")[1])
c = checked(g); ok("afterwards: nothing to do", c and c["kind"] == "Nothing" and not c["problem"], c and (c["kind"], c["problem"], c["plan"]["changes"][:3]))
print(g.root(f"{LIB}/updaterd decisions")[1]); g.root(f"cp {ST}/history.jsonl /work/h; cp {ST}/log/last-lines.txt /work/l; chmod a+r /work/h /work/l")
for a, b in (("h", "history.jsonl"), ("l", "last-lines.txt")):
    if (g.w / "work" / a).exists(): shutil.copy(g.w / "work" / a, OUT / f"{what}-{b}")
g.cut(); bad or img.unlink(); print(bad, "failed"); sys.exit(bool(bad))
