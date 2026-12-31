# SPDX-License-Identifier: GPL-3.0-only
"""Log in, use a program that brings the desktop portals up, then restart the computer from the desktop: what does the way down write?
The journal comes over the serial line, because everything else is gone by then:
GUEST_APPEND="systemd.journald.forward_to_console=1 systemd.journald.max_level_console=info" """
import re, time
from drive import Guest

BAD = ["Failed to create watcher", "SCTK dispatch error", "Error dispatching event loop", "Error reading events from display", "dumped core"]
g = Guest()
try:
    g.check("the greeter runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 60)); time.sleep(5)
    g.check("logged in", g.login())
    g.check("the desktop runs", g.until("pgrep -u kim -af cosmic-panel", "cosmic-panel", 30)); time.sleep(8)
    user = "runuser -u kim -- env XDG_RUNTIME_DIR=/run/user/1000 "
    g.run(user + "systemctl --user start xdg-desktop-portal.service org.freedesktop.impl.portal.desktop.cosmic.service xdg-desktop-portal-gtk.service")
    g.check("the portals run", g.until("pgrep -af xdg-desktop-portal-cosmic", "/usr/lib/xdg", 20)); time.sleep(3)
    print(g.run("cat /proc/[0-9]*/comm | sort | uniq -c | grep -E 'portal|flux|osd|mesmer-engine'"))
    print(g.run(user + "systemctl --user show cosmic-panel.scope cosmic-ext-flux-daemon.service session.slice -p Id,CPUWeight; systemctl show 'session-*.scope' -p Id,CPUWeight; systemd-inhibit --list --no-pager | cat"))
    g.shot("desktop")
    start = time.monotonic(); before = (g.out / "serial.log").stat().st_size
    g.run("systemd-run --on-active=0.3 --timer-property=AccuracySec=10ms systemctl reboot")
    while time.monotonic() - start < 60:
        try: g.do("query-status")
        except Exception: break
        time.sleep(0.1)
    print(f"       down after {time.monotonic() - start:.1f} s")
    text = re.sub(r"\x1b\[[0-9;]*m", "", (g.out / "serial.log").read_bytes()[before:].decode(errors="replace")); (g.out / "way-down.txt").write_text(text)
    at = [re.search(r"\[ *([0-9.]+)\][^\n]*" + what, text) for what in ("reboot requested", "Stopping Session 2")]
    held = float(at[1][1]) - float(at[0][1]) if all(at) else 99
    g.check("the desktop holds the restart up for less than a second", held < 1, f"{held:.2f} s")
    g.check("the way down was recorded", "reboot" in text.lower())
    for line in BAD:
        n = text.count(line); g.check(f"none of: {line}", n == 0, n)
    print("       and, not counted as an error by the wallpaper program itself, Broken pipe:", text.count("Io error: Broken pipe"))
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
