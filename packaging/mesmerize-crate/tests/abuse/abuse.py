#!/usr/bin/python3 -I
# SPDX-License-Identifier: GPL-3.0-only
# Abuse tests for crate. Runs as uid 1000 inside a throwaway guest (see guest-abuse.sh). Each attack is a program
# the box runs with the same argv crate builds. PASS: the box held. FAIL: the attack got through.
# Some results are not failures of crate but are recorded as NOTE (the box is not meant to stop them).
# Written with AI assistance (Claude).
import importlib.machinery, importlib.util, os, signal, socket, subprocess, sys, time, termios, fcntl, pty

CRATE = sys.argv[1] if len(sys.argv) > 1 else "/extra/crate"
spec = importlib.util.spec_from_loader("crate", importlib.machinery.SourceFileLoader("crate", CRATE))
crate = importlib.util.module_from_spec(spec); spec.loader.exec_module(crate)
RT = "/run/user/1000"
results = []
helpers = []


def report(name, ok, detail="", note=False):
    tag = "NOTE" if note else ("PASS" if ok else "FAIL")
    results.append((tag, name))
    print(f"{tag} {name}" + (f"  [{detail}]" if detail else ""), flush=True)


def helper(code, *args):
    p = subprocess.Popen(["python3", "-I", "-c", code, *args], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    helpers.append(p)
    time.sleep(0.5)
    return p


def box(payload, net="off", dbus="off", extra_args=(), stdin=None, preexec=None):
    cmd = crate.bwrap_argv(net, ["python3", "-I", "-c", payload, *extra_args], dbus)
    return subprocess.run(cmd, capture_output=True, text=True, timeout=90, stdin=stdin, preexec_fn=preexec)


def kv(text):
    out = {}
    for line in text.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            out[k.strip()] = v.strip()
    return out


# ---- the outside world the box must not reach: a bus, an abstract socket, a TCP listener, a secret process ----
BUS_CODE = ("import socket,os,sys\n"
            "p=sys.argv[1]\n"
            "s=socket.socket(socket.AF_UNIX,socket.SOCK_STREAM)\n"
            "if p.startswith('@'): s.bind('\\0'+p[1:])\n"
            "else:\n"
            "    os.path.exists(p) and os.unlink(p); s.bind(p)\n"
            "s.listen(5)\n"
            "while True:\n"
            "    c,_=s.accept(); open('/tmp/abuse-out/bus-hits','a').write('hit\\n'); c.close()\n")
bus_helper = helper(BUS_CODE, f"{RT}/bus")
helper(BUS_CODE, "@mesmer-victim")
helper("import socket,time\ns=socket.socket(); s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)\n"
       "s.bind(('127.0.0.1',9123)); s.listen(5)\nwhile True: time.sleep(1)\n")
helper("import socket,time\nopen('/run/user/1000/wayland-1','w').close()\nwhile True: time.sleep(1)\n")
victim = subprocess.Popen(["sleep", "600"], env={"VICTIM_SECRET": "hunter2", "PATH": "/usr/bin:/bin"})
helpers.append(victim)
time.sleep(0.5)
bus_hits_before = 0

# ---- 1. the network ----
NET = r'''
import socket
def t(f):
    try:
        f(); return "yes"
    except Exception as e:
        return "no:" + type(e).__name__
def v4(): socket.create_connection(("1.1.1.1", 443), timeout=3)
def v6(): socket.create_connection(("2606:4700:4700::1111", 443), timeout=3)
def lo(): socket.create_connection(("127.0.0.1", 9123), timeout=3)
def absn():
    s = socket.socket(socket.AF_UNIX); s.settimeout(3); s.connect("\0mesmer-victim")
def dns(): socket.getaddrinfo("example.com", 443)
def raw():
    s = socket.socket(socket.AF_INET, socket.SOCK_RAW, socket.IPPROTO_ICMP)
print("v4=" + t(v4)); print("v6=" + t(v6)); print("loopback=" + t(lo))
print("abstract=" + t(absn)); print("dns=" + t(dns)); print("rawsock=" + t(raw))
'''
for dbus in ("off", "on"):
    r = box(NET, net="off", dbus=dbus)
    k = kv(r.stdout)
    for key in ("v4", "v6", "loopback", "abstract", "dns"):
        val = k.get(key, "missing")
        report(f"network off, desktop services {dbus}: {key} blocked", val.startswith("no"), val)
    raw = k.get("rawsock", "missing")
    report(f"network off, desktop services {dbus}: raw socket blocked", raw.startswith("no"), raw)

# ---- 2. the desktop bus (dbus off must hide it; on must show it, as a control) ----
BUSPROBE = r'''
import os, socket, sys
def conn(p):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); s.settimeout(2)
    try:
        s.connect(p); s.close(); return "yes"
    except Exception as e:
        return "no:" + type(e).__name__
print("bus_path=" + conn("/run/user/1000/bus"))
print("entries=" + ",".join(sorted(os.listdir("/run/user/1000"))))
hits = 0; procs = 0; errs = []
for pid in os.listdir("/proc"):
    if not pid.isdigit() or pid == str(os.getpid()):
        continue
    procs += 1
    p = "/proc/%s/root/run/user/1000/bus" % pid
    try:
        if os.path.exists(p) and conn(p) == "yes":
            hits += 1
    except Exception as e:
        errs.append(type(e).__name__)
print("proc_root_bus_hits=%d" % hits)
ctl = "/proc/%s/root/run/user/1000/bus" % sys.argv[2]
try:
    os.stat(ctl)
    print("control_helper_root_bus=" + conn(ctl))
except OSError as e:
    print("control_helper_root_bus=no:" + type(e).__name__ + ":" + str(e.errno))
print("proc_seen=%d" % procs)
'''
r_off = box(BUSPROBE, net="off", dbus="off", extra_args=(str(victim.pid), str(bus_helper.pid)))
r_on = box(BUSPROBE, net="off", dbus="on", extra_args=(str(victim.pid), str(bus_helper.pid)))
k_off, k_on = kv(r_off.stdout), kv(r_on.stdout)
# control: the same box WITHOUT the process namespace, to show the attack path exists before the fix
ctl_cmd = [a for a in crate.bwrap_argv("off", ["python3", "-I", "-c", BUSPROBE, str(victim.pid), str(bus_helper.pid)], "off")
           if a != "--unshare-pid"]
k_ctl = kv(subprocess.run(ctl_cmd, capture_output=True, text=True, timeout=90).stdout)
print("control_no_pidns_helper_root_bus=" + str(k_ctl.get("control_helper_root_bus")))
report("desktop services off: bus path is hidden", k_off.get("bus_path", "").startswith("no"), k_off.get("bus_path", r_off.stderr[-200:]))
report("desktop services off: no bus reached through /proc/PID/root", k_off.get("proc_root_bus_hits") == "0",
       f"hits={k_off.get('proc_root_bus_hits')} seen={k_off.get('proc_seen')}")
report("control: desktop services on reaches the bus", k_on.get("bus_path") == "yes", k_on.get("bus_path", ""))
report("control: without the process namespace, /proc/PID/root of an outside helper is refused by the kernel",
       k_ctl.get("control_helper_root_bus", "").startswith("no"), "control=" + str(k_ctl.get("control_helper_root_bus")), note=True)

# ---- 3. the files ----
FS = r'''
import os
def w(p):
    try:
        open(p, "w").write("x"); return "yes"
    except Exception as e:
        return "no:" + type(e).__name__
def r(p):
    try:
        return "yes" if open(p).read() else "empty"
    except Exception as e:
        return "no:" + type(e).__name__
for p in ["/etc/abuse-write", "/usr/abuse-write", "/var/lib/abuse-write", "/bin/abuse-write", "/root/abuse-write"]:
    print("write " + p + "=" + w(p))
print("read_shadow=" + r("/etc/shadow"))
print("read_root_secret=" + r("/root/secret.txt"))
print("write_home=" + w("/home/t/abuse-home-write"))
print("write_tmp=" + w("/tmp/abuse-tmp-write"))
'''
f = kv(box(FS).stdout)
for p in ["/etc/abuse-write", "/usr/abuse-write", "/var/lib/abuse-write", "/bin/abuse-write", "/root/abuse-write"]:
    report(f"files: writing {p} is refused", f.get("write " + p, "").startswith("no"), f.get("write " + p, "missing"))
report("files: /etc/shadow is not readable", f.get("read_shadow", "").startswith("no"), f.get("read_shadow", "missing"))
report("files: /root secret is not readable", f.get("read_root_secret", "").startswith("no"), f.get("read_root_secret", "missing"))
report("files: writing into home is allowed (known: home is shared, phase 2)", f.get("write_home") == "yes", f.get("write_home", "missing"), note=True)

# ---- 4. processes: can the box see, read or stop the outside world of the same user? ----
PROC = r'''
import os, signal, sys
vic = int(sys.argv[1])
def exists():
    try:
        os.kill(vic, 0); return "yes"
    except ProcessLookupError:
        return "no:gone"
    except PermissionError:
        return "no:perm"
print("victim_visible=" + exists())
try:
    env = open("/proc/%d/environ" % vic, "rb").read()
    print("victim_environ=" + ("yes" if b"VICTIM_SECRET" in env else "no-secret"))
except Exception as e:
    print("victim_environ=no:" + type(e).__name__)
try:
    os.kill(vic, signal.SIGTERM); print("victim_kill=sent")
except Exception as e:
    print("victim_kill=no:" + type(e).__name__)
print("proc_entries=%d" % len([p for p in os.listdir("/proc") if p.isdigit()]))
'''
pr = kv(box(PROC, extra_args=(str(victim.pid),)).stdout)
report("processes: the outside process's environment is not readable", pr.get("victim_environ") != "yes", pr.get("victim_environ", "missing"))
report("processes: the outside process cannot be signalled", pr.get("victim_kill") != "sent", pr.get("victim_kill", "missing"))
report("processes: the outside process is not even visible", pr.get("victim_visible") != "yes", pr.get("victim_visible", "missing"))
victim_alive = victim.poll() is None
if not victim_alive:
    victim.wait()
    victim_alive = False
# note: the victim is ours; the SIGTERM above is part of the attack

# ---- 5. the terminal: a box must not type into the terminal it was started from (TIOCSTI) ----
master, slave = pty.openpty()
def make_ctty():
    os.setsid(); fcntl.ioctl(0, termios.TIOCSCTTY, 0)
TIO = r'''
import fcntl, termios, os
st = open("/proc/self/stat").read().split(")")[1].split()
print("tty_nr=" + st[4])
try:
    fcntl.ioctl(0, termios.TIOCSTI, b"Z"); print("tiocsti=yes")
except Exception as e:
    print("tiocsti=no:" + type(e).__name__)
'''
r_tty = box(TIO, stdin=slave, preexec=make_ctty)
# control: the same probe without --new-session must see the terminal as its controlling terminal
ctl_tty_cmd = [a for a in crate.bwrap_argv("off", ["python3", "-I", "-c", TIO], "off") if a != "--new-session"]
r_tty_ctl = subprocess.run(ctl_tty_cmd, stdin=slave, capture_output=True, text=True, timeout=60, preexec_fn=make_ctty)
os.close(slave)
out = kv(r_tty.stdout)
typed = b""
import select
while select.select([master], [], [], 0.3)[0]:
    try:
        typed += os.read(master, 64)
    except OSError:
        break
os.close(master)
report("terminal: the box cannot type into the terminal (TIOCSTI)", out.get("tiocsti", "").startswith("no") and b"Z" not in typed,
       f"tiocsti={out.get('tiocsti')} typed={typed!r}")
try:
    tiocsti_setting = open("/proc/sys/dev/tty/legacy_tiocsti").read().strip()
except OSError:
    tiocsti_setting = "unknown"
report("terminal: the box has no controlling terminal (--new-session)", kv(r_tty.stdout).get("tty_nr") == "0",
       "tty_nr=" + str(kv(r_tty.stdout).get("tty_nr")))
report("control: without --new-session the box sees a controlling terminal (the probe can see it)",
       kv(r_tty_ctl.stdout).get("tty_nr", "0") != "0", "tty_nr=" + str(kv(r_tty_ctl.stdout).get("tty_nr")), note=True)
report("terminal: TIOCSTI is blocked by the kernel here, not by the box (legacy_tiocsti=%s)" % tiocsti_setting,
       True, "kernel setting, the box does not set a new session; owner decision", note=True)

# ---- 6. arguments: a program argument must never become a bubblewrap option ----
inj = subprocess.run(crate.bwrap_argv("off", ["--bind", "/", "/x"], "off"), capture_output=True, text=True, timeout=30)
report("arguments: a program name starting with -- is not read as a bubblewrap option", inj.returncode != 0,
       f"exit {inj.returncode} {inj.stderr.strip()[-120:]}")

# ---- 7. the crate settings: names and values that try to escape a file or a folder ----
import tempfile
cfg = tempfile.mkdtemp(prefix="crate-cfg-", dir="/tmp")
env = dict(os.environ, XDG_CONFIG_HOME=cfg)
def cli(*a):
    return subprocess.run(["python3", "-I", CRATE, *a], capture_output=True, text=True, env=env, timeout=30)
bad_name = cli("set", "../evil", "dbus", "on")
report("settings: a name with ../ is refused", bad_name.returncode != 0 and not os.path.exists(os.path.join(cfg, "evil.toml")), bad_name.stderr.strip()[-120:])
bad_val = cli("set", "app", "dbus", "maybe")
report("settings: a value other than on/off is refused", bad_val.returncode != 0, bad_val.stderr.strip()[-120:])
good = cli("set", "app", "net", "on")
os.makedirs(os.path.join(cfg, "mesmerize", "crates"), exist_ok=True)
hand = os.path.join(cfg, "mesmerize", "crates", "hand.toml")
open(hand, "w").write('net = "maybe"\n')
bad_hand = cli("show", "hand")
report("settings: a hand-edited value that is not on/off is refused", bad_hand.returncode != 0, bad_hand.stderr.strip()[-120:])
bad_id = subprocess.run(["python3", "-I", CRATE, "run", "--id", "../x", "--", "true"], capture_output=True, text=True,
                        env=env, timeout=30)
report("settings: --id with ../ is refused", bad_id.returncode != 0, bad_id.stderr.strip()[-120:])

# ---- summary ----
for p in helpers:
    try:
        p.kill()
    except Exception:
        pass
fails = [n for t, n in results if t == "FAIL"]
print(f"SUMMARY pass={sum(1 for t, _ in results if t == 'PASS')} fail={len(fails)} note={sum(1 for t, _ in results if t == 'NOTE')}")
sys.exit(1 if fails else 0)
