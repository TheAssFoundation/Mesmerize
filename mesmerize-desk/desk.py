#!/usr/bin/python3
# Mesmerize Desk v2
"""Local GTK controls for KWin and COSMIC, with an opt-in FFmpeg Wayland wallpaper."""

import argparse
import contextlib
import json
import math
import os
import random
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

ID = "net.byteswarm.MesmerizeDesk"
MARK = "# Mesmerize Desk v2"
DATA = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
ROOT = DATA / ID
PROGRAM = ROOT / "desk.py"
PREFS = CONFIG / ID / "preferences.json"
AUTO = CONFIG / "autostart" / (ID + ".desktop")
DEFAULT = Path.home() / "Videos" / "ffmpeg-wallpaper"
FILE = Path(__file__).resolve()
MINERAL = "/usr/lib/qt6/plugins/kwin/effects/configs/kwin_liquidglass_config.so"


def atomic_write(path, data):
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as temp:
        temp.write(data)
    try:
        os.replace(temp.name, path)
    finally:
        Path(temp.name).unlink(missing_ok=True)


def ensure_owned(path):
    if (
        not path.is_absolute()
        or path.is_symlink()
        or (
            path.exists()
            and (
                not path.is_file()
                or not {MARK.encode(), LEGACY_MARK.encode()}.intersection(
                    path.read_bytes()[:96].splitlines()
                )
            )
        )
    ):
        raise RuntimeError(f"Leaving unrelated file alone: {path}")


def entry(name, icon, args, extra=""):
    raw = str(PROGRAM)
    if any(ord(ch) < 32 for ch in raw):
        raise RuntimeError("Invalid installation path")
    raw = "".join(
        chr(92) + ch if ch in ('"', chr(92), "$", chr(96)) else ch for ch in raw
    )
    arg = raw.replace(chr(92), chr(92) * 2).replace("%", "%%")
    return f"""[Desktop Entry]
{MARK}
Type=Application
Name={name}
Terminal=false
Exec=/usr/bin/python3 "{arg}" {args}
Icon={icon}
Categories=Settings;DesktopSettings;
{extra}""".encode()


UNIT_NAME = "mesmerize-wallpaper.service"
UNIT = CONFIG / "systemd" / "user" / UNIT_NAME
WANTED = UNIT.parent / "graphical-session.target.wants" / UNIT_NAME
DESK_STYLE = CONFIG / ID / "mineral-desk"
LEGACY_MARK = "# Mesmerize Desk v1"


def unit_text():
    # A user-selected media path is never interpolated in the unit or a shell.
    program = str(PROGRAM)
    if not PROGRAM.is_absolute() or any(ord(c) < 32 for c in program):
        raise RuntimeError("Invalid installation path")
    program = program.replace(chr(92), chr(92) * 2).replace('"', chr(92) + '"')
    program = program.replace("%", "%%").replace("$", "$$")
    return f"""{MARK}
[Unit]
Description=Mesmerize video wallpaper
PartOf=graphical-session.target
After=graphical-session.target
StartLimitIntervalSec=180
StartLimitBurst=6

[Service]
Type=exec
ExecStart=/usr/bin/python3 -u "{program}" --service
Restart=on-failure
RestartSec=5
TimeoutStopSec=8
KillMode=control-group

[Install]
WantedBy=graphical-session.target
""".encode()


def ctl(*args, check=True):
    try:
        p = subprocess.run(
            ["systemctl", "--user", *args],
            stdin=subprocess.DEVNULL,
            text=True,
            capture_output=True,
            timeout=20,
        )
    except (OSError, subprocess.TimeoutExpired) as e:
        raise RuntimeError(f"Cannot reach your user service manager. {e}") from None
    if check and p.returncode:
        raise RuntimeError(
            (p.stderr or p.stdout or "User service command failed").strip()
        )
    return p


def enabled():
    return WANTED.is_symlink() and WANTED.resolve() == UNIT.resolve() and UNIT.is_file()


def check_login_files():
    ensure_owned(UNIT)
    ensure_owned(AUTO)
    if (WANTED.exists() or WANTED.is_symlink()) and not (
        WANTED.is_symlink() and WANTED.resolve() == UNIT.resolve()
    ):
        raise RuntimeError(f"Unexpected service link at {WANTED}")


def autostart(enable):
    check_login_files()
    if enable:
        ensure_owned(PROGRAM)
        if not PROGRAM.is_file():
            raise RuntimeError("Install Mesmerize Desk for this account first.")
        atomic_write(UNIT, unit_text())
        ctl("daemon-reload")
        ctl("enable", UNIT_NAME)
        if not enabled():
            raise RuntimeError("Service enable did not create the expected user link.")
    elif UNIT.exists() or WANTED.is_symlink():
        ctl("disable", UNIT_NAME)
    # Never delete an old entry before its replacement is successfully enabled.
    if AUTO.exists():
        AUTO.unlink()
        ctl("daemon-reload")


def has_player():
    try:
        from gi.repository import Gio, GLib

        bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        return bus.call_sync(
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            GLib.Variant("(s)", (ID,)),
            GLib.VariantType.new("(b)"),
            Gio.DBusCallFlags.NONE,
            3000,
            None,
        ).unpack()[0]
    except (ImportError, RuntimeError):
        return False
    except Exception as err:
        raise RuntimeError(
            f"Unable to check the existing Desk process. {err}"
        ) from None


def install(remove=False, login=False):
    items = {
        PROGRAM: FILE.read_bytes(),
        DATA / "applications" / (ID + ".desktop"): entry(
            "Mesmerize Desk",
            "preferences-desktop-display",
            "--show",
            "StartupWMClass=mesmerize-desk\nKeywords=Wallpaper;VRR;HDR;Mineral Glass;Tahoe;\n",
        ),
        DATA / "applications" / (ID + ".Wallpaper.desktop"): entry(
            "Mesmerize Wallpaper",
            "preferences-desktop-wallpaper",
            "--wallpaper",
            "Keywords=Wallpaper;FFmpeg;Video;Shuffle;Mesmerize;\n",
        ),
        DATA / "applications" / (ID + ".Tahoe.desktop"): entry(
            "Tahoe • Mesmerize", "assle", "--tahoe"
        ),
    }
    for path in items:
        ensure_owned(path)
    check_login_files()
    if remove:
        if UNIT.exists():
            ctl("stop", UNIT_NAME)
        autostart(False)
        if UNIT.exists():
            UNIT.unlink()
            ctl("daemon-reload")
        for path in reversed(list(items)):
            path.unlink(missing_ok=True)
        with contextlib.suppress(OSError):
            ROOT.rmdir()
        print(
            "Removed menu entries and the login service. Preferences and videos kept."
        )
        return
    migrate = AUTO.is_file() or enabled()
    if login and not ctl("is-active", UNIT_NAME, check=False).returncode:
        ctl("stop", UNIT_NAME)
    if login and has_player():
        # Only ask our own single-instance app to stop video. An open preferences
        # window is never closed by the installer.
        subprocess.run(
            ["/usr/bin/python3", str(FILE), "--stop"],
            timeout=40,
            stdin=subprocess.DEVNULL,
            check=True,
        )
        for _ in range(20):
            if not has_player():
                break
            time.sleep(0.1)
        else:
            raise RuntimeError(
                "Close the existing Mesmerize Desk window, then run the installer again."
            )
    for path, data in items.items():
        atomic_write(path, data)
    if login or migrate:
        autostart(True)
    else:
        atomic_write(UNIT, unit_text())
    print("Installed Mesmerize Desk, Mesmerize Wallpaper and Tahoe for your account.")
    if login:
        print("Login playback enabled for", preferences()["folder"])
        ctl("reset-failed", UNIT_NAME, check=False)
        ctl("restart", UNIT_NAME)
        print("User service started. Open Mesmerize Wallpaper for controls.")
    elif migrate:
        print("Kept login playback enabled. The new player starts at next login.")
    else:
        print("Enable Play after login in Mesmerize Wallpaper.")


def service_ready():
    # The user manager receives the display from the desktop. Never guess a socket.
    if not os.environ.get("WAYLAND_DISPLAY"):
        if os.environ.get("XDG_SESSION_TYPE") == "x11":
            return False
        raise RuntimeError("Waiting for the Wayland login environment.")
    if os.environ.get("XDG_SESSION_TYPE") == "x11":
        return False
    end = time.monotonic() + 15
    while not peer_path():
        if time.monotonic() >= end:
            raise RuntimeError("The session's Wayland socket is not ready.")
        time.sleep(0.5)
    return True


def running_background():
    # Only observe the current user's existing wallpaper. Do not stop it.
    for f in Path("/proc").glob("[0-9]*/comm"):
        try:
            if f.stat().st_uid == os.getuid() and f.read_text().strip() == "cosmic-bg":
                return True
        except OSError:
            pass
    return False


def login_report():
    print("Saved wallpaper:", preferences())
    print("Login enabled:", enabled())
    if UNIT.exists():
        print(
            "Service:",
            ctl("is-active", UNIT_NAME, check=False).stdout.strip() or "unknown",
        )
    print("Controls: Mesmerize Wallpaper")


def preferences():
    try:
        data = json.loads(PREFS.read_text())
        path = Path(data["folder"]).expanduser()
        if not path.is_absolute():
            raise ValueError
        rate = int(data["fps"])
        height = int(data["height"])
        if rate not in (24, 30, 60) or height not in (720, 1080, 2160):
            raise ValueError
        return dict(folder=str(path), fps=rate, height=height, fade=bool(data["fade"]))
    except (ValueError, KeyError, TypeError, OSError):
        return dict(folder=str(DEFAULT), fps=30, height=1080, fade=True)


def shuffled(folder, previous=None):
    # Wildcard behavior: consider every local regular file regardless of extension.
    candidates = [
        f for f in Path(folder).iterdir() if not f.name.startswith(".") and f.is_file()
    ]
    random.shuffle(candidates)
    if len(candidates) > 1 and candidates[0] == previous:
        candidates[0], candidates[-1] = candidates[-1], candidates[0]
    return candidates


def video_ok(path):
    # Avoid ever opening playlist URLs or treating cover art as a movie.
    cmd = [
        "ffprobe",
        "-v",
        "error",
        "-protocol_whitelist",
        "file,pipe",
        "-select_streams",
        "V:0",
        "-show_entries",
        "stream=codec_type:format=format_name",
        "-of",
        "json",
        "-i",
        str(path),
    ]
    p = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=9)
    if p.returncode:
        return False
    info = json.loads(p.stdout)
    fmt = info.get("format", {}).get("format_name", "")
    return (
        bool(info.get("streams"))
        and fmt not in {"image2", "image2pipe", "hls", "concat", "dash"}
        and not fmt.endswith("_pipe")
    )


def command(path, width, height, fps):
    vf = (
        f"fps={fps},scale={width}:{height}:force_original_aspect_ratio=increase:"
        f"flags=fast_bilinear,crop={width}:{height},setsar=1"
    )
    return [
        "ffmpeg",
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-threads",
        "3",
        "-filter_threads",
        "2",
        "-protocol_whitelist",
        "file,pipe",
        "-i",
        str(path),
        "-map",
        "0:V:0",
        "-an",
        "-sn",
        "-dn",
        "-vf",
        vf,
        "-pix_fmt",
        "bgr0",
        "-threads",
        "1",
        "-f",
        "rawvideo",
        "pipe:1",
    ]


def canvas_size(w, h, limit):
    # Decode once for all monitors. Cap both dimensions on portrait and ultrawide outputs.
    scale = min(1, limit / max(1, min(w, h)), round(limit * 16 / 9) / max(w, h, 1))
    return tuple(max(2, round(v * scale / 2) * 2) for v in (w, h))


def stop_proc(proc):
    if proc is not None and proc.poll() is None:
        with contextlib.suppress(ProcessLookupError):
            proc.terminate()


