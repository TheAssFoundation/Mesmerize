# SPDX-License-Identifier: GPL-3.0-only
"""What a login, a logout and the next login leave in the journal (JRN27). For guest.sh of mesmer-login:
mesmer-login/tests/guest.sh OVERLAY OUT packaging/mesmerize-cosmic-session/tests/guest-logout.py"""
import sys, time
sys.path.insert(0, "/".join(__file__.split("/")[:-4]) + "/mesmer-login/tests")
from drive import Guest

g = Guest()
AS = "runuser -u kim -- env HOME=/home/kim XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "
PORTAL = "org.freedesktop.impl.portal.desktop.cosmic.service"
def login(name):
    g.check(f"{name}: the login screen", g.until("pgrep -af sddm-greeter", "sddm-greeter", 60)); time.sleep(8); g.check(f"{name}: the password is taken", g.login())
    g.check(f"{name}: the desktop", g.until("pgrep -u kim -ax cosmic-panel", "cosmic-panel", 40)); time.sleep(10)
    g.run(AS + "busctl --user call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.Settings ReadAll as 0")
    g.check(f"{name}: the portal works", g.until(AS + f"systemctl --user is-active {PORTAL}", "active", 10)); g.shot(name)
try:
    print(g.run("[ ! -x /usr/bin/mesmer-gtk ] || mesmer-gtk scan"))
    login("first")
    start = time.time()
    g.run(AS + "busctl --user call com.system76.CosmicSession /com/system76/CosmicSession com.system76.CosmicSession Exit")
    g.check("logged out", g.until("pgrep -u kim -x cosmic-session || echo none", "none", 20), f"{time.time() - start:.1f} s")
    time.sleep(3)
    login("second")
    log = g.run("journalctl -b -o short-monotonic --no-pager"); (g.out / "journal.txt").write_text(log)
    for what in ("SCTK dispatch error", "Failed to create watcher", "Error dispatching event loop", "dumped core", "Ignoring duplicate name",
                 "shortcuts custom config error", "Libei client error", "not registered for cosmic-toplevel-info", "Error reading from session socket"):
        n = sum(what in line for line in log.splitlines()); g.check(f"none of: {what}", n == 0, n)
    print(g.run("journalctl -b -p 3 -o cat --no-pager | sort | uniq -c | sort -rn | head -40"))
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
