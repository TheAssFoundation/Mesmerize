#!/usr/bin/env python3
"""Quick controls for the desktop widget.

  controls.py watch            print the state as one JSON line, again on every change
  controls.py vol PERCENT      volume of the current output
  controls.py mute|bluetooth|hdr|dnd|wallpaper    switch it over
"watch" also brings the cards back when a screen returns (a TV switched off and on): see reopen_cards.
Nothing is polled: PipeWire, BlueZ, NetworkManager, Flux and the settings files report changes.
"""
import functools, json, os, re, subprocess, sys
from pathlib import Path
import gi
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, Gio, GLib

CONF = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config") / "cosmic"
DND = CONF / "com.system76.CosmicNotifications/v1/do_not_disturb"
HDR = CONF / "com.system76.CosmicComp/v1/hdr_outputs"
SINK = os.environ.get("CONTROLS_SINK", "@DEFAULT_AUDIO_SINK@")
FLUX = ("io.github.franz_net.CosmicExtFlux1", "/io/github/franz_net/CosmicExtFlux")
PROPS = "org.freedesktop.DBus.Properties"
ENV = {**os.environ, "LC_ALL": "C.UTF-8"}


def out(*cmd):
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=5, env=ENV).stdout
    except (OSError, subprocess.TimeoutExpired):
        return ""


def read(path):
    try:
        return path.read_text().strip()
    except OSError:
        return ""


def call(bus, name, path, iface, method, args=None):
    """The answer, or None when the service is absent (it is never started for this)."""
    try:
        return bus.call_sync(name, path, iface, method, args, None,
                             Gio.DBusCallFlags.NO_AUTO_START, 3000, None).unpack()
    except GLib.Error:
        return None


@functools.cache  # GLib drops a bus nobody holds, and every subscription on it
def system():
    return Gio.bus_get_sync(Gio.BusType.SYSTEM)


@functools.cache  # GLib drops a bus nobody holds, and every subscription on it
def session():
    return Gio.bus_get_sync(Gio.BusType.SESSION)


def audio():
    text = out("wpctl", "get-volume", SINK)
    found = re.search(r"([\d.]+)", text)
    name = re.search(r'node\.description = "(.*)"', out("wpctl", "inspect", SINK))
    volume = round(float(found[1]) * 100) if found else 0
    muted = "MUTED" in text or not found
    level = "muted" if muted or not volume else "low" if volume < 34 else "medium" if volume < 67 else "high"
    return {"volume": volume, "muted": muted, "output": name[1] if name else "No output",
            "volume_icon": f"audio-volume-{level}-symbolic"}


def bluez():
    """(adapter path, on, names of the connected devices)"""
    objects = (call(system(), "org.bluez", "/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects") or [{}])[0]
    adapter, on, names = None, False, []
    for path, faces in objects.items():
        if "org.bluez.Adapter1" in faces:
            adapter, on = path, on or faces["org.bluez.Adapter1"].get("Powered", False)
        device = faces.get("org.bluez.Device1", {})
        if device.get("Connected"):
            names.append(device.get("Alias", "Connected"))
    return adapter, on, names


def bluetooth():
    adapter, on, names = bluez()
    return {"bluetooth": on, "bluetooth_name": "None" if not adapter else names[0] if names else "On" if on else "Off",
            "bluetooth_icon": f"bluetooth-{'active' if on else 'disabled'}-symbolic"}


def network():
    def prop(path, iface, key):
        return (call(system(), "org.freedesktop.NetworkManager", path, PROPS, "Get",
                     GLib.Variant("(ss)", (iface, key))) or [None])[0]
    nm = "org.freedesktop.NetworkManager"
    main = prop("/org/freedesktop/NetworkManager", nm, "PrimaryConnection")
    kind = prop(main, nm + ".Connection.Active", "Type") if main and main != "/" else None
    wifi = kind == "802-11-wireless"
    icon = "wireless-connected" if wifi else "wired" if kind else "wired-disconnected"
    return {"network": bool(kind), "network_name": (prop(main, nm + ".Connection.Active", "Id") if wifi
                                                    else "Wired" if kind == "802-3-ethernet"
                                                    else "Online" if kind else "Offline"),
            "network_icon": f"network-{icon}-symbolic"}


def files():
    return {"dnd": read(DND) == "true", "hdr": bool(re.search(r"\benabled:\s*true", read(HDR)))}