class Decoder:
    """Single worker. Allow at most one pending video frame on the UI thread."""

    def __init__(self, pref, width, height, frame, status):
        self.pref, self.w, self.h = pref.copy(), width, height
        self.frame, self.status = frame, status
        self.cancel = threading.Event()
        self.busy = threading.Semaphore(1)
        self.proc = None

    def stop(self):
        self.cancel.set()
        stop_proc(self.proc)

    def emit(self, fn, *args):
        def send():
            if not self.cancel.is_set():
                fn(*args)
            return False

        GLib.idle_add(send)

    def stream(self, path):
        n = 0
        fps = self.pref["fps"]
        started = time.monotonic()
        with subprocess.Popen(
            command(path, self.w, self.h, fps),
            stdout=subprocess.PIPE,
            stdin=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            bufsize=-1,
        ) as p:
            self.proc = p
            try:
                while not self.cancel.is_set():
                    buf = bytearray(self.w * self.h * 4)
                    if p.stdout.readinto(buf) != len(buf):
                        break
                    if n == 0:
                        self.emit(self.status, "Playing  ·  " + path.name)
                        started = time.monotonic()
                    if self.cancel.wait(max(0, started + n / fps - time.monotonic())):
                        break
                    if time.monotonic() - started - n / fps > 0.25:
                        started = time.monotonic() - n / fps
                    while not self.cancel.is_set():
                        if self.busy.acquire(timeout=0.1):
                            break
                    if self.cancel.is_set():
                        break

                    def deliver(raw=buf, first=n == 0):
                        try:
                            if not self.cancel.is_set():
                                self.frame(raw, self.w, self.h, first)
                        finally:
                            self.busy.release()
                        return False

                    GLib.idle_add(deliver)
                    n += 1
            finally:
                self.proc = None
                if p.poll() is None and self.cancel.is_set():
                    stop_proc(p)
                try:
                    p.wait(0.8)
                except subprocess.TimeoutExpired:
                    p.kill()
        return n

    def run(self):
        previous = None
        while not self.cancel.is_set():
            try:
                files = shuffled(self.pref["folder"], previous)
            except OSError as e:
                self.emit(self.status, str(e))
                if self.cancel.wait(5):
                    break
                continue
            played = 0
            for path in files:
                if self.cancel.is_set():
                    return
                try:
                    if not video_ok(path) or self.cancel.is_set():
                        continue
                    if self.stream(path):
                        previous = path
                        played += 1
                except (OSError, subprocess.TimeoutExpired, ValueError) as e:
                    if not self.cancel.is_set():
                        self.emit(self.status, f"Skipped {path.name} · {e}")
            if not played and not self.cancel.is_set():
                self.emit(
                    self.status, "Waiting for a playable video in the selected folder…"
                )
                self.cancel.wait(5)


# Display controls. Only the currently connected Wayland compositor owns outputs.
def _screen_run(*argv):
    try:
        p = subprocess.run(
            argv,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            timeout=30,
            text=True,
            errors="replace",
            env=dict(os.environ, LC_ALL="C"),
        )
    except FileNotFoundError:
        pkg = {"wayland-info": "wayland-utils", "kscreen-doctor": "libkscreen"}.get(
            argv[0], argv[0]
        )
        raise RuntimeError(f"Install {pkg} for {argv[0]}.") from None
    except (OSError, subprocess.TimeoutExpired) as e:
        raise RuntimeError(f"Cannot run {argv[0]} here. {e}") from None
    # kscreen-doctor can report an apply failure on stdout and exit 0.
    if p.returncode or "applying config failed!" in p.stdout.lower():
        raise RuntimeError(
            f"{argv[0]} failed. " + (p.stdout + "\n" + p.stderr).strip()[-480:]
        )
    if argv[:2] == ("cosmic-hdr", "status"):
        return (p.stdout + "\n" + p.stderr).strip()
    return p.stdout


def peer_path():
    display = os.environ.get("WAYLAND_DISPLAY") or "wayland-0"
    path = os.path.join(os.environ.get("XDG_RUNTIME_DIR", ""), display)
    if os.path.isabs(path) and not os.environ.get("WAYLAND_SOCKET"):
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as conn:
                conn.settimeout(1)
                conn.connect(path)
                pid, _, _ = struct.unpack(
                    "3i", conn.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12)
                )
                return os.readlink(f"/proc/{pid}/exe").removesuffix(" (deleted)")
        except OSError:
            pass
    return ""


def detect_backend():
    exe = os.path.basename(peer_path())
    if exe in ("kwin_wayland", "cosmic-comp"):
        return "kwin" if exe == "kwin_wayland" else "cosmic"
    try:
        registry = _screen_run("wayland-info")
    except RuntimeError:
        return "unknown"
    found = [
        b
        for b, protocol in (
            ("kwin", "kde_output_management_v2"),
            ("cosmic", "zcosmic_output_manager_v1"),
        )
        if re.search(r"(?m)^\s*interface:\s*['\"]?" + protocol + r"\b", registry)
    ]
    return found[0] if len(found) == 1 else "unknown"


def _kwin_outputs(raw):
    for o in json.loads(raw)["outputs"]:
        if not o.get("enabled", True) or not o.get("connected", True):
            continue
        mode = next(
            (m for m in o["modes"] if str(m["id"]) == str(o["currentModeId"])), None
        )
        if mode is None:
            continue
        vrr = {0: "off", 1: "on", 2: "auto"}.get(o.get("vrrPolicy"))
        yield dict(
            name=o["name"],
            width=mode["size"]["width"],
            height=mode["size"]["height"],
            hz=float(mode["refreshRate"]),
            vrr=vrr,
            hdr=o.get("hdr"),
            wcg=o.get("wcg"),
            auto=vrr is not None,
        )


def _cosmic_outputs(raw):
    # Parse just the line-oriented subset emitted by cosmic-randr list --kdl.
    header = r'(?m)^[ \t]*output\s+"([^"\n]+)"\s+enabled=#?true\s*\{[ \t]*$'
    for block in re.split(r'(?m)(?=^[ \t]*output\s+")', raw):
        head = re.match(header, block)
        if not head:
            continue
        modes = re.findall(
            r"(?m)^[ \t]*mode +(\d+) +(\d+) +(\d+) +[^\n]*?\bcurrent=#?true\b", block
        )
        if len(modes) != 1:
            continue
        width, height, mhz = map(int, modes[0])
        fields = dict(
            re.findall(
                r'(?m)^[ \t]*(adaptive_sync(?:_support)?)[ \t]+#?"?(\w+)"?[ \t]*$',
                block,
            )
        )
        support = fields.get("adaptive_sync_support")
        state = {"true": "on", "false": "off", "automatic": "auto"}.get(
            fields.get("adaptive_sync")
        )
        if support not in ("true", "requires_modeset"):
            state = None
        yield dict(
            name=head.group(1),
            width=width,
            height=height,
            hz=mhz / 1000,
            vrr=state,
            hdr=None,
            wcg=None,
            auto=support == "true" and state is not None,
        )


def read_outputs(backend):
    if backend not in ("cosmic", "kwin"):
        raise RuntimeError(
            "Cannot identify this Wayland session. Install wayland-utils and refresh."
        )
    try:
        out = (
            list(_kwin_outputs(_screen_run("kscreen-doctor", "-j")))
            if backend == "kwin"
            else list(_cosmic_outputs(_screen_run("cosmic-randr", "list", "--kdl")))
        )
        if (
            not out
            or len(set(o["name"] for o in out)) != len(out)
            or any(
                not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_-]*", o["name"])
                or any(type(o[k]) is not int or o[k] <= 0 for k in ("width", "height"))
                or not math.isfinite(o["hz"])
                or o["hz"] <= 0
                or any(type(o[k]) not in (bool, type(None)) for k in ("hdr", "wcg"))
                for o in out
            )
        ):
            raise ValueError("missing or ambiguous current mode")
        return out
    except (ValueError, TypeError, AttributeError, KeyError, OverflowError) as e:
        raise RuntimeError(
            f"Could not read {backend} display modes. Refresh or open Display Settings. {e}"
        ) from None


def apply_output(backend, output_dict, setting, value):
    name = output_dict.get("name")

    def fresh():
        if detect_backend() != backend:
            raise RuntimeError(
                "Compositor changed. Refresh displays before continuing."
            )
        live = next((o for o in read_outputs(backend) if o["name"] == name), None)
        if not live or any(
            live[k] != output_dict.get(k) for k in ("width", "height", "hz")
        ):
            raise RuntimeError(
                "Display or active mode changed. Check Display Settings and refresh."
            )
        return live

    o = fresh()
    if o != output_dict:
        raise RuntimeError(
            "Display settings changed. Refresh displays before continuing."
        )
    if setting == "vrr" and value in ("on", "off", "auto") and o["vrr"] is not None:
        if value == "auto" and not o["auto"]:
            raise RuntimeError("Automatic VRR is unavailable here. Choose On or Off.")
        action = (
            "vrrpolicy." + {"off": "never", "on": "always", "auto": "automatic"}[value]
        )
    elif (
        setting == "hdr"
        and type(value) is bool
        and backend == "kwin"
        and o["hdr"] is not None
    ):
        action = ("hdrAndWcg." if o["wcg"] is not None else "hdr.") + (
            "enable" if value else "disable"
        )
    else:
        raise RuntimeError(
            "This display does not expose that setting. Refresh displays."
        )
    expected = {setting: value}
    if action.startswith("hdrAndWcg."):
        expected["wcg"] = value
    if backend == "kwin":
        _screen_run("kscreen-doctor", f"output.{name}.{action}")
    else:
        args = (
            "cosmic-randr",
            "mode",
            name,
            str(o["width"]),
            str(o["height"]),
            "--refresh",
            format(o["hz"], ".3f"),
            "--adaptive-sync",
            {"off": "false", "on": "true", "auto": "automatic"}[value],
        )
        _screen_run(*args, "--test")
        if fresh() != o:
            raise RuntimeError(
                "Display changed during the mode test. Refresh and retry."
            )
        _screen_run(*args)
    for delay in (0.12, 0.45):
        time.sleep(delay)
        result = fresh()
        if all(result[k] == v for k, v in expected.items()):
            return result
    raise RuntimeError(
        f"{name} did not confirm the requested {setting.upper()} setting. Check Display Settings."
    )


# COSMIC single-output refresh presets. Reuses the helpers in screens.py.
def _cosmic_refresh_snapshot():
    if detect_backend() != "cosmic":
        raise RuntimeError(
            "Refresh presets require a COSMIC compositor. Refresh displays."
        )
    raw = _screen_run("cosmic-randr", "list", "--kdl")
    blocks = re.split(r'(?m)(?=^[ \t]*output[ \t]+")', raw.strip())
    active = []
    for block in filter(str.strip, blocks):
        h = re.match(
            r'^[ \t]*output[ \t]+"([A-Za-z0-9_][A-Za-z0-9_-]*)"[ \t]+enabled=#?(true|false)[ \t]*\{',
            block,
        )
        if not h:
            raise RuntimeError(
                "Cannot verify the COSMIC output list. Open Display Settings."
            )
        if h[2] == "true":
            active.append(block)
    if len(active) != 1 or re.search(r"(?m)^\s*mirroring\s", active[0]):
        raise RuntimeError("Refresh presets require one active, unmirrored display.")
    block = active[0]
    try:
        (output,) = _cosmic_outputs(block)
    except (OverflowError, ValueError):
        raise RuntimeError(
            "Cannot verify the current COSMIC mode. Refresh displays."
        ) from None
    if (output["width"], output["height"]) != (3840, 2160) or output["hz"] <= 0:
        raise RuntimeError("Refresh presets need a current 3840 × 2160 mode.")
    scale = re.findall(r"(?m)^[ \t]*scale[ \t]+(\d+(?:\.\d+)?)[ \t]*$", block)
    if len(scale) != 1 or not 0 < float(scale[0]) < math.inf:
        raise RuntimeError("Cannot verify display scale. Open Display Settings.")
    state = tuple(
        sorted(
            re.findall(
                r"(?m)^[ \t]*(adaptive_sync(?:_support)?|transform|serial_number|description)[ \t]+(.+)$",
                block,
            )
        )
    )
    modes = re.findall(
        r"(?m)^[ \t]*mode[ \t]+3840[ \t]+2160[ \t]+(\d+)(?=[ \t]|$)", block
    )
    choices = [hz for hz in (60, 120) if str(hz * 1000) in modes]
    return output, choices, (float(scale[0]), state)


def refresh_choices(output_dict):
    """Offer only exact rates the selected, live COSMIC display advertises."""
    try:
        live, choices, _ = _cosmic_refresh_snapshot()
    except RuntimeError:
        return []
    return choices if live == output_dict else []


