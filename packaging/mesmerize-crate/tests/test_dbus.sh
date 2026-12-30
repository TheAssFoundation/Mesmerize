#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Crate desktop services (D-Bus) switch: with dbus off the box must not reach the session bus, but Wayland still
# connects; with dbus on it reaches the bus. Network stays off in both. Only connects to sockets; starts no program
# outside the box. Written with AI assistance (Claude).
set -u
HERE=$(cd "$(dirname "$0")/.." && pwd)
PROBE='
import os, socket, glob
def conn(path):
    s = socket.socket(socket.AF_UNIX); s.settimeout(2)
    try:
        s.connect(path); return "yes"
    except Exception:
        return "no"
rt = os.environ.get("XDG_RUNTIME_DIR") or "/run/user/%d" % os.getuid()
bus = os.path.join(rt, "bus")
way = sorted(glob.glob(os.path.join(rt, "wayland-*[!.lock]")))
way = [w for w in way if not w.endswith(".lock")]
print("bus=" + conn(bus))
print("wayland=" + (conn(way[0]) if way else "none"))
s = socket.socket(socket.AF_INET); s.settimeout(3)
try:
    s.connect(("1.1.1.1", 443)); print("internet=yes")
except Exception:
    print("internet=no")
'
run_case() {  # $1 dbus value
  python3 -I -c '
import importlib.machinery, importlib.util, subprocess, sys
spec = importlib.util.spec_from_loader("crate", importlib.machinery.SourceFileLoader("crate", sys.argv[1] + "/crate"))
m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
cmd, fds = m.bwrap_argv("off", ["python3", "-I", "-c", sys.argv[2]], sys.argv[3])
r = subprocess.run(cmd, pass_fds=fds, capture_output=True, text=True, timeout=90)
print(r.stdout, end="")
print("probe exit", r.returncode, r.stderr[-300:] if r.returncode else "", end="\n")
' "$HERE" "$PROBE" "$1"
}
rc=0
echo "== dbus off"; off=$(run_case off); echo "$off"
echo "== dbus on";  on=$(run_case on);   echo "$on"
echo "$off" | grep -q '^bus=no$'        && echo "PASS: bus hidden when dbus off"  || { echo "FAIL: bus reachable with dbus off"; rc=1; }
echo "$off" | grep -q '^internet=no$'   && echo "PASS: no internet with dbus off" || { echo "FAIL: internet reachable"; rc=1; }
echo "$off" | grep -q '^wayland=yes$'   && echo "PASS: wayland reachable" || echo "NOTE: wayland not reachable or absent (check the session)"
echo "$on"  | grep -q '^bus=yes$'       && echo "PASS: bus reachable when dbus on" || { echo "FAIL: bus not reachable with dbus on"; rc=1; }
echo "$on"  | grep -q '^internet=no$'   && echo "PASS: no internet with dbus on" || { echo "FAIL: internet reachable with dbus on"; rc=1; }
exit $rc