def wallpaper():
    playing = (call(session(), *FLUX, PROPS, "Get", GLib.Variant("(ss)", (FLUX[0], "Playing"))) or [None])[0]
    return {"wallpaper": bool(playing), "wallpaper_name": "Off" if playing is None else "Moving" if playing else "Still",
            "wallpaper_icon": f"media-playback-{'pause' if playing else 'start'}-symbolic"}


def reopen_cards():
    """A screen that goes away takes the cards on it along, and eww 0.6.0 goes on believing they are open. Newer eww
    reloads itself when a screen comes back; this does the same from outside. Remove it once that eww is released."""
    display, due = Gdk.Display.get_default(), None

    def reload():
        nonlocal due
        due = None
        # eww restarts this script while it reloads, so the command must not end with it
        subprocess.Popen(["eww", "--config", str(Path(__file__).resolve().parent), "reload"], start_new_session=True,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return False

    def came(*_):  # one second after the last one: the screen has its size and scale by then
        nonlocal due
        if due:
            GLib.source_remove(due)
        due = GLib.timeout_add(1000, reload)

    if display:
        display.connect("monitor-added", came)
    return display


def watch():
    state, waiting, shown = {}, {}, None

    def refresh(part):
        nonlocal shown
        waiting.pop(part, None)
        state.update(part())
        line = json.dumps(state)
        if len(state) == size and line != shown:
            shown = line
            print(line, flush=True)
        return False

    def soon(part):  # several signals in a row are one change
        if part not in waiting:
            waiting[part] = GLib.timeout_add(60, refresh, part)

    parts = (audio, bluetooth, network, files, wallpaper)
    size = sum(len(part()) for part in parts)
    match = Gio.DBusSignalFlags.NONE
    system().signal_subscribe("org.bluez", None, None, None, None, match, lambda *a: soon(bluetooth))
    system().signal_subscribe("org.freedesktop.NetworkManager", PROPS, None, "/org/freedesktop/NetworkManager", None,
                              match, lambda *a: soon(network))
    # Flux reports its frame rate every second; only play and pause matter here.
    session().signal_subscribe(FLUX[0], PROPS, None, FLUX[1], None, match,
                               lambda *a: soon(wallpaper) if "Playing" in a[5].unpack()[1] else None)
    Gio.bus_watch_name(Gio.BusType.SESSION, FLUX[0], Gio.BusNameWatcherFlags.NONE,
                       lambda *a: soon(wallpaper), lambda *a: soon(wallpaper))
    monitors = []
    for path in (DND, HDR):
        path.parent.mkdir(parents=True, exist_ok=True)
        monitor = Gio.File.new_for_path(str(path.parent)).monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, None)
        monitor.connect("changed", lambda *a: soon(files))
        monitors.append(monitor)

    def listen():
        def line(source, condition):
            text = source.readline() if condition & GLib.IO_IN else ""
            if text:
                if "sink" in text or "server" in text:
                    soon(audio)
                return True
            process.wait()
            GLib.timeout_add_seconds(3, listen)  # PipeWire restarted
            return False
        try:
            process = subprocess.Popen(["pactl", "subscribe"], stdout=subprocess.PIPE, text=True, bufsize=1, env=ENV)
        except OSError:
            return False
        GLib.io_add_watch(process.stdout, GLib.IO_IN | GLib.IO_HUP, line)
        soon(audio)
        return False

    display = reopen_cards()  # held here: the signal goes with it
    listen()
    for part in parts:
        refresh(part)
    GLib.MainLoop().run()


def put(path, text):
    """Whole file or nothing, as the desktop's own settings are written."""
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.name}.{os.getpid()}")
    temporary.write_text(text)
    temporary.replace(path)


def main(what, value=None):
    if what == "watch":
        watch()
    elif what == "vol":
        subprocess.run(["wpctl", "set-volume", SINK, f"{min(100, max(0, round(float(value))))}%"])
    elif what == "mute":
        subprocess.run(["wpctl", "set-mute", SINK, "toggle"])
    elif what == "bluetooth":
        adapter, on, _ = bluez()
        if adapter:
            call(system(), "org.bluez", adapter, PROPS, "Set",
                 GLib.Variant("(ssv)", ("org.bluez.Adapter1", "Powered", GLib.Variant("b", not on))))
    elif what == "hdr":
        subprocess.run(["cosmic-hdr", "try", "off" if files()["hdr"] else "on"])  # asks whether to keep it
    elif what == "dnd":
        put(DND, "false" if files()["dnd"] else "true")
    elif what == "wallpaper":
        call(session(), *FLUX, FLUX[0], "Pause" if wallpaper()["wallpaper"] else "Play")
    else:
        sys.exit(__doc__)


main(*sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
