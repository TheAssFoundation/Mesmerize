# SPDX-License-Identifier: GPL-3.0-only
# Pure logic of the Mesmerize menu (no display needed, tested by tests/test_menu_core.py):
# the list of programs, the settings file, the colours of the selected COSMIC theme, and the Super toggle's pid file.
# Written with AI assistance (Claude).
import configparser, json, os, re, shlex, shutil, signal, subprocess
from pathlib import Path

SETTINGS_ID = "com.system76.CosmicSettings"  # the main Settings entry: always first
DEFAULTS = {"icon_size": 96, "width": 1100, "height": 720}
LIMITS = {"icon_size": (48, 160), "width": (600, 7680), "height": (400, 4320)}
EDGE, OUTSIDE, CORNER = 12, 8, 28  # px that resize: inside and outside the border, and how near a corner takes both sides
THEME_ROOT = Path.home() / ".config/cosmic"
DESKTOP_DIRS = [Path("/usr/share/applications"), Path.home() / ".local/share/applications"]  # later = wins


def app_dirs():
    return DESKTOP_DIRS


def read_entries(dirs=None):
    """Programs the menu shows: Hidden/NoDisplay entries, COSMIC sub-pages and entries whose program is missing are left out.
    User files override system files of the same name. Settings first, then by name."""
    chosen = {}
    for d in (dirs or DESKTOP_DIRS):
        if not Path(d).is_dir():
            continue
        for f in sorted(Path(d).glob("*.desktop")):
            chosen[f.name] = f
    out = []
    for name, f in chosen.items():
        cp = configparser.ConfigParser(interpolation=None, strict=False)
        try:
            cp.read(f, encoding="utf-8")
        except (configparser.Error, UnicodeDecodeError):
            continue
        if not cp.has_section("Desktop Entry"):
            continue
        e = cp["Desktop Entry"]
        if e.get("Type", "") != "Application" or e.get("Hidden", "false") == "true" or e.get("NoDisplay", "false") == "true":
            continue
        ident = name[: -len(".desktop")]
        only = [s for s in e.get("OnlyShowIn", "").split(";") if s]
        if only and ident != SETTINGS_ID:
            continue
        if "TryExec" in e and not shutil.which(e["TryExec"]):
            continue
        if not e.get("Exec") or not e.get("Name"):
            continue
        out.append({"id": ident, "name": e["Name"], "icon": e.get("Icon", ""), "exec": e["Exec"], "path": str(f)})
    seen, rows = set(), []
    for r in out:
        if r["name"] in seen:
            continue
        seen.add(r["name"])
        rows.append(r)
    first = [r for r in rows if r["id"] == SETTINGS_ID]
    rest = sorted((r for r in rows if r["id"] != SETTINGS_ID), key=lambda r: r["name"].lower())
    return first + rest


def clean_exec(cmd):
    """The argument list of an Exec line; field codes (%f %u ...) are dropped, since no files or URLs are passed."""
    return [p for p in shlex.split(cmd) if not re.fullmatch(r"%[fFuUdDnNickvm]", p)]


CRATE_YARD = "net.mesmerize.Crate"  # crate's own window: the one program a box makes no sense for


def can_box(row):
    """Whether this entry can be started in a box: crate is installed, and it is not crate itself."""
    return row["id"] != CRATE_YARD and shutil.which("crate-app") is not None


def crate_apps():
    """The programs crate knows (its own list); none when crate is missing or does not answer."""
    try:
        out = subprocess.run(["crate", "apps", "--json"], capture_output=True, text=True, timeout=5).stdout
        return json.loads(out)
    except (OSError, ValueError, subprocess.TimeoutExpired):
        return []


def boxed_app(row, apps):
    """The crate app that starts the same command as this entry, or None."""
    words = clean_exec(row["exec"])
    return next((a for a in apps if a["command"] == words), None)


def filter_entries(rows, query):
    q = (query or "").strip().lower()
    if not q:
        return list(rows)
    return [r for r in rows if q in r["name"].lower()]


def clamp(name, value):
    lo, hi = LIMITS[name]
    return max(lo, min(hi, int(value)))


