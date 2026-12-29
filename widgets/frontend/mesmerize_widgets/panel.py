"""Keeps the top panel's size within what fits the screen.

A panel size is a step from XS to XL. Each step needs room: at 960 pixels across (1080p at 200 %) M, L and XL hide tray
icons behind "•••" and the calendar runs into the dock; at 1280 pixels XL does the same, M does not; at 1920 and wider
all sizes fit. The width is the screen's logical width (pixels divided by the scale), as the desktop reports it.

The size you choose in Settings is kept in ~/.config/mesmerize/panel-size.json. When a screen is too small the panel is
written one step smaller; when a bigger screen comes back it is written as you chose. A change of size made by you while
the cap applies is taken as your choice from then on.
"""
import json
import os

ORDER = ['XS', 'S', 'M', 'L', 'XL']
# (smallest logical width, the largest size that fits from there on)
LIMITS = [(1920, 'XL'), (1280, 'M'), (0, 'XS')]
PANEL = os.path.join(os.path.expanduser('~'), '.config', 'cosmic', 'com.system76.CosmicPanel.Panel', 'v1', 'size')
STATE = os.path.join(os.path.expanduser('~'), '.config', 'mesmerize', 'panel-size.json')


def cap(width):
    """The largest size for a screen this many logical pixels wide."""
    for minimum, size in LIMITS:
        if width >= minimum:
            return size
    return 'XS'


def read(path=PANEL):
    """The panel's size as the desktop stores it (XS..XL), 'M' when the file is missing, None for anything else."""
    try:
        with open(path, encoding='utf-8') as handle:
            value = handle.read().strip()
    except FileNotFoundError:
        return 'M'
    return value if value in ORDER else None


def load(path=STATE):
    try:
        with open(path, encoding='utf-8') as handle:
            state = json.load(handle)
        return state if isinstance(state, dict) else {}
    except (FileNotFoundError, ValueError):
        return {}


def save(state, path=STATE):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    temporary = path + '.tmp'
    with open(temporary, 'w', encoding='utf-8') as handle:
        json.dump(state, handle, indent=1)
        handle.write('\n')
    os.replace(temporary, path)


def write(size, path=PANEL):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    temporary = path + '.tmp'
    with open(temporary, 'w', encoding='utf-8') as handle:
        handle.write(size + '\n')
    os.replace(temporary, path)


def apply(width, panel=PANEL, state_file=STATE):
    """Sets the panel to the size it should have on a screen this wide. Returns the size written, or None when nothing
    was changed (a size this module does not know, such as a custom one, is left alone)."""
    current = read(panel)
    if current is None:
        return None
    state = load(state_file)
    if state.get('applied') != current:       # changed by the owner, not by us: that is the new choice
        state['wanted'] = current
    wanted = state.get('wanted') or current
    if wanted not in ORDER:
        wanted = current
    target = min(wanted, cap(width), key=ORDER.index)
    if target != current:
        write(target, panel)
    state.update(applied=target, wanted=wanted, width=width)
    save(state, state_file)
    return target if target != current else None


def fit(display):
    """Applies the cap for the narrowest screen there is (the panel is the same on every screen)."""
    count = display.get_n_monitors()
    if not count:
        return None
    width = min(display.get_monitor(number).get_geometry().width for number in range(count))
    return apply(width)
