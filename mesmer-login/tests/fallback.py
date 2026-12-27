# SPDX-License-Identifier: GPL-3.0-only
"""The compositor does not work (BREAK_COMP=1 in guest.sh): the previous login screen is there by itself, and works."""
import time
from drive import Guest, brightness

g = Guest()
try:
    g.check("the login screen gave up its place", g.until("ls /etc/sddm.conf.d", "10-", 30) and g.until("ls /etc/sddm.conf.d | grep -c 20-mesmer", "0", 40))
    g.check("the previous greeter runs", g.until("pgrep -af sddm-greeter | grep astronaut", "astronaut", 60))
    time.sleep(8); g.shot("fallback")
    g.check("and is on the display", brightness(g.out / "fallback.ppm") > 5)
    print(g.run("systemctl is-active sddm; journalctl -b -u mesmer-login-fallback --no-pager -o cat"))
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
