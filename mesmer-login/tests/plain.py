# SPDX-License-Identifier: GPL-3.0-only
"""Nobody has logged in yet and there is no video (NEW=1 in guest.sh): plain wallpaper and clock, login works. Then the count of starts without a login."""
import time
from drive import Guest, brightness

g = Guest()
if (g.work / "home/.local/state/mesmer-login/wallpaper").exists():
    print("this one is for a computer nobody has logged in to: start guest.sh with NEW=1"); g.do("quit"); raise SystemExit(2)
try:
    g.check("the greeter runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 60))
    time.sleep(20); g.shot("plain-login")
    g.check("something is on the display", brightness(g.out / "plain-login.ppm") > 10)
    g.check("no video program", "flux" not in g.run("pgrep -af cosmic-ext-flux-daemon"))
    g.type("test\n"); frames = g.film("film", 12); g.shot("plain-desktop")
    print(f"       dark: {sum(brightness(f) < 8 for _, f in frames)} of {len(frames)} pictures")
    g.check("the desktop runs", g.until("pgrep -u kim -af cosmic-panel", "cosmic-panel", 20))
    # the count of starts, as the service does it
    start = "systemctl restart mesmer-login-boot; cat /var/lib/mesmer-login/tries; ls /etc/sddm.conf.d"
    first = g.run(start); g.check("a start after a login counts from one", first.startswith("1") and "20-mesmer" in first, repr(first))
    second = g.run(start); g.check("a second one without a login is still this screen", second.startswith("2") and "20-mesmer" in second, repr(second))
    third = g.run(start); g.check("then the previous login screen is back", "20-mesmer" not in third, repr(third))
    g.check("on", "20-mesmer" in g.run("mesmer-login on; ls /etc/sddm.conf.d"))
    g.check("off", "20-mesmer" not in g.run("mesmer-login off; ls /etc/sddm.conf.d"))
    g.check("sddm may start nothing else", "active" != g.run("runuser -u sddm -- systemctl --no-ask-password start tuned.service 2>&1; echo $?").strip().splitlines()[-1] and
            g.run("runuser -u sddm -- systemctl --no-ask-password stop sddm.service > /dev/null 2>&1; echo $?").strip() != "0")
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
