# SPDX-License-Identifier: GPL-3.0-only
"""A real login with GTK programs started the way people start them, and the night light on a kernel display with a gamma table.
For guest.sh of mesmer-login: PYTHONPATH=mesmer-login/tests, mesmer-login/tests/guest.sh OVERLAY OUT mesmer-gtk/tests/guest.py"""
import re, sys, time
sys.path.insert(0, "/".join(__file__.split("/")[:-3]) + "/mesmer-login/tests")
from drive import Guest

g = Guest()
KIM = "runuser -u kim -- env HOME=/home/kim $(tr '\\0' '\\n' < /proc/$(pgrep -u kim -x cosmic-panel | head -1)/environ | grep -E '^(PATH|XDG_|WAYLAND_DISPLAY|DBUS_|DISPLAY|DCONF_)' | tr '\\n' ' ') "
try:
    print(g.run("mesmer-gtk scan; ls /var/lib/mesmer-gtk/bin | tr '\\n' ' '; modprobe vkms; ls /dev/dri"))
    g.check("the greeter runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 60))
    time.sleep(8); g.check("the password is taken", g.login())
    g.check("the desktop runs", g.until("pgrep -u kim -af cosmic-panel", "cosmic-panel", 40)); time.sleep(8)
    env = g.run("tr '\\0' '\\n' < /proc/$(pgrep -u kim -x cosmic-panel | head -1)/environ | grep -E '^(PATH|XDG_DATA_DIRS|LD_PRELOAD)='")
    print(env)
    g.check("the launchers come first", re.search(r"^PATH=[^:]*cosmic-hdr:/var/lib/mesmer-gtk/bin:", env, re.M) and "LD_PRELOAD" not in env)
    g.check("no second set of D-Bus services", "Ignoring duplicate" not in g.run("journalctl -b -t dbus-broker-launch -o cat"))
    maps = lambda name: g.run(f"for p in $(pgrep -u kim -f '{name}'); do grep -hoE '(gtk-nocsd|mesmer-gtk).so' /proc/$p/maps; done | sort -u").split()
    both = ["gtk-nocsd.so", "mesmer-gtk.so"]
    # Not gtk-launch: that one also calls the program over D-Bus, which starts a second copy past the launcher.
    g.run("D=/var/lib/mesmer-gtk/share/applications; setsid " + KIM + "gio launch $D/org.gnome.DiskUtility.desktop > /tmp/disks.log 2>&1 &"); start = time.monotonic()
    while maps("^/usr/bin/gnome-disks") != both and time.monotonic() - start < 30: time.sleep(0.5)
    print(f"       Disks after {time.monotonic() - start:.1f} s"); time.sleep(5)
    g.check("one Disks, not two", g.run("pgrep -u kim -fc '^/usr/bin/gnome-disks'").strip() == "1", g.run("pgrep -u kim -af gnome-disks"))
    g.check("started from a desktop file that D-Bus could start: Disks", maps("^/usr/bin/gnome-disks") == both, maps("^/usr/bin/gnome-disks")); g.shot("disks")
    g.run("pkill -x gnome-disks"); time.sleep(1)
    g.run("D=/var/lib/mesmer-gtk/share/applications; [ -e $D/org.gnome.Calculator.desktop ] || D=/usr/share/applications; setsid " + KIM + "gio launch $D/org.gnome.Calculator.desktop > /tmp/calc.log 2>&1 &"); time.sleep(5)
    g.check("started from its desktop file: Calculator", maps("^/usr/bin/gnome-calculator|^gnome-calculator") == both); g.shot("calculator")
    g.check("nothing about Handy or themes in the journal", not re.search(r"Handy|gtk-application-prefer|theme", g.run("journalctl -b _UID=1000 -o cat | grep -iE 'gnome-|gtk' ")))
    others = g.run("for p in $(grep -lE 'gtk-nocsd|mesmer-gtk.so' /proc/[0-9]*/maps 2>/dev/null | cut -d/ -f3); do tr '\\0' ' ' < /proc/$p/cmdline; echo; done | sort -u").strip()
    # GTK-NoCSD's own helper starts the program without it when it crashes
    others = "\n".join(line for line in others.splitlines() if " GTKNoCSD " not in line)
    g.check("nothing else has them", others.count("\n") == 0 and "gnome-calculator" in others, others)
    # switched off: the next start is the program as it comes
    g.run("pkill -x gnome-calculato"); print(g.run(KIM + "mesmer-gtk off")); g.run("setsid " + KIM + "sh -c 'gnome-calculator' > /dev/null 2>&1 &"); time.sleep(5)
    g.check("switched off: no trace of it", maps("^/usr/bin/gnome-calculator|^gnome-calculator") == [], maps("^/usr/bin/gnome-calculator|^gnome-calculator")); g.shot("calculator-off"); g.run(KIM + "mesmer-gtk on")
    # night light
    table = "modetest -M vkms -p 2>/dev/null | grep -A12 'GAMMA_LUT:' | head -14"
    print(g.run("modetest -M vkms -c 2>/dev/null | head -4")); before = g.run(table)
    store = "/home/kim/.config/cosmic/net.mesmerize.Display/v1"
    put = lambda text: g.run(f"runuser -u kim -- sh -c 'mkdir -p {store}; printf %s \"{text}\" > {store}/.n; mv {store}/.n {store}/night_light'")
    g.run(f"runuser -u kim -- mkdir -p {store}"); put("(enabled: true, kelvin: 3400, schedule: Always)")
    seen = g.run(f"for i in $(seq 60); do echo ==; {table}; done").split("==\n")[1:]
    time.sleep(3); warm = g.run(table); put("(enabled: false)"); time.sleep(3); after = g.run(table)
    (g.out / "gamma.txt").write_text(f"before\n{before}\nwarm\n{warm}\nafter\n{after}\nsteps\n" + "\n".join(seen))
    print("before", before, "warm", warm, "after", after)
    g.check("a table while it is on, none before and after", before == after != warm)
    g.check("it comes slowly", len(set(seen)) > 3, len(set(seen)))
    print(g.run("journalctl -b _COMM=cosmic-comp -o cat | grep -iE 'night|gamma|vkms|panick' | tail -5"))
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