def change_refresh(output_dict, hz):
    if type(hz) is not int or hz not in (60, 120):
        raise RuntimeError("Choose 60 or 120 Hz.")
    before = _cosmic_refresh_snapshot()
    output, choices, settings = before
    if output != output_dict or hz not in choices:
        raise RuntimeError(
            "Display changed or this mode is unavailable. Refresh displays."
        )
    if output["hz"] == hz:
        return output
    # Omit --scale and --adaptive-sync so the compositor retains the originals.
    # Reapplying scale from rounded KDL would lose sub-percent precision.
    args = (
        "cosmic-randr",
        "mode",
        output["name"],
        "3840",
        "2160",
        "--refresh",
        f"{hz:.3f}",
    )
    _screen_run(*args, "--test")
    if _cosmic_refresh_snapshot() != before:
        raise RuntimeError("Display changed during the mode test. Refresh and retry.")
    _screen_run(*args)
    for delay in (0.15, 0.55, 1):
        time.sleep(delay)
        current, available, after = _cosmic_refresh_snapshot()
        if (
            current == dict(output, hz=float(hz))
            and after == settings
            and hz in available
        ):
            return current
    raise RuntimeError(
        "Could not confirm refresh, scale and adaptive sync. Check Display Settings."
    )


# Temporary copy of the installed Tahoe applet.
def stage(source, base, single=False):
    """Patch only a newly created copy. The installed plasmoid is read-only here."""
    target = Path(base) / "plasma/plasmoids/TahoeLauncher"
    shutil.copytree(source, target)
    ui = target / "contents/ui"

    def replace(name, before, after):
        p = ui / name
        text = p.read_text(encoding="utf-8")
        if text.count(before) != 1:
            raise RuntimeError(
                f"Unrecognized Tahoe version in {name}. Try plasmawindowed TahoeLauncher."
            )
        p.write_text(text.replace(before, after), encoding="utf-8")

    if single:
        # One surface avoids focus moving to the applet host on a second compositor.
        p = ui / "MenuRepresentation.qml"
        menu = p.read_text(encoding="utf-8")
        first, second, third = (
            "PlasmaCore.Dialog {",
            "property int iconSize:",
            "onVisibleChanged:",
        )
        if not all(menu.count(x) == 1 for x in (first, second, third, "FocusScope {")):
            raise RuntimeError(
                "Tahoe layout has changed. Try plasmawindowed TahoeLauncher."
            )
        menu = (
            menu[: menu.index(first)]
            + """Item {
    id: root
    anchors.fill: parent
    Layout.minimumWidth: Math.min(650, Math.max(320, Qt.application.screens[0].width - 64))
    Layout.minimumHeight: Math.min(590, Math.max(280, Qt.application.screens[0].height - 86))
    function toggle() { if (Window.window) Window.window.close() }
    function reset() { main.reset() }
    """
            + menu[menu.index(second) : menu.index(third)]
            + """
    FocusScope {
        id: fs
        anchors.fill: parent
        focus: true
        property real innerPadding: 14
        MainView {
            id: main
            anchors.fill: parent
            anchors.margins: fs.innerPadding
        }
        Keys.onPressed: event => {
            if (event.key == Qt.Key_Escape) root.toggle()
        }
    }
"""
            + menu[menu.index("function refreshModel()") :]
        )
        p.write_text(menu, encoding="utf-8")
        replace("main.qml", "CompactRepresentation { }", "MenuRepresentation { }")
        replace(
            "MainView.qml",
            "id: searchBar",
            """id: searchBar
            Component.onCompleted: Qt.callLater(function() { searchBar.textField.forceActiveFocus() })""",
        )
        old = "favoritesModel.portOldFavorites(Plasmoid.configuration.favoriteApps);"
        if old in (ui / "main.qml").read_text(encoding="utf-8"):
            replace("main.qml", old, "if (Plasmoid.configuration.favoriteApps) " + old)
        return

    replace(
        "MenuRepresentation.qml",
        "function popupPosition(width, height) {",
        """function popupPosition(width, height) {
        if (Qt.application.name === "plasmawindowed") {
            const bounds = Qt.application.screens[0]
            return Qt.point(Math.max(0, Math.round((bounds.width-width)/2)), Math.max(0, Math.round((bounds.height-height)/2)))
        }""",
    )
    replace(
        "CompactRepresentation.qml",
        "    MouseArea",
        """    Timer {
        running: Qt.application.name === "plasmawindowed"
        interval: 320
        onTriggered: if (root.dashWindow) root.dashWindow.visible = true
    }

    Timer {
        id: finishTahoe
        interval: 1200
        onTriggered: if (root.Window.window) root.Window.window.close()
    }
    Connections {
        target: root.dashWindow
        function onVisibleChanged() {
            if (!root.dashWindow.visible) finishTahoe.restart()
        }
    }

    MouseArea""",
    )
    old = "favoritesModel.portOldFavorites(Plasmoid.configuration.favoriteApps);"
    if old in (ui / "main.qml").read_text(encoding="utf-8"):
        replace("main.qml", old, "if (Plasmoid.configuration.favoriteApps) " + old)


def launch():
    if not shutil.which("plasmawindowed"):
        raise RuntimeError("Install plasma-workspace for plasmawindowed.")
    dirs = os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    data = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
    source = Path("/usr/share/plasma/plasmoids/TahoeLauncher")
    if (data / "plasma/plasmoids/TahoeLauncher").exists():
        raise RuntimeError(
            "Your local Tahoe overrides the system applet. Use plasmawindowed TahoeLauncher directly."
        )
    if not (source / "metadata.json").is_file():
        raise RuntimeError(
            "TahoeLauncher is missing from /usr/share/plasma/plasmoids. Check the mineral-glass package."
        )
    with tempfile.TemporaryDirectory(prefix="mesmerize-tahoe-") as overlay:
        stage(source, overlay, detect_backend() == "cosmic")
        child = dict(os.environ, XDG_DATA_DIRS=overlay + ":" + dirs)
        return subprocess.run(["plasmawindowed", "TahoeLauncher"], env=child).returncode


def bindings():
    global gi, Gio, GLib, Gtk, Gdk
    import gi

    gi.require_version("Gtk", "3.0")
    gi.require_version("Gdk", "3.0")
    from gi.repository import Gdk, Gio, GLib, Gtk


class Movie:
    def __init__(self, app, status):
        self.app = app
        self.status = status
        self.layers = []
        self.worker = None
        self.new = None
        self.old = None
        self.change = 0
        self.initial_check = 0
        self.display = Gdk.Display.get_default()
        for event in ("monitor-added", "monitor-removed"):
            self.display.connect(event, self.changed)

    def changed(self, *_):
        if self.worker:
            if self.change:
                GLib.source_remove(self.change)
            self.change = GLib.timeout_add(600, self.rebuild)

    def rebuild(self):
        self.change = 0
        try:
            self.play(self.pref)
        except Exception as e:
            self.status(str(e))
        return False

    def draw(self, win, ctx):
        if self.new is None:
            return True

        def paint(s, opacity=1):
            w, h = win.get_allocated_width(), win.get_allocated_height()
            k = max(w / s.get_width(), h / s.get_height())
            ctx.save()
            ctx.translate((w - s.get_width() * k) / 2, (h - s.get_height() * k) / 2)
            ctx.scale(k, k)
            ctx.set_source_surface(s, 0, 0)
            ctx.get_source().set_extend(cairo.EXTEND_PAD)
            ctx.paint_with_alpha(opacity)
            ctx.restore()

        if self.old is not None:
            t = min(1.0, (time.monotonic() - self.since) / 0.55)
            if t < 1:
                paint(self.old)
                paint(self.new, t * t * (3 - 2 * t))
            else:
                self.old = None
                paint(self.new)
        else:
            paint(self.new)
        return True

    def frame(self, buf, w, h, first):
        if first:
            self.old = self.new if self.pref["fade"] else None
            self.since = time.monotonic()
        self.new = cairo.ImageSurface.create_for_data(
            buf, cairo.FORMAT_RGB24, w, h, w * 4
        )
        for window in self.layers:
            if not window.get_visible():
                window.show()
            window.queue_draw()

        if not self.initial_check and not self.checked:
            self.initial_check = GLib.timeout_add_seconds(9, self.verify_layer)

    def verify_layer(self):
        self.initial_check = 0
        if not self.worker or self.new is None:
            return False
        if self.layers and all(win.get_mapped() for win in self.layers):
            self.checked = True
            print("Wallpaper layer mapped.", flush=True)
        elif self.mapping_retries < 2:
            self.mapping_retries += 1
            print("Background layer did not map. Retrying.", file=sys.stderr)
            try:
                self.play(self.pref, retry=True)
            except Exception as err:
                self.status(err)
                print(err, file=sys.stderr)
        else:
            self.checked = True
            self.status(
                "Video decoded, but the background layer did not map. Try Play / restart."
            )
            print("Background layer did not map after retries.", file=sys.stderr)
        return False

    def play(self, pref, retry=False):
        if not retry:
            self.mapping_retries = 0
        self.checked = False
        global cairo
        try:
            import cairo

            gi.require_foreign("cairo")
            gi.require_version("GtkLayerShell", "0.1")
            from gi.repository import GtkLayerShell as Layer
        except (ImportError, ValueError) as e:
            raise RuntimeError(
                f"Install gtk-layer-shell, python-cairo and python-gobject. {e}"
            ) from None
        if not Layer.is_supported():
            raise RuntimeError(
                "This Wayland session has no layer shell. Refusing a normal window."
            )
        if not all(shutil.which(k) for k in ("ffmpeg", "ffprobe")):
            raise RuntimeError("Install ffmpeg for playback and ffprobe.")
        if not Path(pref["folder"]).is_absolute():
            raise RuntimeError("Select a video folder first.")
        monitors = [
            self.display.get_monitor(i) for i in range(self.display.get_n_monitors())
        ]
        if not monitors:
            raise RuntimeError("No Wayland monitor found.")
        self.stop()
        self.pref = pref.copy()
        geometry = max(
            (m.get_geometry() for m in monitors), key=lambda r: r.width * r.height
        )
        w, h = canvas_size(
            geometry.width * max(m.get_scale_factor() for m in monitors),
            geometry.height * max(m.get_scale_factor() for m in monitors),
            pref["height"],
        )
        for monitor in monitors:
            win = Gtk.Window()
            win.set_title("Mesmerize Wallpaper")
            win.set_decorated(False)
            win.set_app_paintable(True)
            win.set_accept_focus(False)
            Layer.init_for_window(win)
            Layer.set_namespace(win, "mesmerize-video")
            Layer.set_layer(win, Layer.Layer.BACKGROUND)
            Layer.set_monitor(win, monitor)
            Layer.set_keyboard_mode(win, Layer.KeyboardMode.NONE)
            Layer.set_exclusive_zone(win, -1)
            for edge in (
                Layer.Edge.TOP,
                Layer.Edge.BOTTOM,
                Layer.Edge.LEFT,
                Layer.Edge.RIGHT,
            ):
                Layer.set_anchor(win, edge, True)
            win.input_shape_combine_region(cairo.Region())
            win.connect("draw", self.draw)
            self.layers.append(win)
        self.app.hold()
        self.worker = Decoder(pref, w, h, self.frame, self.status)
        threading.Thread(target=self.worker.run, daemon=True).start()
        self.status("Loading muted wallpaper…")

    def stop(self):
        if self.initial_check:
            GLib.source_remove(self.initial_check)
            self.initial_check = 0
        if self.change:
            GLib.source_remove(self.change)
            self.change = 0
        if self.worker:
            self.worker.stop()
            self.worker = None
            self.app.release()
        for win in self.layers:
            win.destroy()
        self.layers.clear()
        self.new = self.old = None


