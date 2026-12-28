"""Quick controls: network, Bluetooth, HDR, quiet, wallpaper, volume. Nothing is polled: PipeWire, BlueZ, NetworkManager,
Flux and the settings files report changes."""
import json
import os
import re
import shutil
import subprocess

from gi.repository import Gio, GLib

from .feeds import CONFIG, FLUX, PROPS, SESSION, SYSTEM, Feed, launch, line, output, read

DND = CONFIG / "cosmic/com.system76.CosmicNotifications/v1/do_not_disturb"
HDR = CONFIG / "cosmic/com.system76.CosmicComp/v1/hdr_outputs"
SINK = os.environ.get("CONTROLS_SINK", "@DEFAULT_AUDIO_SINK@")


def current():
    """(PipeWire's fixed name for the output in use, the name people read)"""
    text = output("wpctl", "inspect", SINK)
    fixed, name = (re.search(rf'node\.{key} = "(.*)"', text) for key in ("name", "description"))
    return fixed[1] if fixed else "", line(name[1]) if name else "No output"


def outputs():
    """Every sound output there is now: {PipeWire's fixed name: the name people read}."""
    try:
        found = {one["name"]: line(one.get("description") or one["name"]) for one in json.loads(output("pactl", "--format=json", "list", "sinks"))}
    except (ValueError, KeyError, TypeError):
        found = {}
    fixed, name = current()
    return {**({fixed: name} if fixed else {}), **found}


def called(fixed, name, labels):
    """What the widget shows for an output: the person's own label for it, else the name the system reports."""
    label = labels.get(fixed) if isinstance(labels, dict) else None
    return line(label) if isinstance(label, str) and label.strip() else name


def audio():
    text = output("wpctl", "get-volume", SINK)
    found = re.search(r"([\d.]+)", text)
    fixed, name = current()
    volume = round(float(found[1]) * 100) if found else 0
    muted = "MUTED" in text or not found
    level = "muted" if muted or not volume else "low" if volume < 34 else "medium" if volume < 67 else "high"
    return {"volume": volume, "muted": muted, "output": name, "output_id": fixed,
            "volume_icon": f"audio-volume-{level}-symbolic"}


