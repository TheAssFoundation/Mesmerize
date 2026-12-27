# SPDX-License-Identifier: GPL-3.0-only
"""The computer starts while the television is off (27 December 2026, after a power cut); it is switched on later.
GUEST_APPEND=video=Virtual-1:d guest.sh OVERLAY OUT nodisplay.py: the kernel holds the display for disconnected."""
import time
from drive import Guest, brightness

g = Guest()
STATUS = "/sys/class/drm/card*-Virtual-1/status"
try:
    g.check("no display at the start", g.run(f"cat {STATUS}").strip() == "disconnected", g.run(f"cat {STATUS}"))
    g.check("the login screen was tried and ended", g.until("journalctl -b --no-pager -o cat", "Backend initialized without output", 60))
    time.sleep(10)
    g.check("no login screen while there is no display", g.run("pgrep -af sddm-greeter || echo none").strip() == "none")
    starts = lambda: int(g.run("journalctl -b --no-pager -o cat | grep -c 'Greeter starting'"))
    before = starts(); time.sleep(10)
    g.check("nothing is tried again and again meanwhile", before == starts() == 1, f"{before}, {starts()}")
    print(g.run(f"for s in {STATUS}; do echo on > $s; cat $s; done")); on = time.monotonic()
    g.check("the login screen comes by itself", g.until("pgrep -af sddm-greeter", "sddm-greeter", 40), f"{time.monotonic() - on:.1f} s")
    time.sleep(8); g.shot("display-on")
    g.check("it is the Mesmerize one", "astronaut" not in g.run("pgrep -af sddm-greeter") and "20-mesmer" in g.run("ls /etc/sddm.conf.d"))
    g.check("and is on the display", brightness(g.out / "display-on.ppm") > 5)
    g.check("the password is taken", g.login())
    g.check("the login works", g.until("pgrep -u kim -ax cosmic-panel", "cosmic-panel", 40)); time.sleep(8); g.shot("desktop")
    g.check("the video goes on on the desktop", g.run("pgrep -u kim -af flux-daemon").count("--at") == 1, g.run("pgrep -u kim -af flux-daemon"))
    print(g.run("journalctl -b -u mesmer-login-fallback --no-pager -o cat"))
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
