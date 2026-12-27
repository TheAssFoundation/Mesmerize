# SPDX-License-Identifier: GPL-3.0-only
"""Safe mode and process protection in a real login (SDDM, logind, systemd). For guest.sh of mesmer-login:
mesmer-login/tests/guest.sh OVERLAY OUT packaging/mesmerize-cosmic-session/tests/guest-recovery.py"""
import json, sys, time
sys.path.insert(0, "/".join(__file__.split("/")[:-4]) + "/mesmer-login/tests")
from drive import Guest

g = Guest()
AS = "runuser -u kim -- env HOME=/home/kim XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus "
C, S = "/home/kim/.config", "/home/kim/.local/state"
def login(name):
    g.check(f"{name}: the login screen", g.until("pgrep -af sddm-greeter", "sddm-greeter", 60)); time.sleep(8)
    g.shot(f"{name}-login"); g.type("test\n")
    g.check(f"{name}: the desktop", g.until("pgrep -u kim -ax cosmic-panel", "cosmic-panel", 40)); time.sleep(12); g.shot(name)
def logout():
    g.run(AS + "busctl --user call com.system76.CosmicSession /com/system76/CosmicSession com.system76.CosmicSession Exit")
    g.until("pgrep -u kim -x cosmic-session || echo none", "none", 20); time.sleep(2)
environ = lambda name: g.run(f"tr '\\0' '\\n' < /proc/$(pgrep -u kim -x {name} | head -1)/environ")
tree = lambda: g.run(f"cd {C} && find cosmic -type f | sort | xargs sha256sum")
def ledger(): return {s["id"]: s for s in json.loads(g.run(f"cat {S}/mesmerize/recovery/ledger.json"))["services"]}
try:
    g.run(AS + "sh -c 'mkdir -p ~/.config/systemd/user/graphical-session.target.wants ~/.config/autostart; "
          "printf \"[Service]\\nExecStart=/usr/bin/sleep 9999\\n\" > ~/.config/systemd/user/mine.service; ln -s ../mine.service ~/.config/systemd/user/graphical-session.target.wants/'")
    print(g.run("cat /var/lib/sddm/state.conf; ls /usr/share/wayland-sessions"))
    g.run("sed -i 's/cosmic.desktop/mesmerize-safe.desktop/' /var/lib/sddm/state.conf")
    g.run(AS + "mesmerize-safe-mode next on"); before = tree()
    login("safe")
    env = environ("cosmic-panel"); comp = g.run("pgrep -u kim -ax cosmic-comp"); print(comp)
    g.check("the stock compositor", "/usr/lib/cosmic-hdr" not in g.run("readlink /proc/$(pgrep -u kim -x cosmic-comp | head -1)/exe"))
    g.check("its own settings", f"XDG_CONFIG_HOME={S}/mesmerize/safe-mode/session/config" in env and "MESMERIZE_SAFE_MODE=1" in env)
    g.check("no Flux, nothing the user added", "active" not in g.run(AS + "systemctl --user is-active cosmic-ext-flux-daemon mine mesmer-clock").replace("inactive", ""))
    g.check("no GTK launchers", "mesmer-gtk" not in env)
    g.check("the user's settings are untouched", tree() == before)
    g.check("the Recovery page is open", "cosmic-settings" in g.run("pgrep -u kim -af 'cosmic-settings process-protection'"))
    logout()
    print(g.run("cat /var/lib/sddm/state.conf"))
    login("normal")
    env = environ("cosmic-panel")
    g.check("the HDR compositor again", "/usr/lib/cosmic-hdr" in g.run("readlink /proc/$(pgrep -u kim -x cosmic-comp | head -1)/exe"))
    g.check("nothing of safe mode left", "SAFE_MODE" not in env and "XDG_CONFIG_HOME" not in env and "SAFE" not in g.run(AS + "systemctl --user show-environment")
            and "session" not in g.run(f"ls {S}/mesmerize/safe-mode"), env if "SAFE" in env else "")
    g.check("Flux and what the user added run again", g.run(AS + "systemctl --user is-active cosmic-ext-flux-daemon mine").split() == ["active", "active"])
    # the Users page's pictures, set the way it does it
    session = "$(tr '\\0' '\\n' < /proc/$(pgrep -u kim -x cosmic-panel | head -1)/environ | grep -E '^(PATH|XDG_|WAYLAND_DISPLAY)' | tr '\\n' ' ')"
    g.run("setsid " + AS + session + " cosmic-settings users > /tmp/users.log 2>&1 &"); time.sleep(7); g.shot("users")
    # process protection: every part is ended the hard way, one after the other
    time.sleep(6)
    for name, part in ledger().items():
        if part["desired"] != "running": continue
        old = part["pid"]; start = time.time(); g.run(f"kill -9 {old}")
        while time.time() - start < 30:
            now = ledger()[name]
            if now["phase"] == "ready" and now["pid"] not in (None, old): break
            time.sleep(0.2)
        g.check(f"{name} is back", now["phase"] == "ready" and now["pid"] != old and g.run(f"kill -0 {now['pid']} && echo there").strip() == "there", f"{time.time() - start:.1f} s, {now['last_failure_class']}")
    time.sleep(3); g.shot("after-kills")
    bus = AS + "busctl --user call net.mesmerize.Recovery1 /net/mesmerize/Recovery1 net.mesmerize.Recovery1 "
    g.run(bus + "SetProtection b false"); g.run("pkill -9 -u kim -x cosmic-launcher"); time.sleep(8)
    g.check("switched off by the user: it stays down", ledger()["cosmic-launcher"]["phase"] != "ready" and not g.run("pgrep -u kim -x cosmic-launcher").strip())
    g.run(bus + "SetProtection b true")
    g.check("switched on: it is started", g.until("pgrep -u kim -ax cosmic-launcher", "cosmic-launcher", 15))
    failed = g.run(f"cat {S}/mesmerize/safe-mode/failed 2>/dev/null").strip()
    g.check("the login counts as one that worked", failed == "", failed)
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