PALETTE = """(
    palette: Dark((
        name: "Mineral Glass",
        bright_red: "#FF91A1FF",
        bright_green: "#79E8B2FF",
        bright_orange: "#FFBD7CFF",
        gray_1: "#0D141EFF",
        gray_2: "#172334FF",
        neutral_0: "#03060BFF",
        neutral_1: "#081019FF",
        neutral_2: "#111B28FF",
        neutral_3: "#273548FF",
        neutral_4: "#405165FF",
        neutral_5: "#5D7085FF",
        neutral_6: "#7F92A8FF",
        neutral_7: "#9EB0C6FF",
        neutral_8: "#BDCCDCFF",
        neutral_9: "#DEE9F2FF",
        neutral_10: "#F6FBFFFF",
        accent_blue: "#7DE5E0FF",
        accent_indigo: "#A7B9FFFF",
        accent_purple: "#CCA8FFFF",
        accent_pink: "#FF9FCEFF",
        accent_red: "#FF91A1FF",
        accent_orange: "#FFBD7CFF",
        accent_yellow: "#FFE08BFF",
        accent_green: "#79E8B2FF",
        accent_warm_grey: "#D5CACAFF",
        ext_warm_grey: "#B0A6ACFF",
        ext_orange: "#FFAA66FF",
        ext_yellow: "#FFE374FF",
        ext_blue: "#46CBDEFF",
        ext_purple: "#B089F6FF",
        ext_pink: "#FF78B1FF",
        ext_indigo: "#7F9DFFFF",
    )),
    spacing: (
        space_none: 0,
        space_xxxs: 4,
        space_xxs: 8,
        space_xs: 12,
        space_s: 16,
        space_m: 24,
        space_l: 32,
        space_xl: 48,
        space_xxl: 64,
        space_xxxl: 128,
    ),
    corner_radii: (
        radius_0: (0.0, 0.0, 0.0, 0.0),
        radius_xs: (4.0, 4.0, 4.0, 4.0),
        radius_s: (8.0, 8.0, 8.0, 8.0),
        radius_m: (16.0, 16.0, 16.0, 16.0),
        radius_l: (32.0, 32.0, 32.0, 32.0),
        radius_xl: (160.0, 160.0, 160.0, 160.0),
    ),
    neutral_tint: Some("#A6BAD1FF"),
    bg_color: Some("#0D141EFF"),
    primary_container_bg: Some("#172334FF"),
    secondary_container_bg: Some("#222D43FF"),
    text_tint: Some("#DBEDFFFF"),
    accent: Some("#7DE5E0FF"),
    success: Some("#79E8B2FF"),
    warning: Some("#FFBD7CFF"),
    destructive: Some("#FF91A1FF"),
    frosted: High,
    gaps: (0, 8),
    active_hint: 2,
    window_hint: Some("#88CDD7FF"),
    frosted_windows: true,
    frosted_system_interface: true,
    frosted_panel: true,
    frosted_applets: true,
    frosted_maximized_apps: false,
    alpha_map: (
        extremely_low: 0.845,
        extremely_low_2: 0.82192,
        very_low: 0.79885,
        very_low_2: 0.77576,
        low: 0.75269,
        low_2: 0.72961,
        medium: 0.70654,
        medium_2: 0.68346,
        high: 0.66038,
        high_2: 0.63731,
        very_high: 0.60523,
        very_high_2: 0.59115,
        extremely_high: 0.56808,
        extremely_high_2: 0.545,
    ),
    icon_theme: "breeze-dark",
    cursor_theme: None,
    font: (
        family: "Open Sans",
        weight: Normal,
        stretch: Normal,
        style: Normal,
    ),
    mono_font: (
        family: "Noto Sans Mono",
        weight: Normal,
        stretch: Normal,
        style: Normal,
    ),
)"""

# The optional third-party compositor is separate from stock COSMIC.
# Download only on explicit request. Never install system packages here.
HDR_NAME = "cosmic-hdr-1.12.0+hdr1-1-x86_64.pkg.tar.zst"
HDR_URL = "https://github.com/FisiFla/cosmic-hdr/releases/download/v1.12.0%2Bhdr1/cosmic-hdr-1.12.0%2Bhdr1-1-x86_64.pkg.tar.zst"
HDR_SHA = "882a1ecc6ac076457d6b97e70b7d83ae42e7f989689eef26c3cb5db2669aa839"
HDR_PEERS = ("/usr/lib/cosmic-hdr/cosmic-comp", "/opt/cosmic-hdr/bin/cosmic-comp")


def fetch_hdr(folder):
    import hashlib
    import shlex

    folder = Path(folder).expanduser().resolve()
    if not folder.is_dir():
        raise RuntimeError("Choose an existing download directory.")
    dest = folder / HDR_NAME

    def verify(path):
        if path.is_symlink() or not path.is_file() or path.stat().st_size != 41070844:
            raise RuntimeError("Unexpected package or path. No package installed.")
        with path.open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != HDR_SHA:
                raise RuntimeError(
                    "Package digest did not match. No package installed."
                )

    if not dest.exists():
        with tempfile.TemporaryDirectory(dir=folder, prefix=".mesmerize-") as tmp:
            src = Path(tmp) / HDR_NAME
            subprocess.run(
                [
                    "curl",
                    "--proto",
                    "=https",
                    "--proto-redir",
                    "=https",
                    "-fLsS",
                    "--max-time",
                    "150",
                    "--max-filesize",
                    "41070844",
                    "--output",
                    str(src),
                    HDR_URL,
                ],
                check=True,
            )
            verify(src)
            os.link(src, dest)
    verify(dest)
    print("SHA-256 matched the pinned GitHub release. AMD output is experimental.")
    print(
        "No installation performed. Review the package and pacman transaction before accepting."
    )
    print("sudo pacman -U " + shlex.quote(str(dest)))
    print("start-cosmic-hdr --check")
    return dest


def hdr_session():
    return bool(shutil.which("cosmic-hdr") and peer_path() in HDR_PEERS)


def hdr_command(output, action):
    if not hdr_session() or action not in ("on", "off", "status"):
        raise RuntimeError("Select the separate COSMIC (HDR) session at login.")
    if action != "status":
        if output not in read_outputs("cosmic"):
            raise RuntimeError("Display changed. Refresh first.")
        status = _screen_run("cosmic-hdr", "status")
        if "not running" in status.lower() or not re.search(
            r"(?<![\w-])" + re.escape(output["name"]) + r"(?![\w-])", status
        ):
            raise RuntimeError(
                "HDR service did not list this connector. Run cosmic-hdr in a terminal."
            )
        _screen_run("cosmic-hdr", action, output["name"])
    return (
        _screen_run("cosmic-hdr", "status").strip()
        or "No physical HDR output was reported. Run cosmic-hdr in a terminal."
    )


def theme_import():
    # Save the active theme first. Keep every backup under the app config directory.
    folder = PREFS.parent / "themes"
    folder.mkdir(parents=True, exist_ok=True, mode=0o700)
    directory = Path(
        tempfile.mkdtemp(dir=folder, prefix=time.strftime("%Y%m%d-%H%M%S-"))
    )
    backup = directory / "previous.ron"
    theme = directory / "Mineral-Glass.ron"
    _screen_run("cosmic-settings", "appearance", "export", str(backup))
    if not backup.is_file() or not backup.stat().st_size:
        raise RuntimeError("No theme backup was created. Theme left alone.")
    theme.write_text(PALETTE, encoding="utf-8")
    try:
        _screen_run("cosmic-settings", "appearance", "import", str(theme))
    except RuntimeError as e:
        raise RuntimeError(f"{e}  Your backup is {backup}") from None
    return "Imported Mineral Glass. Restore from Appearance → Import using " + str(
        backup
    )


def show_message(win, title, msg):
    d = Gtk.MessageDialog(
        transient_for=win,
        modal=True,
        message_type=Gtk.MessageType.INFO,
        buttons=Gtk.ButtonsType.CLOSE,
        text=title,
    )
    d.format_secondary_text(msg[:1800])
    for w in d.get_message_area().get_children():
        if isinstance(w, Gtk.Label):
            w.set_selectable(True)
    d.run()
    d.destroy()


# User interface. No output changes on startup or when choosing another monitor.
def label(text="", heading=False):
    w = Gtk.Label(xalign=0)
    w.set_line_wrap(True)
    w.set_max_width_chars(60)
    if heading:
        w.set_markup("<b>" + GLib.markup_escape_text(text) + "</b>")
    else:
        w.set_text(text)
    return w


def row(*items):
    box = Gtk.Box(spacing=9)
    for widget in items:
        box.pack_start(widget, widget.get_hexpand(), True, 0)
    return box


def button(title, fn, primary=False):
    w = Gtk.Button(label=title)

    def call(*_):
        try:
            fn()
        except Exception as e:
            alert(str(e), w.get_toplevel())

    w.connect("clicked", call)
    if primary:
        w.get_style_context().add_class("suggested-action")
    return w


def alert(message, parent=None):
    print(message, file=sys.stderr)
    if Gdk.Display.get_default() is None:
        return
    d = Gtk.MessageDialog(
        transient_for=parent,
        modal=True,
        message_type=Gtk.MessageType.WARNING,
        buttons=Gtk.ButtonsType.CLOSE,
        text="Mesmerize Desk",
    )
    d.format_secondary_text(message)
    d.run()
    d.destroy()


def select(options, current):
    box = Gtk.ComboBoxText()
    for val, title in options:
        box.append(str(val), title)
    box.set_active_id(str(current))
    return box


def start(args):
    subprocess.Popen(args, stdin=subprocess.DEVNULL, start_new_session=True)


def shortcut(title, *args, enabled=True):
    w = button(title, lambda: start(list(args)))
    w.set_sensitive(enabled and bool(shutil.which(args[0])))
    w.set_tooltip_text(" ".join(args))
    w.set_hexpand(True)
    return w


def inspect_displays():
    b = detect_backend()
    try:
        outputs = read_outputs(b)
    except RuntimeError as e:
        return b, [], [], str(e)
    rates = []
    if b == "cosmic" and len(outputs) == 1 and outputs[0]["width"] == 3840:
        try:
            rates = refresh_choices(outputs[0])
        except (RuntimeError, ValueError):
            pass
    return b, outputs, rates, ""


def folder_path(text):
    path = Path(text.strip()).expanduser()
    if not path.is_absolute():
        raise ValueError("Use an absolute path or ~/Videos/ffmpeg-wallpaper.")
    if path == DEFAULT:
        path.mkdir(parents=True, exist_ok=True)
    if not path.is_dir():
        raise ValueError("Choose an existing folder.")
    return path


def save_pref(pref):
    atomic_write(PREFS, (json.dumps(pref, indent=2) + chr(10)).encode())


def inspect_theme():
    with tempfile.TemporaryDirectory(prefix="mesmerize-theme-") as name:
        out = Path(name) / "active.ron"
        _screen_run("cosmic-settings", "appearance", "export", str(out))
        if not out.is_file() or not out.stat().st_size:
            raise RuntimeError("COSMIC did not export its appearance settings.")
        exported = out.read_text()

    def field(key):
        m = re.search(r"^\s*" + key + r":\s*(.+?),?\s*$", exported, re.M)
        return m[1].strip('"') if m else "unknown"

    fields = ["name", "accent", "frosted", "frosted_maximized_apps", "icon_theme"]
    state = dict((k, field(k)) for k in fields)
    if exported.strip() == PALETTE.strip():
        message = "Exact match to the Mesmerize preset."
    elif "7de5e0" in state["accent"].lower() and state["frosted"] == "High":
        message = "The accent and frosting match Mineral Glass. Other values differ."
    else:
        message = "The current export differs from the bundled preset."
    return (
        message
        + "\n\n"
        + "\n".join(
            [f"{k.replace('_', ' ').capitalize()}   {v}" for k, v in state.items()]
        )
        + "\n\nCOSMIC applies its own colors and frosting. The KWin refraction effect and Plasma widgets require KDE. Desk has its own GTK appearance switch."
    )


# ---- Theme picker: KDE, COSMIC and the toolkits both share, each with a fallback ----------------------------
# COSMIC themes go through `mesmerize-theme` (built on cosmic-settings' own bundle store). Without it, a RON file
# is imported with `cosmic-settings appearance import`, and without that the Appearance page is opened.
# KDE themes go through the plasma-apply-* tools, and without them the matching kcmshell6 page.
# Icons, cursor and GTK style are written to every place a toolkit reads them, in either session.

THEME_HELPER = "mesmerize-theme"
LOOK_UNDO = PREFS.parent / "themes" / "look-undo.json"
PREVIEW_ICONS = (
    "folder",
    "user-home",
    "utilities-terminal",
    "preferences-system",
    "web-browser",
    "text-x-generic",
    "image-x-generic",
    "user-trash",
)


def theme_helper():
    local = Path.home() / ".local/bin" / THEME_HELPER
    return shutil.which(THEME_HELPER) or (str(local) if local.is_file() else None)


def helper_json(*args):
    exe = theme_helper()
    if not exe:
        raise RuntimeError("mesmerize-theme is not installed.")
    return json.loads(_screen_run(exe, *args))


def _data_dirs():
    dirs = os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    return [DATA] + [Path(d) for d in dirs.split(":") if d.startswith("/")]


