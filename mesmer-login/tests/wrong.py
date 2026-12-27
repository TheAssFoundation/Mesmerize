# SPDX-License-Identifier: GPL-3.0-only
"""A wrong password: filmed, so the message can be seen."""
import time
from drive import Guest

g = Guest()
try:
    g.check("the greeter runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 60))
    time.sleep(6); g.type("nope\n"); g.film("wrong", 7)
    g.check("refused", "LoginFailed" in g.run("journalctl -b --no-pager | grep LoginFailed"))
finally:
    g.end()