def bluez():
    """(adapter path, on, names of the connected devices)"""
    objects = (SYSTEM.call("org.bluez", "/", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects") or [{}])[0]
    adapter, on, names = None, False, []
    for path, faces in objects.items():
        if "org.bluez.Adapter1" in faces:
            adapter, on = path, on or faces["org.bluez.Adapter1"].get("Powered", False)
        device = faces.get("org.bluez.Device1", {})
        if device.get("Connected"):
            names.append(line(device.get("Alias", "Connected")))
    return adapter, on, names


def bluetooth():
    adapter, on, names = bluez()
    return {"bluetooth": on, "bluetooth_name": "None" if not adapter else names[0] if names else "On" if on else "Off",
            "bluetooth_icon": f"bluetooth-{'active' if on else 'disabled'}-symbolic"}


def network():
    def prop(path, iface, key):
        return SYSTEM.get("org.freedesktop.NetworkManager", path, iface, key)
    nm = "org.freedesktop.NetworkManager"
    main = prop("/org/freedesktop/NetworkManager", nm, "PrimaryConnection")
    kind = prop(main, nm + ".Connection.Active", "Type") if main and main != "/" else None
    wifi = kind == "802-11-wireless"
    icon = "wireless-connected" if wifi else "wired" if kind else "wired-disconnected"
    return {"network": bool(kind), "network_name": (line(prop(main, nm + ".Connection.Active", "Id") or "Wi-Fi") if wifi
                                                    else "Wired" if kind == "802-3-ethernet"
                                                    else "Online" if kind else "Offline"),
            "network_icon": f"network-{icon}-symbolic"}


def files():
    # the last four: whether there is anything behind these buttons on this desktop
    return {"has_hdr": bool(shutil.which("cosmic-hdr")), "has_quiet": bool(shutil.which("cosmic-notifications")),
            "has_settings": bool(shutil.which("cosmic-settings")), "has_wallpaper": bool(shutil.which("cosmic-ext-flux-daemon")),
            "dnd": read(DND) == "true", "hdr": bool(re.search(r"\benabled:\s*true", read(HDR)))}


def wallpaper():
    playing = SESSION.get(*FLUX, FLUX[0], "Playing")
    return {"wallpaper": bool(playing), "wallpaper_name": "Off" if playing is None else "Moving" if playing else "Still",
            "wallpaper_icon": f"media-playback-{'pause' if playing else 'start'}-symbolic"}


def put(path, text):
    """Whole file or nothing, as the desktop's own settings are written."""
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.name}.{os.getpid()}")
    temporary.write_text(text)
    temporary.replace(path)


class Controls(Feed):
    name, kinds = "controls", ("controls",)
    PARTS = {"audio": audio, "bluetooth": bluetooth, "network": network, "files": files, "wallpaper": wallpaper}

    def begin(self):
        self.state, self.stale = {}, set(self.PARTS)
        self.stops += [
            SYSTEM.listen("org.bluez", None, None, lambda *a: self.changed("bluetooth")),
            SYSTEM.listen("org.freedesktop.NetworkManager", PROPS, "/org/freedesktop/NetworkManager",
                          lambda *a: self.changed("network")),
            # Flux reports its frame rate every second; only play and pause matter here.
            SESSION.listen(FLUX[0], PROPS, FLUX[1],
                           lambda *a: self.changed("wallpaper") if "Playing" in a[5].unpack()[1] else None)]
        number = Gio.bus_watch_name(Gio.BusType.SESSION, FLUX[0], Gio.BusNameWatcherFlags.NONE,
                                    lambda *a: self.changed("wallpaper"), lambda *a: self.changed("wallpaper"))
        self.stops.append(lambda: Gio.bus_unwatch_name(number))
        for path in (DND, HDR):
            path.parent.mkdir(parents=True, exist_ok=True)
            monitor = Gio.File.new_for_path(str(path.parent)).monitor_directory(Gio.FileMonitorFlags.WATCH_MOVES, None)
            monitor.connect("changed", lambda *a: self.changed("files"))
            self.stops.append(monitor.cancel)
        self.running = True
        self.listen()

    def end(self):
        self.running = False
        super().end()

    def listen(self):
        """`pactl subscribe` says when the sound changes. PipeWire may restart; so does this."""
        def again():
            if self.running and not [stop for stop in self.stops if stop is quit]:
                self.listen()
            return GLib.SOURCE_REMOVE

        def heard(source, condition):
            text = source.readline() if condition & GLib.IO_IN else ""
            if text:
                if "sink" in text or "server" in text:
                    self.changed("audio")
                return GLib.SOURCE_CONTINUE
            process.wait()
            if quit in self.stops:
                self.stops.remove(quit)
                GLib.timeout_add_seconds(3, again)
            return GLib.SOURCE_REMOVE

        def quit():
            process.terminate()
        try:
            process = subprocess.Popen(["pactl", "subscribe"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
                                       bufsize=1, env={**os.environ, "LC_ALL": "C.UTF-8"})
        except OSError:
            return
        self.stops.append(quit)
        GLib.io_add_watch(process.stdout, GLib.IO_IN | GLib.IO_HUP, heard)
        self.changed("audio")

    def changed(self, part):
        self.stale.add(part)
        self.soon()

    def value(self):
        while self.stale:
            self.state.update(self.PARTS[self.stale.pop()]())
        labels = next((chosen.get("outputs") for _name, chosen in self.mine()), None)       # there is only one of these widgets
        return {**self.state, "output": called(self.state.get("output_id"), self.state.get("output", ""), labels)}

    def do(self, name, what, *rest):
        if what == "vol" and rest:
            output("wpctl", "set-volume", SINK, f"{min(100, max(0, round(float(rest[0]))))}%")
        elif what == "mute":
            output("wpctl", "set-mute", SINK, "toggle")
        elif what == "bluetooth":
            adapter, on, _ = bluez()
            if adapter:
                SYSTEM.call("org.bluez", adapter, PROPS, "Set",
                            GLib.Variant("(ssv)", ("org.bluez.Adapter1", "Powered", GLib.Variant("b", not on))))
        elif what == "hdr":
            launch("cosmic-hdr", "try", "off" if files()["hdr"] else "on")      # asks whether to keep it
        elif what == "dnd":
            put(DND, "false" if files()["dnd"] else "true")
        elif what == "wallpaper":
            SESSION.call(*FLUX, FLUX[0], "Pause" if wallpaper()["wallpaper"] else "Play")
        elif what == "open" and rest and rest[0] in ("network", "sound", ""):
            launch("cosmic-settings", *filter(None, rest[:1]))