def _theme_folders(sub):
    """Name -> folder for icon or GTK themes, the user's own first (as toolkits resolve them)."""
    found = {}
    for root in [Path.home() / ("." + sub)] + [d / sub for d in _data_dirs()]:
        with contextlib.suppress(OSError):
            for child in sorted(root.iterdir()):
                if child.is_dir() and child.name not in found:
                    found[child.name] = child
    return found


def icon_themes():
    out = []
    for name, path in _theme_folders("icons").items():
        index = path / "index.theme"
        if name in ("default", "hicolor") or not index.is_file():
            continue
        text = index.read_text(errors="replace")
        if re.search(r"(?mi)^Hidden\s*=\s*true", text) or not re.search(
            r"(?m)^Directories\s*=\s*\S", text
        ):
            continue  # cursor-only or hidden themes
        title = re.search(r"(?m)^Name\s*=\s*(.+)$", text)
        out.append((name, title[1].strip() if title else name))
    return sorted(out, key=lambda t: t[1].lower())


def cursor_themes():
    return sorted(
        (n for n, p in _theme_folders("icons").items() if n != "default" and (p / "cursors").is_dir()),
        key=str.lower,
    )


def gtk_themes():
    return sorted(
        (n for n, p in _theme_folders("themes").items() if (p / "gtk-3.0").is_dir()),
        key=str.lower,
    )


