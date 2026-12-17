# SPDX-License-Identifier: MIT
"""Read-only inventory for the Gamescope and Deckify comparison."""
import datetime
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from desktops import inventory
from session import STATE, inspect, report, Problem


def lines(command, keep=None):
    if not shutil.which(command[0]):
        return command[0] + ' unavailable'
    try:
        result = subprocess.run(command, capture_output=True, text=True, errors='replace',
                                timeout=5, stdin=subprocess.DEVNULL,
                                env=dict(os.environ, LC_ALL='C', NO_COLOR='1'))
    except (OSError, subprocess.TimeoutExpired) as exc:
        return str(exc)
    if result.returncode and not result.stdout:
        return f'{command[0]} returned {result.returncode}. No data.'
    text = re.sub(r'\x1b\[[0-9;]*m', '', result.stdout)
    rows = [x.strip() for x in text.splitlines() if x.strip() and
            (not keep or re.search(keep, x, flags=re.I))]
    return '\n'.join(rows[:48]) or 'No matching entries reported.'


def summary(config, screen):
    try:
        head = report(*inspect(config, screen))
    except (Problem, OSError) as exc:
        head = 'Preflight issue\n' + str(exc)
    found = inventory()
    wsi = []
    for base in (Path('/usr/share'), Path('/usr/local/share'),
                 Path(os.environ.get('XDG_DATA_HOME') or Path.home()/'.local/share')):
        for path in (base/'vulkan').glob('*layer.d/*.json'):
            if 'gamescope' in path.name.lower() or 'hdr' in path.name.lower():
                wsi.append(str(path))
    path = '/usr/bin/steamos-session-select'
    owner = lines(['pacman', '-Qo', path]) if Path(path).exists() else 'System helper absent.'
    records = [
        datetime.datetime.now().astimezone().isoformat(timespec='seconds'), head,
        'Gamescope desktop options\n' + str(config),
        'Installed login entries\n' + ('\n'.join(f'{k}   {v}' for k, v in found.items()) or 'None found'),
        'Existing package and session owner\n' + owner + '\n' +
        lines(['pacman', '-Q'], r'^(gamescope\S*|steam(?:os\S*)?|plasma-login-manager|sddm|(?:lib32-)?(?:vulkan-radeon\S*|mesa\S*))\s'),
        'Host desktop output\n' + lines(['kscreen-doctor', '-o'], r'Output:|[0-9]+x[0-9]+@|VRR:|HDR:|wide color|color profile source|bit depth'),
        'Advertised Wayland interfaces\n' + lines(['wayland-info'], r'(color_manager|color_management|hdr_metadata|tearing_control|presentation|relative_pointer|pointer_constraints)'),
        'Vulkan manifest names\n' + ('\n'.join(wsi) or 'No Gamescope or HDR manifests found in common locations.'),
        'The system helper is never launched by this test. A flag, interface or installed manifest does not prove active HDR or VRR.',
        'Physical checks pending\nGame HDR mode and calibrated output • display HDR indicator • changing refresh during variable frame times • pointer release on exit']
    return '\n\n'.join(records)


def save(text):
    STATE.mkdir(mode=0o700, parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile('w', prefix='check-', suffix='.txt', dir=STATE, delete=False) as f:
        print(text, file=f)
        return Path(f.name)
