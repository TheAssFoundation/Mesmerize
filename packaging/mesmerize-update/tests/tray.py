#!/usr/bin/env python3
"""The tray icon of arch-update with this package installed: its menu says Mesmerize Update and a click starts it.
Usage: tray.py PKGDIR   (needs bubblewrap, dbus-run-session, arch-update). Everything runs on a private bus and home."""
import os, subprocess, sys, tempfile, time
if len(sys.argv) == 2:
    pkg, w = os.path.abspath(sys.argv[1]), tempfile.mkdtemp()
    os.makedirs(w + "/bin"); os.makedirs(w + "/home/.local/state/arch-update")
    for n in ("", "_time", "_packages", "_aur", "_flatpak"):
        open(f"{w}/home/.local/state/arch-update/last_updates_check{n}", "w").write("foo 1 -> 2\n" if n in ("", "_packages") else "")
    open(w + "/home/.local/state/arch-update/tray_icon", "w").write("arch-update-blue")
    for n in ("mesmerize-update", "arch-update", "xdg-terminal-exec"):
        open(f"{w}/bin/{n}", "w").write(f'#!/bin/sh\necho "{n} $*" >> {w}/calls\n' + ('exec "$@"\n' if n[0] == "x" else ""))
        os.chmod(f"{w}/bin/{n}", 0o755)
    over = ["--tmpfs", "/usr/local/share"]
    for d in ("/usr/local/share/applications", "/usr/share/locale/en"):
        over += ["--ro-bind", pkg + d, d]
    r = subprocess.run(["bwrap", "--ro-bind", "/", "/", "--ro-bind", os.path.dirname(os.path.abspath(__file__)), "/mnt", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--bind", w, w, *over,
                        "--clearenv", "--setenv", "HOME", w + "/home", "--setenv", "PATH", w + "/bin:/usr/bin", "--setenv", "LANG", "en_US.UTF-8",
                        "--setenv", "XDG_RUNTIME_DIR", w, "--setenv", "XDG_DATA_DIRS", "/usr/local/share:/usr/share", "--die-with-parent",
                        "dbus-run-session", "--", sys.executable, "/mnt/tray.py", "inside", w])
    subprocess.run(["rm", "-rf", w]); sys.exit(r.returncode)
from gi.repository import Gio, GLib
w = sys.argv[2]; bus = Gio.bus_get_sync(Gio.BusType.SESSION)
XML = """<node><interface name="org.kde.StatusNotifierWatcher"><method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
<property name="IsStatusNotifierHostRegistered" type="b" access="read"/><property name="ProtocolVersion" type="i" access="read"/></interface></node>"""
items = []
def call(c, sender, path, iface, method, args, inv): items.append(sender); inv.return_value(None)
bus.register_object("/StatusNotifierWatcher", Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0], call,
                    lambda c, s, p, i, n: GLib.Variant("b", True) if n[0] == "I" else GLib.Variant("i", 0), None)
Gio.bus_own_name_on_connection(bus, "org.kde.StatusNotifierWatcher", 0, None, None)
loop = GLib.MainContext.default()
def wait(what, seconds=10):
    end = time.time() + seconds
    while time.time() < end and not what(): loop.iteration(False) or time.sleep(0.02)
    return what()
tray = subprocess.Popen(["/usr/lib/arch-update/arch-update-tray"]); bad = 0
def ok(text, good):
    global bad; bad += not good; print("PASS " if good else "FAIL ", text)
def ask(path, iface, method, args):
    out = []; bus.call(items[0], path, iface, method, args, None, 0, 5000, None, lambda b, r: out.append(b.call_finish(r)))
    wait(lambda: out); return out[0].unpack() if out else None
calls = lambda: open(w + "/calls").read() if os.path.exists(w + "/calls") else ""
ok("the tray icon starts", bool(wait(lambda: items)))
labels = str(ask("/MenuBar", "com.canonical.dbusmenu", "GetLayout", GLib.Variant("(iias)", (0, -1, ["label"]))))
ok('its menu says "Run Mesmerize Update"', "Run Mesmerize Update" in labels); ok("and never Arch-Update", "Arch-Update" not in labels)
ask("/StatusNotifierItem", "org.kde.StatusNotifierItem", "Activate", GLib.Variant("(ii)", (0, 0)))
ok("a click starts mesmerize-update in a terminal", bool(wait(lambda: "\nmesmerize-update" in calls())) and calls().startswith("xdg-terminal-exec"))
ok("and not arch-update", "\narch-update" not in "\n" + calls())
tray.terminate(); tray.wait(); print(bad, "failed"); sys.exit(bool(bad))