def _quiet(*argv):
    try:
        p = subprocess.run(
            argv, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=15
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    return p.stdout.strip() if p.returncode == 0 else None


def _ini_get(path, section, key):
    with contextlib.suppress(OSError):
        current = None
        for line in path.read_text(errors="replace").splitlines():
            s = line.strip()
            if s.startswith("["):
                current = s.strip("[]")
            elif current == section and s.split("=", 1)[0].strip() == key and "=" in s:
                return s.split("=", 1)[1].strip()
    return None


def _ini_set(path, section, key, value, create=False):
    """Change one key in an INI file, keeping every other line. False when the file is missing."""
    try:
        lines = path.read_text().splitlines()
    except FileNotFoundError:
        if not create:
            return False
        lines = []
    out, current, done, seen = [], None, False, False
    for line in lines:
        s = line.strip()
        if s.startswith("["):
            if current == section and not done:
                out.append(f"{key}={value}")
                done = True
            current = s.strip("[]")
            seen = seen or current == section
        elif current == section and "=" in s and s.split("=", 1)[0].strip() == key:
            if not done:
                out.append(f"{key}={value}")
                done = True
            continue
        out.append(line)
    if not done:
        if not seen:
            out.append(f"[{section}]")
        out.append(f"{key}={value}")
    mode = path.stat().st_mode & 0o777 if path.exists() else 0o644
    atomic_write(path, ("\n".join(out) + "\n").encode())
    os.chmod(path, mode)
    return True


def _gsettings(key, value=None):
    if value is None:
        v = _quiet("gsettings", "get", "org.gnome.desktop.interface", key)
        return v.strip("'") if v else None
    return _quiet("gsettings", "set", "org.gnome.desktop.interface", key, value) is not None


def _kde(file, group, key, value=None):
    if value is None:
        return _quiet("kreadconfig6", "--file", file, "--group", group, "--key", key) or None
    return _quiet("kwriteconfig6", "--file", file, "--group", group, "--key", key, value) is not None


GTK3 = CONFIG / "gtk-3.0/settings.ini"
GTK4 = CONFIG / "gtk-4.0/settings.ini"
QT5CT = CONFIG / "qt5ct/qt5ct.conf"
QT6CT = CONFIG / "qt6ct/qt6ct.conf"
CURSOR_DEFAULT = DATA / "icons/default/index.theme"
CURSOR_MARK = "# Mesmerize Desk cursor"

# kind -> [(place shown to the user, read(), write(value) -> bool)]
LOOK_PLACES = {
    "icons": [
        ("GTK", lambda: _gsettings("icon-theme"), lambda v: _gsettings("icon-theme", v)),
        ("GTK 3 file", lambda: _ini_get(GTK3, "Settings", "gtk-icon-theme-name"),
         lambda v: _ini_set(GTK3, "Settings", "gtk-icon-theme-name", v, True)),
        ("GTK 4 file", lambda: _ini_get(GTK4, "Settings", "gtk-icon-theme-name"),
         lambda v: _ini_set(GTK4, "Settings", "gtk-icon-theme-name", v, True)),
        ("KDE", lambda: _kde("kdeglobals", "Icons", "Theme"), lambda v: _kde("kdeglobals", "Icons", "Theme", v)),
        ("Qt (qt5ct)", lambda: _ini_get(QT5CT, "Appearance", "icon_theme"),
         lambda v: _ini_set(QT5CT, "Appearance", "icon_theme", v)),
        ("Qt (qt6ct)", lambda: _ini_get(QT6CT, "Appearance", "icon_theme"),
         lambda v: _ini_set(QT6CT, "Appearance", "icon_theme", v)),
    ],
    "cursor": [
        ("GTK", lambda: _gsettings("cursor-theme"), lambda v: _gsettings("cursor-theme", v)),
        ("GTK 3 file", lambda: _ini_get(GTK3, "Settings", "gtk-cursor-theme-name"),
         lambda v: _ini_set(GTK3, "Settings", "gtk-cursor-theme-name", v, True)),
        ("GTK 4 file", lambda: _ini_get(GTK4, "Settings", "gtk-cursor-theme-name"),
         lambda v: _ini_set(GTK4, "Settings", "gtk-cursor-theme-name", v, True)),
        ("KDE", lambda: _kde("kcminputrc", "Mouse", "cursorTheme"),
         lambda v: _kde("kcminputrc", "Mouse", "cursorTheme", v)),
        ("Compositor default", lambda: _cursor_default(), lambda v: _cursor_default(v)),
    ],
    "gtk": [
        ("GTK", lambda: _gsettings("gtk-theme"), lambda v: _gsettings("gtk-theme", v)),
        ("GTK 3 file", lambda: _ini_get(GTK3, "Settings", "gtk-theme-name"),
         lambda v: _ini_set(GTK3, "Settings", "gtk-theme-name", v, True)),
        ("GTK 4 file", lambda: _ini_get(GTK4, "Settings", "gtk-theme-name"),
         lambda v: _ini_set(GTK4, "Settings", "gtk-theme-name", v, True)),
    ],
}


def _cursor_default(value=None):
    """The `default` cursor theme cosmic-comp and X11 apps fall back to (XCURSOR_THEME unset)."""
    if value is None:
        return _ini_get(CURSOR_DEFAULT, "Icon Theme", "Inherits")
    with contextlib.suppress(FileNotFoundError):
        if CURSOR_MARK not in CURSOR_DEFAULT.read_text(errors="replace"):
            return False  # someone else's file: leave it alone
    text = f"{CURSOR_MARK}\n[Icon Theme]\nName=Default\nComment=Set by Mesmerize Desk\nInherits={value}\n"
    atomic_write(CURSOR_DEFAULT, text.encode())
    return True


def look_now(kind):
    """Where each toolkit reads `kind` from, and what it says now."""
    places = [(title, read()) for title, read, _ in LOOK_PLACES[kind]]
    if kind == "icons" and theme_helper():
        with contextlib.suppress(Exception):
            icons = helper_json("list")["icon_theme"]
            places.insert(0, ("COSMIC dark", icons["dark"]))
            places.insert(1, ("COSMIC light", icons["light"]))
    return [(t, v) for t, v in places if v]


def apply_look(kind, name, backend, every_cosmic_theme=True):
    before = {kind: look_now(kind)}
    with contextlib.suppress(OSError, ValueError):
        before = dict(json.loads(LOOK_UNDO.read_text()), **before)
    atomic_write(LOOK_UNDO, json.dumps(before).encode())
    done, failed = [], []
    for title, _, write in LOOK_PLACES[kind]:
        try:
            (done if write(name) else failed).append(title)
        except Exception:
            failed.append(title)
    if kind == "icons":
        if theme_helper():
            try:
                helper_json("icons", name, *(["--all"] if every_cosmic_theme else []))
                done.insert(0, "COSMIC")
            except RuntimeError:
                failed.insert(0, "COSMIC")
        if backend == "kwin" and Path("/usr/lib/plasma-changeicons").is_file():
            _quiet("/usr/lib/plasma-changeicons", name)  # tells running KDE apps
    if kind == "cursor" and backend == "kwin" and shutil.which("plasma-apply-cursortheme"):
        if _quiet("plasma-apply-cursortheme", name) is not None:
            done.append("KWin (live)")
    msg = f"{name} set for " + (", ".join(done) or "nothing") + "."
    if failed:
        msg += "  Not changed: " + ", ".join(failed) + " (file missing or not writable)."
    if kind == "cursor" and backend == "cosmic":
        msg += "  The COSMIC desktop's own pointer changes at next login; apps change as they restart."
    elif kind != "icons" or backend != "cosmic":
        msg += "  Running apps pick it up when restarted."
    return msg


def undo_look(kind):
    try:
        saved = json.loads(LOOK_UNDO.read_text()).get(kind)
    except (OSError, ValueError):
        saved = None
    if not saved:
        raise RuntimeError("Nothing to undo yet.")
    writers = {title: write for title, _, write in LOOK_PLACES[kind]}
    for title, value in saved:
        if title in writers:
            writers[title](value)
        elif title == "COSMIC dark" and theme_helper():
            helper_json("icons", value)
    return "Put back: " + ", ".join(f"{t} {v}" for t, v in saved)


def _kde_list(argv, prefix):
    out = _quiet(*argv)
    if not out:
        return [], None
    items, current = [], None
    for line in out.splitlines():
        s = line.strip()
        if prefix and not s.startswith(prefix):
            continue
        s = s[len(prefix):].strip() if prefix else s
        if "(" in s and s.endswith(")"):
            s, note = s.split("(", 1)
            s = s.strip()
            if "current" in note:
                current = s
        if s:
            items.append(s)
    return items, current


def kde_themes():
    looks, _ = _kde_list(["plasma-apply-lookandfeel", "--list"], "")
    current_look = _kde("kdeglobals", "KDE", "LookAndFeelPackage")
    colors, current_colors = _kde_list(["plasma-apply-colorscheme", "--list-schemes"], "*")
    styles, current_style = _kde_list(["plasma-apply-desktoptheme", "--list-themes"], "*")
    return {
        "look": (looks, current_look),
        "colors": (colors, current_colors or _kde("kdeglobals", "General", "ColorScheme")),
        "style": (styles, current_style),
    }


KDE_APPLY = {
    "look": ("plasma-apply-lookandfeel", "-a"),
    "colors": ("plasma-apply-colorscheme",),
    "style": ("plasma-apply-desktoptheme",),
}


def apply_kde(kind, name):
    tool = KDE_APPLY[kind]
    _screen_run(*tool, name)
    return f"KDE {dict(look='global theme', colors='colors', style='Plasma style')[kind]} set to {name}."


def cosmic_themes():
    """COSMIC theme choices: (id, title, active). Bundles through the helper, else RON files to import."""
    if theme_helper():
        data = helper_json("list")
        return "bundles", [
            (
                "bundle:" + b["slug"],
                b["name"] + ("  ·  light" if b["mode"] == "light" else ""),
                b["active"] and b["mode"] == data["mode"],
            )
            for b in data["bundles"]
        ]
    if shutil.which("cosmic-settings"):
        folder = PREFS.parent / "themes"
        files = sorted(folder.glob("**/*.ron")) if folder.is_dir() else []
        return "import", [("preset:mineral-glass", "Mineral Glass (bundled)", False)] + [
            ("ron:" + str(f), f.stem + "  ·  " + f.parent.name, False) for f in files
        ]
    return "none", []


def apply_cosmic(choice):
    kind, _, value = choice.partition(":")
    if kind == "bundle":
        r = helper_json("activate", value)
        note = f"  Switched to {r['mode']} mode to show it." if r.get("switched_mode") else ""
        return f"COSMIC theme: {r['name']}.{note}"
    if kind == "preset":
        return theme_import()
    if kind == "ron":
        folder = PREFS.parent / "themes"
        backup = Path(tempfile.mkdtemp(dir=folder, prefix=time.strftime("%Y%m%d-%H%M%S-"))) / "previous.ron"
        _screen_run("cosmic-settings", "appearance", "export", str(backup))
        _screen_run("cosmic-settings", "appearance", "import", value)
        return f"Imported {Path(value).name}. The previous theme is saved as {backup}"
    raise RuntimeError("Unknown COSMIC theme choice.")


def load_look():
    """Everything the Theme page shows, read off the GTK thread."""
    data = {
        "icons": icon_themes(),
        "cursors": cursor_themes(),
        "gtk": gtk_themes(),
        "now": {k: look_now(k) for k in LOOK_PLACES},
        "cosmic": ("none", []),
        "kde": None,
        "errors": [],
    }
    try:
        data["cosmic"] = cosmic_themes()
    except Exception as e:
        data["errors"].append(f"COSMIC themes: {e}")
    if shutil.which("plasma-apply-colorscheme"):
        data["kde"] = kde_themes()
    return data


# Only the Desk window uses this CSS. Leave the video layers and other apps alone.
GLASS_CSS = b"""
window.mineraldesk, window.mineraldesk stack, window.mineraldesk headerbar {
    background-image: none; background-color: #0d141e; color: #deedf8;
}
window.mineraldesk headerbar {
    background-color: #172334; border-bottom: 1px solid #314357; box-shadow:none;
}
window.mineraldesk label { color: inherit; text-shadow: none; }
window.mineraldesk headerbar .subtitle { color: #acd2d8; }
window.mineraldesk button, window.mineraldesk entry, window.mineraldesk check {
    background-image:none; background-color: #1b2a3d; color: #e1eefb; box-shadow:none;
    border: 1px solid #405165; border-radius:8px; text-shadow:none;
}
window.mineraldesk button { padding:6px 11px; }
window.mineraldesk button:hover { background-color:#294155; border-color: #88cdd7; }
window.mineraldesk button:checked, window.mineraldesk check:checked {
    color:#7de5e0; background-color:#123740; border-color:#67c9c6;
}
window.mineraldesk button.suggested-action {
    background-color:#7de5e0; color:#091921; border-color:#7de5e0; font-weight:bold;
}
window.mineraldesk button.suggested-action:hover {background-color:#adfff4;}
window.mineraldesk button:disabled, window.mineraldesk entry:disabled {
    background-color:#172334; color:#9eb0c6; border-color:#273548;
}
window.mineraldesk button:focus, window.mineraldesk entry:focus { border-color: #7de5e0; }
window.mineraldesk separator { background-color:#334758; }
"""


def style_desk(panel, active):
    ctx = panel.win.get_style_context()
    if active:
        ctx.add_class("mineraldesk")
    else:
        ctx.remove_class("mineraldesk")


class Panel:
    def __init__(self, app):
        self.app = app
        self.busy = False
        self.name = None
        self.win = Gtk.ApplicationWindow(application=app, title="Mesmerize Desk")
        style_desk(self, DESK_STYLE.is_file())
        self.win.set_default_size(590, 510)
        self.win.connect("destroy", lambda *_: setattr(app, "panel", None))
        self.win.connect("delete-event", lambda *_: self.busy)
        self.win.set_icon_name("preferences-desktop-display")
        bar = Gtk.HeaderBar(title="Mesmerize Desk", show_close_button=True)
        self.bar = bar
        self.win.set_titlebar(bar)
        main = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        main.set_border_width(15)
        self.win.add(main)
        self.stack = Gtk.Stack()
        self.stack.set_transition_type(Gtk.StackTransitionType.CROSSFADE)
        switch = Gtk.StackSwitcher(stack=self.stack)
        switch.set_halign(Gtk.Align.CENTER)
        main.pack_start(switch, False, False, 0)
        main.pack_start(self.stack, True, True, 0)
        for key, title in (
            ("displays", "Display"),
            ("theme", "Theme"),
            ("desktop", "Desktop"),
            ("wall", "Wallpaper"),
        ):
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
            box.set_border_width(5)
            if key == "theme":
                scroll = Gtk.ScrolledWindow()
                scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
                scroll.add(box)
                self.stack.add_titled(scroll, key, title)
                self.theme_box = box
                continue
            self.stack.add_titled(box, key, title)
            setattr(self, key, box)
        self.status = label()
        main.pack_end(self.status, False, False, 0)
        self.wall_controls()
        self.win.show_all()
        self.scan()

    def async_run(self, fn, done, text):
        if self.busy:
            return
        self.busy = True
        self.displays.set_sensitive(False)
        self.status.set_text(text)

        def finish(result, error):
            self.displays.set_sensitive(True)
            self.busy = False
            self.status.set_text(error)
            if not error:
                done(result)
            else:
                self.status.set_tooltip_text(error)
            return False

        def worker():
            try:
                result = fn()
            except Exception as e:
                GLib.idle_add(finish, None, str(e))
            else:
                GLib.idle_add(finish, result, "")

        threading.Thread(target=worker, daemon=True).start()

    def scan(self, message=""):
        self.async_run(
            inspect_displays,
            lambda data: self.paint(data, message),
            "Reading active displays…",
        )

    def paint(self, data, message):
        self.data = data
        b, self.outputs, self.rates, error = data
        self.backend = b
        self.bar.set_subtitle(
            {
                "kwin": "KWin  ·  Wayland",
                "cosmic": "COSMIC  ·  Wayland",
                "unknown": "Display service unavailable",
            }[b]
        )
        self.status.set_text(error or message)
        for section in (self.displays, self.desktop):
            for child in section.get_children():
                child.destroy()
        self.desktops()
        self.output = select([(o["name"], o["name"]) for o in self.outputs], self.name)
        if self.output.get_active() < 0 and self.outputs:
            self.output.set_active(0)
        self.output.set_hexpand(True)
        self.output.connect("changed", lambda *_: self.draw_display())
        controls = row(self.output, button("Refresh", self.scan))
        self.displays.add(controls)
        self.detail = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        self.displays.add(self.detail)
        self.draw_display()
        self.win.show_all()
        self.load_theme()

    def draw_display(self):
        area = self.detail
        for child in area.get_children():
            child.destroy()
        if self.output.get_active() < 0:
            area.add(
                label(
                    "Display controls need an active KWin or COSMIC Wayland session. You can still open Desktop and Wallpaper."
                )
            )
            area.show_all()
            return
        o = self.outputs[self.output.get_active()]
        self.name = o["name"]
        mode = label()
        mode.set_markup(
            f'<span size="x-large" weight="bold">{o["width"]} × {o["height"]}   ·   {o["hz"]:g} Hz</span>'
        )
        area.add(mode)
        if len(self.rates) == 2 and o["hz"] in self.rates:
            items = [label("Refresh rate", True)]
            for rate in self.rates:
                w = button(f"{rate} Hz", lambda v=rate: self.change(o, "hz", v))
                w.set_sensitive(rate != o["hz"])
                items.append(w)
            area.add(row(*items))
        items = [label("Variable refresh", True)]
        if o["vrr"] is None:
            items.append(label("Unavailable"))
        else:
            for value, title in (("off", "Off"), ("on", "On"), ("auto", "Automatic")):
                if value == "auto" and not o["auto"]:
                    continue
                active = o["vrr"] == value
                w = button(
                    ("✓  " if active else "") + title,
                    lambda v=value: self.change(o, "vrr", v),
                )
                w.set_sensitive(not active)
                items.append(w)
        area.add(row(*items))
        if self.backend == "kwin":
            if o["hdr"] is not None:
                title = "HDR + wide color" if o["wcg"] is not None else "HDR"
                area.add(
                    row(
                        label(title, True),
                        button(
                            "Turn off" if o["hdr"] else "Turn on",
                            lambda: self.change(o, "hdr", not o["hdr"]),
                        ),
                    )
                )
            else:
                area.add(label("KWin reports no HDR control on this output."))
            area.add(shortcut("Display settings", "kcmshell6", "kcm_kscreen"))
        else:
            if hdr_session():
                items = [label("COSMIC HDR", True)]
                for choice in ("status", "on", "off"):
                    items.append(
                        button(
                            choice.title(),
                            lambda v=choice: self.async_run(
                                lambda: hdr_command(o, v),
                                lambda result: show_message(
                                    self.win, "COSMIC HDR", result
                                ),
                                "Checking COSMIC HDR…",
                            ),
                        )
                    )
                area.add(row(*items))
            else:
                area.add(
                    label(
                        "Stock COSMIC has no HDR toggle. Use a separate COSMIC (HDR) or KWin session for HDR output."
                    )
                )
            area.add(shortcut("Display settings", "cosmic-settings", "displays"))
        area.show_all()

    def change(self, old, key, val):
        def perform(o, target):
            if key == "hz":
                return change_refresh(o, target)
            return apply_output(self.backend, o, key, target)

        def changed(new):
            if key != "hz":
                self.scan("Confirmed by the compositor.")
                return
            d = Gtk.MessageDialog(
                transient_for=self.win,
                modal=True,
                message_type=Gtk.MessageType.QUESTION,
                text=f"Keep {val} Hz?",
            )
            d.add_button("Revert", Gtk.ResponseType.CANCEL)
            d.add_button("Keep", Gtk.ResponseType.OK)
            left = [15]

            def tick():
                if left[0] == 0:
                    d.response(Gtk.ResponseType.CANCEL)
                    return False
                d.format_secondary_text(
                    f"Returning to {old['hz']:g} Hz in {left[0]} seconds."
                )
                left[0] -= 1
                return True

            tick()
            timer = GLib.timeout_add_seconds(1, tick)
            keep = d.run() == Gtk.ResponseType.OK
            if GLib.MainContext.default().find_source_by_id(timer):
                GLib.source_remove(timer)
            d.destroy()
            if keep:
                self.scan("Refresh rate confirmed.")
            else:
                self.async_run(
                    lambda: perform(new, int(old["hz"])),
                    lambda _: self.scan("Previous rate restored."),
                    "Restoring display…",
                )

        self.async_run(lambda: perform(old, val), changed, "Checking display settings…")

    def desktops(self):
        area = self.desktop
        is_kwin = self.backend == "kwin"
        area.add(label("Launchers", True))
        # On COSMIC, the native counterparts: App Library for the Tahoe grid, Launcher for KRunner.
        if self.backend == "cosmic":
            tahoe = shortcut("Tahoe (App Library)", "cosmic-app-library")
            runner = shortcut("KRunner (Launcher)", "cosmic-launcher")
        else:
            tahoe = button(
                "Tahoe", lambda: start([sys.executable, str(FILE), "--tahoe"]), True
            )
            runner = shortcut("KRunner", "krunner")
        tahoe.set_hexpand(True)
        area.add(row(tahoe, runner))
        area.add(label("COSMIC interface", True))
        area.add(
            row(
                *(
                    shortcut(page.capitalize(), "cosmic-settings", page)
                    for page in ("appearance", "panel", "dock")
                )
            )
        )
        imp = button("Import Mineral Glass for COSMIC…", self.import_theme)
        imp.set_sensitive(bool(shutil.which("cosmic-settings")))
        verify = button("Check active theme", self.check_theme)
        verify.set_sensitive(imp.get_sensitive())
        area.add(row(imp, verify))
        style = self.style_button = Gtk.CheckButton(
            label="Use Mineral Glass colors in this app"
        )
        style.set_active(DESK_STYLE.is_file())
        style.connect("toggled", self.style)
        area.add(style)
        area.add(label("KDE appearance", True))
        area.add(
            row(
                shortcut("Global theme", "kcmshell6", "kcm_lookandfeel"),
                shortcut("Icons", "kcmshell6", "kcm_icons"),
                shortcut("Effects", "kcmshell6", "kcm_kwin_effects", enabled=is_kwin),
            )
        )
        area.add(
            shortcut(
                "Mineral Glass settings",
                "kcmshell6",
                MINERAL,
                enabled=is_kwin and Path(MINERAL).is_file(),
            )
        )
        if not is_kwin:
            area.add(
                label(
                    "KDE appearance affects KDE components. KWin effects are inactive in this session."
                )
            )
        if not PROGRAM.is_file():
            area.add(button("Install for my account", self.install))

    # ---- Theme page ----------------------------------------------------------------------------------------------
    def load_theme(self, message=""):
        self.async_run(load_look, lambda data: self.draw_theme(data, message), "Reading themes…")

    def theme_action(self, fn, *args):
        self.async_run(lambda: fn(*args), lambda msg: self.load_theme(msg), "Applying…")

    def draw_theme(self, data, message=""):
        area = self.theme_box
        for child in area.get_children():
            child.destroy()
        backend = getattr(self, "backend", None) or detect_backend()
        session = {"kwin": "KDE", "cosmic": "COSMIC"}.get(backend, "this session")

        # Desktop theme: the session's own desktop first; the other one is still offered, folded away.
        cosmic = self.cosmic_section(data)
        kde = self.kde_section(data, backend)
        first, second = (kde, cosmic) if backend == "kwin" else (cosmic, kde)
        area.add(label(f"Desktop theme  ·  {session}", True))
        area.add(first)
        other = Gtk.Expander(label="KDE themes" if second is kde else "COSMIC themes")
        other.add(second)
        area.add(other)

        area.add(Gtk.Separator())
        area.add(label("Icons", True))
        area.add(self.icon_section(data, backend))

        area.add(Gtk.Separator())
        area.add(label("Pointer", True))
        area.add(self.simple_section(data, "cursor", [(n, n) for n in data["cursors"]], backend))

        area.add(Gtk.Separator())
        area.add(label("App style (GTK apps)", True))
        area.add(self.simple_section(data, "gtk", [(n, n) for n in data["gtk"]], backend))

        for error in data["errors"]:
            area.add(label(error))
        self.status.set_text(message)
        self.status.set_tooltip_text(message or None)
        area.show_all()

    def cosmic_section(self, data):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        how, choices = data["cosmic"]
        if how == "none":
            box.add(label("COSMIC Settings is not installed here."))
            return box
        active = next((c for c, _, on in choices if on), None)
        pick = select([(c, ("✓ " if on else "") + t) for c, t, on in choices], active)
        if pick.get_active() < 0 and choices:
            pick.set_active(0)
        pick.set_hexpand(True)
        apply = button("Apply", lambda: self.theme_action(apply_cosmic, pick.get_active_id()), True)
        box.add(row(pick, apply))
        if how == "import":
            box.add(label("mesmerize-theme is not installed, so only RON imports are offered. Install it to switch saved COSMIC themes."))
        box.add(row(shortcut("Open COSMIC Appearance", "cosmic-settings", "appearance")))
        return box

    def kde_section(self, data, backend):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        kde = data["kde"]
        if not kde:
            box.add(label("KDE's theme tools (plasma-apply-*) are not installed."))
            box.add(row(shortcut("Global theme", "kcmshell6", "kcm_lookandfeel")))
            return box
        live = backend == "kwin"
        for kind, title, kcm in (
            ("look", "Global theme", "kcm_lookandfeel"),
            ("colors", "Colors", "kcm_colors"),
            ("style", "Plasma style", "kcm_desktoptheme"),
        ):
            items, current = kde[kind]
            pick = select([(i, ("✓ " if i == current else "") + i) for i in items], current)
            pick.set_hexpand(True)
            # Global theme and Plasma style drive plasmashell; colors also restyle KDE apps in COSMIC.
            usable = bool(items) and (live or kind == "colors")
            apply = button("Apply", lambda k=kind, p=pick: self.theme_action(apply_kde, k, p.get_active_id()))
            apply.set_sensitive(usable)
            box.add(row(Gtk.Label(label=title, xalign=0, width_chars=12), pick, apply))
            if not items:
                box.add(row(shortcut("Open " + title, "kcmshell6", kcm)))
        if not live:
            box.add(label("Global theme and Plasma style apply in a Plasma session. Colors also restyle KDE apps here."))
        return box

    def now_line(self, data, kind):
        now = data["now"][kind]
        names = {v for _, v in now}
        text = "Now:  " + "   ·   ".join(f"{t} {v}" for t, v in now)
        if len(names) > 1:
            text += "\nThese differ, which is why apps disagree. Applying one sets them all."
        return label(text)

    def icon_section(self, data, backend):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        icons = data["icons"]
        now = dict(data["now"]["icons"])
        current = now.get("COSMIC dark" if backend == "cosmic" else "KDE") or now.get("GTK")
        pick = select([(n, ("✓ " if n == current else "") + t) for n, t in icons], current)
        if pick.get_active() < 0 and icons:
            pick.set_active(0)
        pick.set_hexpand(True)
        preview = Gtk.Box(spacing=8)

        def show(*_):
            for child in preview.get_children():
                child.destroy()
            theme = Gtk.IconTheme.new()
            theme.set_custom_theme(pick.get_active_id())
            for name in PREVIEW_ICONS:
                try:
                    pixbuf = theme.load_icon(name, 40, Gtk.IconLookupFlags.FORCE_SIZE)
                except GLib.Error:
                    continue
                image = Gtk.Image.new_from_pixbuf(pixbuf)
                image.set_tooltip_text(name)
                preview.add(image)
            preview.show_all()

        pick.connect("changed", show)
        show()
        every = Gtk.CheckButton(label="Keep these icons when switching COSMIC themes")
        every.set_active(True)
        every.set_sensitive(bool(theme_helper()))
        every.set_tooltip_text("Each COSMIC theme carries its own icon set. With this on, all saved themes get these icons.")
        apply = button(
            "Apply",
            lambda: self.theme_action(apply_look, "icons", pick.get_active_id(), backend, every.get_active()),
            True,
        )
        undo = button("Undo", lambda: self.theme_action(undo_look, "icons"))
        box.add(row(pick, apply, undo))
        box.add(preview)
        box.add(every)
        box.add(self.now_line(data, "icons"))
        return box

    def simple_section(self, data, kind, options, backend):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        now = dict(data["now"][kind])
        current = now.get("GTK") or now.get("KDE")
        pick = select([(n, ("✓ " if n == current else "") + t) for n, t in options], current)
        if pick.get_active() < 0 and options:
            pick.set_active(0)
        pick.set_hexpand(True)
        apply = button("Apply", lambda: self.theme_action(apply_look, kind, pick.get_active_id(), backend))
        apply.set_sensitive(bool(options))
        undo = button("Undo", lambda: self.theme_action(undo_look, kind))
        box.add(row(pick, apply, undo))
        box.add(self.now_line(data, kind))
        return box

    def style(self, w):
        enable = w.get_active()
        ensure_owned(DESK_STYLE)
        if enable:
            atomic_write(DESK_STYLE, (MARK + "\n").encode())
        else:
            DESK_STYLE.unlink(missing_ok=True)
        style_desk(self, enable)

    def check_theme(self):
        self.async_run(
            inspect_theme,
            lambda msg: show_message(self.win, "Current COSMIC theme", msg),
            "Reading COSMIC appearance…",
        )

    def import_theme(self):
        if self.busy:
            return
        d = Gtk.MessageDialog(
            transient_for=self.win,
            modal=True,
            message_type=Gtk.MessageType.QUESTION,
            text="Import Mineral Glass for COSMIC?",
        )
        d.format_secondary_text(
            "Save the active theme, then apply a dark palette, frosted surfaces, Breeze Dark icons, Open Sans and Noto Sans Mono. This uses native COSMIC rendering."
        )
        d.add_button("Cancel", Gtk.ResponseType.CANCEL)
        d.add_button("Back up and import", Gtk.ResponseType.OK)
        accepted = d.run() == Gtk.ResponseType.OK
        d.destroy()
        if accepted:
            self.async_run(
                theme_import,
                lambda msg: show_message(self.win, "COSMIC appearance", msg),
                "Saving the active theme…",
            )

    def install(self):
        install()
        self.login.set_sensitive(True)
        self.scan("Installed. Pin Mesmerize Desk or Tahoe • Mesmerize to your dock.")

    def wall_controls(self):
        pref = preferences()
        box = self.wall
        box.add(label("Shuffle local videos  ·  always muted", True))
        self.folder = Gtk.Entry(text=pref["folder"])
        self.folder.set_hexpand(True)
        box.add(row(self.folder, button("Browse…", self.pick)))
        self.height = select(
            [(v, str(v) + "p") for v in (720, 1080, 2160)], pref["height"]
        )
        self.fps = select([(v, str(v) + " fps") for v in (24, 30, 60)], pref["fps"])
        box.add(row(label("Wallpaper limit"), self.height, self.fps))
        self.fade = Gtk.CheckButton(label="Fade between videos")
        self.fade.set_active(pref["fade"])
        box.add(self.fade)
        self.login = Gtk.CheckButton(label="Play after login  ·  systemd user service")
        self.login.set_active(enabled() or AUTO.is_file())
        self.login.set_sensitive(PROGRAM.is_file())
        self.login.set_tooltip_text(
            "Install for your account to enable wallpaper at login."
        )
        self.login.connect("toggled", self.set_login)
        box.add(self.login)
        box.add(
            row(
                button("Play / restart", self.play, True),
                button("Save settings", self.save),
                button("Stop", self.app.stop),
                button(
                    "Open folder",
                    lambda: start(
                        ["xdg-open", str(folder_path(self.folder.get_text()))]
                    ),
                ),
            )
        )
        self.now = label(self.app.now)
        box.add(self.now)
        box.add(
            label(
                "Closing this window keeps playback running. Open Mesmerize Wallpaper or the tray icon to return. Stop ends playback until the next login."
            )
        )

    def pick(self):
        dlg = Gtk.FileChooserDialog(
            title="Choose videos",
            transient_for=self.win,
            action=Gtk.FileChooserAction.SELECT_FOLDER,
        )
        dlg.add_buttons(
            "Cancel", Gtk.ResponseType.CANCEL, "Select", Gtk.ResponseType.OK
        )
        if dlg.run() == Gtk.ResponseType.OK:
            self.folder.set_text(dlg.get_filename())
            if self.login.get_active():
                try:
                    self.save()
                except Exception as e:
                    alert(str(e), self.win)
        dlg.destroy()

    def options(self):
        return dict(
            folder=str(folder_path(self.folder.get_text())),
            fps=int(self.fps.get_active_id()),
            height=int(self.height.get_active_id()),
            fade=self.fade.get_active(),
        )

    def save(self):
        save_pref(self.options())
        self.status.set_text("Saved. Play / restart applies these settings now.")

    def set_login(self, w):
        try:
            if w.get_active():
                save_pref(self.options())
            autostart(w.get_active())
            self.status.set_text(
                "Login playback enabled."
                if w.get_active()
                else "Login playback off. Current playback is unchanged."
            )
        except Exception as e:
            w.handler_block_by_func(self.set_login)
            w.set_active(AUTO.is_file())
            w.handler_unblock_by_func(self.set_login)
            alert(str(e), self.win)

    def play(self):
        p = self.options()
        self.app.play(p)
        save_pref(p)


def report():
    b, outputs, rates, error = inspect_displays()
    print("Wayland compositor:", b, peer_path())
    if b != "unknown":
        try:
            wl = _screen_run("wayland-info")
            interfaces = [
                v
                for v in ("wp_color_manager_v1", "frog_color_management_factory_v1")
                if v in wl
            ]
            print(
                "Color protocols:",
                ", ".join(interfaces) or "none",
                "(protocols alone do not prove HDR)",
            )
        except RuntimeError as e:
            print(e)
    if hdr_session():
        try:
            print(hdr_command(None, "status"))
        except RuntimeError as e:
            print(e)
    if error:
        print(error)
    for item in outputs:
        hdr_text = (
            "see cosmic-hdr status above"
            if hdr_session()
            else {True: "on", False: "off", None: "unavailable"}[item["hdr"]]
        )
        print(
            f"{item['name']}   {item['width']}×{item['height']} @ {item['hz']:g} Hz"
            f"   VRR {item['vrr'] or 'unavailable'}   HDR {hdr_text}"
        )
    if rates:
        print("Quick refresh rates:", rates)
    for name in (
        "ffmpeg",
        "ffprobe",
        "plasmawindowed",
        "krunner",
        "kcmshell6",
        "cosmic-settings",
        "cosmic-launcher",
    ):
        print(f"{name}: {shutil.which(name) or 'not installed'}")
    print(
        "Tahoe:",
        Path("/usr/share/plasma/plasmoids/TahoeLauncher/metadata.json").is_file(),
    )
    print("Mineral Glass KCM:", Path(MINERAL).is_file())
    print("Wallpaper folder:", preferences()["folder"])
    print("Play after login:", enabled())
    return int(bool(error))


class Tray:
    """Optional StatusNotifierItem. A late or restarted panel can discover us again."""

    watcher = "org.kde.StatusNotifierWatcher"
    item = "org.kde.StatusNotifierItem"
    menu = "com.canonical.dbusmenu"
    path = "/StatusNotifierItem"
    menu_path = "/Menu"

    def __init__(self, conn, show, play, stop):
        self.conn = conn
        self.objects = []
        self.watch = 0
        self.callbacks = {1: show, 2: play, 3: stop}
        self.labels = {
            1: "Open wallpaper settings",
            2: "Play / restart",
            3: "Stop playback",
        }
        if not conn:
            return
        v = GLib.Variant
        icon = "preferences-desktop-wallpaper"
        self.props = {
            self.item: {
                "Category": v("s", "ApplicationStatus"),
                "Id": v("s", "mesmerize-desk"),
                "Title": v("s", "Mesmerize Desk"),
                "Status": v("s", "Active"),
                "WindowId": v("u", 0),
                "IconName": v("s", icon),
                "IconPixmap": v("a(iiay)", []),
                "IconThemePath": v("s", ""),
                "ToolTip": v(
                    "(sa(iiay)ss)", (icon, [], "Mesmerize Desk", "Wallpaper settings")
                ),
                "ItemIsMenu": v("b", False),
                "Menu": v("o", self.menu_path),
            },
            self.menu: {
                "Version": v("u", 3),
                "TextDirection": v("s", "ltr"),
                "Status": v("s", "normal"),
                "IconThemePath": v("as", []),
            },
        }
        try:
            self.export(
                self.path,
                self.item,
                {
                    "Activate": ("ii", ()),
                    "SecondaryActivate": ("ii", ()),
                    "ContextMenu": ("ii", ()),
                    "Scroll": ("is", ()),
                },
            )
            self.export(
                self.menu_path,
                self.menu,
                {
                    "GetLayout": (("i", "i", "as"), ("u", "(ia{sv}av)")),
                    "GetGroupProperties": (("ai", "as"), ("a(ia{sv})",)),
                    "GetProperty": ("is", ("v",)),
                    "Event": ("isvu", ()),
                    "EventGroup": (("a(isvu)",), ("ai",)),
                    "AboutToShow": ("i", ("b",)),
                    "AboutToShowGroup": (("ai",), ("ai", "ai")),
                },
            )
            self.watch = Gio.bus_watch_name_on_connection(
                conn, self.watcher, Gio.BusNameWatcherFlags.NONE, self.appeared, None
            )
        except Exception as err:
            self.close()
            print("Mesmerize tray unavailable:", err, file=sys.stderr)

    def export(self, path, iface, methods):
        xml = f'<node><interface name="{iface}">'
        for name, value in self.props[iface].items():
            xml += f'<property name="{name}" type="{value.get_type_string()}" access="read"/>'
        for name, (inputs, outputs) in methods.items():
            xml += f'<method name="{name}">'
            for direction, types in (("in", inputs), ("out", outputs)):
                xml += "".join(
                    f'<arg type="{t}" direction="{direction}"/>' for t in types
                )
            xml += "</method>"
        node = Gio.DBusNodeInfo.new_for_xml(xml + "</interface></node>")
        token = self.conn.register_object(
            path, node.interfaces[0], self.call, self.get, None
        )
        self.objects.append(token)

    def appeared(self, conn, name, owner):
        if self.objects:
            conn.call(
                owner,
                "/StatusNotifierWatcher",
                name,
                "RegisterStatusNotifierItem",
                GLib.Variant("(s)", (self.path,)),
                None,
                Gio.DBusCallFlags.NONE,
                4000,
                None,
                self.registered,
            )

    def registered(self, conn, result):
        try:
            conn.call_finish(result)
        except GLib.Error as err:
            if self.objects:
                print("Mesmerize tray registration:", err, file=sys.stderr)

    def close(self):
        if self.watch:
            Gio.bus_unwatch_name(self.watch)
            self.watch = 0
        for token in self.objects:
            self.conn.unregister_object(token)
        self.objects.clear()
        self.callbacks.clear()

    def get(self, conn, sender, path, iface, name):
        return self.props[iface].get(name)

    def properties(self, key, requested):
        props = (
            {"children-display": GLib.Variant("s", "submenu")}
            if key == 0
            else {
                "label": GLib.Variant("s", self.labels[key]),
                "enabled": GLib.Variant("b", True),
                "visible": GLib.Variant("b", True),
            }
        )
        return {k: v for k, v in props.items() if not requested or k in requested}

    def trigger(self, key):
        if key in self.callbacks:
            try:
                self.callbacks[key]()
            except Exception as err:
                print("Mesmerize tray action:", err, file=sys.stderr)
        return False

    def call(self, conn, sender, path, iface, method, params, reply):
        try:
            data = params.unpack()
            v = GLib.Variant
            out = None
            if iface == self.item:
                if method != "Scroll":
                    GLib.idle_add(self.trigger, 1)
            elif method == "GetLayout":
                key, depth, names = data
                children = []
                if key == 0 and depth != 0:
                    children = [
                        v("(ia{sv}av)", (k, self.properties(k, names), []))
                        for k in self.labels
                    ]
                out = v(
                    "(u(ia{sv}av))", (1, (key, self.properties(key, names), children))
                )
            elif method == "GetGroupProperties":
                keys, names = data
                out = v(
                    "(a(ia{sv}))",
                    (
                        [
                            (k, self.properties(k, names))
                            for k in (keys or [0, *self.labels])
                            if k == 0 or k in self.labels
                        ],
                    ),
                )
            elif method == "GetProperty":
                key, name = data
                out = v("(v)", (self.properties(key, [name])[name],))
            elif method in ("Event", "EventGroup"):
                errors = []
                for key, event, _, _stamp in [data] if method == "Event" else data[0]:
                    if key != 0 and key not in self.labels:
                        errors.append(key)
                    elif event == "clicked" and key:
                        GLib.idle_add(self.trigger, key)
                if method == "EventGroup":
                    out = v("(ai)", (errors,))
            elif method == "AboutToShow":
                out = v("(b)", (False,))
            elif method == "AboutToShowGroup":
                out = v(
                    "(aiai)",
                    ([], [k for k in data[0] if k != 0 and k not in self.labels]),
                )
            reply.return_value(out)
        except Exception as err:
            reply.return_dbus_error("org.freedesktop.DBus.Error.InvalidArgs", str(err))


def run_app():
    class Desk(Gtk.Application):
        def __init__(self):
            super().__init__(
                application_id=ID, flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE
            )
            self.panel = self.movie = self.tray = None
            self.delay = 0
            self.now = "Wallpaper stopped"
            self.attempts = 0
            self.exit_code = 0

        def do_startup(self):
            Gtk.Application.do_startup(self)
            self.css = Gtk.CssProvider()
            self.css.load_from_data(GLASS_CSS)
            Gtk.StyleContext.add_provider_for_screen(
                Gdk.Screen.get_default(),
                self.css,
                Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION,
            )
            self.tray = Tray(
                self.get_dbus_connection(),
                lambda: self.present(True),
                self.play_saved,
                self.stop,
            )

        def present(self, wallpaper=False, page=None):
            if self.panel is None:
                self.panel = Panel(self)
            if wallpaper or page:
                self.panel.stack.set_visible_child_name(page or "wall")
            self.panel.win.present()

        def status(self, msg):
            self.now = str(msg).encode("utf-8", "replace").decode()
            if self.panel:
                self.panel.now.set_text(self.now)

        def cancel_login(self):
            if self.delay:
                GLib.source_remove(self.delay)
                self.delay = 0
                self.release()

        def stop(self):
            self.cancel_login()
            if self.movie:
                self.movie.stop()
            self.exit_code = 0
            self.status("Wallpaper stopped")

        def play(self, pref):
            self.cancel_login()
            if self.movie is None:
                self.movie = Movie(self, self.status)
            self.movie.play(pref)
            self.exit_code = 0

        def play_saved(self):
            self.cancel_login()
            self.begin_saved()

        def begin_saved(self):
            pref = preferences()
            if Path(pref["folder"]) == DEFAULT:
                folder_path(pref["folder"])
            if self.movie is None:
                self.movie = Movie(self, self.status)
            self.movie.play(pref)
            self.exit_code = 0

        def after_login(self):
            # The COSMIC target is activated before cosmic-bg. Give its layer
            # time to map, even on machines where the panel is slow to start.
            self.attempts += 1
            if (
                self.attempts < 10
                and getattr(self, "cosmic", False)
                and not self.bg_ready
            ):
                if running_background():
                    self.bg_ready = self.attempts
                else:
                    return True
            if self.attempts < max(5, self.bg_ready + 3):
                return True
            try:
                if not (self.movie and self.movie.worker):
                    self.begin_saved()
                    print("Wallpaper player started from saved settings.", flush=True)
            except Exception as e:
                self.status(e)
                print(e, file=sys.stderr)
                if self.attempts < 25:
                    return True
                self.exit_code = 1
            self.delay = 0
            self.release()
            return False

        def do_command_line(self, cmdline):
            args = cmdline.get_arguments()[1:]
            try:
                if "--stop" in args:
                    self.stop()
                elif "--play" in args:
                    self.play_saved()
                elif "--login" in args or "--service" in args:
                    if not self.delay and not (self.movie and self.movie.worker):
                        self.hold()
                        self.attempts = self.bg_ready = 0
                        self.cosmic = os.path.basename(peer_path()) == "cosmic-comp"
                        self.delay = GLib.timeout_add_seconds(1, self.after_login)
                        self.status("Waiting for the desktop…")
                elif "--player-status" in args:
                    playing = bool(self.movie and self.movie.worker)
                    live = (
                        playing
                        and self.movie.new is not None
                        and any(w.get_mapped() for w in self.movie.layers)
                    )
                    cmdline.print_literal(
                        f"{self.now} · mapped {'yes' if live else 'no'}\n"
                    )
                else:
                    self.present("--wallpaper" in args, "theme" if "--theme" in args else None)
                return 0
            except Exception as e:
                self.status(e)
                print(str(e), file=sys.stderr)
                return 1

        def do_shutdown(self):
            self.stop()
            if self.tray:
                self.tray.close()
            Gtk.Application.do_shutdown(self)

    app = Desk()
    result = app.run(sys.argv)
    return result or app.exit_code


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group()
    group.add_argument(
        "--fetch-hdr",
        metavar="DIRECTORY",
        help="Download pinned third-party Arch COSMIC HDR package and verify its checksum. No install.",
    )
    for flag, help_text in (
        ("show", "Open the controls (default)"),
        ("check", "Report the session and tools"),
        ("install", "Create per-user menu entries"),
        ("uninstall", "Remove entries, installed copy and login playback"),
        ("tahoe", "Open Tahoe with plasmawindowed"),
        (
            "install-login",
            "Install or upgrade, enable the user service and play the saved selection",
        ),
        ("wallpaper", "Open wallpaper settings"),
        ("theme", "Open the theme picker"),
        ("player-status", "Show the player and layer state"),
        ("login-status", "Show saved settings and user service state"),
        ("service", "Run the login service"),
        ("play", "Shuffle the saved folder"),
        ("stop", "Stop wallpaper and keep the desktop"),
        ("login", "Run the legacy login entry if enabled"),
    ):
        group.add_argument("--" + flag, action="store_true", help=help_text)
    opts = parser.parse_args()
    if opts.fetch_hdr:
        fetch_hdr(opts.fetch_hdr)
        return 0
    if opts.login_status:
        login_report()
        return 0
    if opts.login and not (enabled() or AUTO.exists()):
        return 0
    if opts.service and not service_ready():
        return 0
    if opts.install or opts.uninstall or opts.install_login:
        install(opts.uninstall, opts.install_login)
        return 0
    if opts.check:
        return report()
    if opts.tahoe and detect_backend() == "cosmic" and shutil.which("cosmic-app-library"):
        start(["cosmic-app-library"])
        return 0
    if opts.tahoe:
        try:
            return launch()
        except (RuntimeError, OSError) as e:
            bindings()
            alert(str(e))
            return 1
    if os.environ.get("WAYLAND_DISPLAY"):
        os.environ["GDK_BACKEND"] = "wayland"
        # systemd may have a different PATH from the HDR login wrapper.
        if peer_path() == "/usr/lib/cosmic-hdr/cosmic-comp":
            os.environ["PATH"] = "/usr/lib/cosmic-hdr:" + os.environ.get(
                "PATH", os.defpath
            )
    bindings()
    GLib.set_prgname("mesmerize-desk")
    GLib.set_application_name("Mesmerize Desk")
    if not Gdk.Display.get_default():
        raise RuntimeError("Run from your graphical desktop session.")
    return run_app()


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (
        ImportError,
        RuntimeError,
        OSError,
        ValueError,
        subprocess.CalledProcessError,
    ) as exc:
        print("Mesmerize Desk:", exc, file=sys.stderr)
        sys.exit(1)