def edge_at(x, y, w, h):
    """Which border the place (counted from the window's upper left corner) is on, as (dx, dy) with -1, 0 or 1 each:
    (1, 0) right side, (-1, -1) top left corner, (0, 0) not on a border."""
    inside = min(x, y, w - x, h - y)
    if not -OUTSIDE <= inside < EDGE:
        return (0, 0)
    dx = -1 if x < CORNER else 1 if x > w - CORNER else 0
    dy = -1 if y < CORNER else 1 if y > h - CORNER else 0
    return (dx, dy)


def drag_length(pointer, screen, grip):
    """The new width (or height) while a border is dragged. The window stays centred, so both sides move and the border is
    half the length from the middle. pointer: its place on the screen; screen: the screen's length; grip: how far inside
    the border it was taken (negative: outside)."""
    return round(2 * (abs(pointer - screen / 2) + grip))


def fit(settings, screen):
    """The size to show on a screen of (width, height): the saved one, never larger than the screen."""
    return tuple(max(1, min(settings[k], s)) for k, s in zip(("width", "height"), screen))


def load_settings(path):
    """The saved size settings; anything missing, unreadable or out of range falls back to the defaults."""
    s = dict(DEFAULTS)
    try:
        data = json.loads(Path(path).read_text())
        for k in DEFAULTS:
            if k in data:
                s[k] = clamp(k, data[k])
    except (OSError, ValueError, TypeError):
        pass
    return s


def save_settings(path, settings):
    s = {k: clamp(k, settings.get(k, DEFAULTS[k])) for k in DEFAULTS}
    p = Path(path)
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(s, indent=2) + "\n")
    os.replace(tmp, p)
    return s


def theme_colours(root=THEME_ROOT):
    """Colours of the selected COSMIC theme (dark or light, as set): base, text ('on') and accent. Falls back to Dunes Dark."""
    mode = root / "com.system76.CosmicTheme.Mode/v1/is_dark"
    dark = True
    try:
        dark = mode.read_text().strip() != "false"
    except OSError:
        pass
    folder = root / ("com.system76.CosmicTheme.Dark/v2" if dark else "com.system76.CosmicTheme.Light/v2")
    colours = {"base": "#2A2826", "on": "#FFFFFF", "accent": "#D2B297", "hover": "#53514F", "dark": dark}
    try:
        bg = (folder / "background").read_text()
        m = re.search(r'\bbase:\s*"#([0-9A-Fa-f]{6})', bg)
        if m:
            colours["base"] = "#" + m.group(1).upper()
        m = re.search(r'\bon:\s*"#([0-9A-Fa-f]{6})', bg)
        if m:
            colours["on"] = "#" + m.group(1).upper()
        acc = (folder / "accent").read_text()
        m = re.search(r'\bbase:\s*"#([0-9A-Fa-f]{6})', acc)
        if m:
            colours["accent"] = "#" + m.group(1).upper()
        hov = re.search(r'\bhover:\s*"#([0-9A-Fa-f]{6})', (folder / "background").read_text())
        if hov:
            colours["hover"] = "#" + hov.group(1).upper()
    except OSError:
        pass
    return colours


def pid_is_our_menu(pid, marker=b"mesmerize-menu"):
    """True when the process is a running copy of this menu (checked by its own command line and name)."""
    try:
        cmd = Path(f"/proc/{pid}/cmdline").read_bytes().split(b"\0")
    except OSError:
        return False
    return any(marker in part for part in cmd)


def stop_open_menu(pid_file, own_pid):
    """Stops the menu that is open, if one is (by the number in pid_file, and only if it is our menu). True if one was stopped."""
    try:
        pid = int(Path(pid_file).read_text().strip())
    except (OSError, ValueError):
        return False
    if pid == own_pid or not pid_is_our_menu(pid):
        try:
            Path(pid_file).unlink()
        except OSError:
            pass
        return False
    os.kill(pid, signal.SIGTERM)
    return True


def program_env(env):
    """The environment for a program started from the menu: without the libraries and the mark that are the menu's own."""
    return {k: v for k, v in env.items() if k not in ("LD_PRELOAD", "MZ_MENU_PRELOADED")}
