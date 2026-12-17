# SPDX-License-Identifier: MIT
"""Select an existing graphical login or open a supported seat's greeter."""
from __future__ import annotations

import configparser
import dataclasses
import os
from pathlib import Path
import re
import subprocess
import time

from session import Problem, tool

DM = 'org.freedesktop.DisplayManager'
IFACE = DM + '.Seat'
SESSION_DIRS = ('/usr/local/share/wayland-sessions', '/usr/share/wayland-sessions',
                '/usr/local/share/xsessions', '/usr/share/xsessions')


def inventory(dirs=SESSION_DIRS):
    found = {}
    for directory in dirs:
        for path in sorted(Path(directory).glob('*.desktop')):
            try:
                cfg = configparser.ConfigParser(interpolation=None, strict=False)
                cfg.read(path)
                item = cfg['Desktop Entry']
                if item.getboolean('Hidden', False) or item.getboolean('NoDisplay', False):
                    continue
                found.setdefault(path.name, item.get('Name') or path.stem)
            except (configparser.Error, KeyError, OSError, ValueError):
                continue
    return found


def command(*args):
    try:
        p = subprocess.run([tool(args[0]), *args[1:]], capture_output=True, text=True,
                           errors='replace', timeout=5, stdin=subprocess.DEVNULL,
                           env=dict(os.environ, LC_ALL='C', SYSTEMD_COLORS='0'))
    except (subprocess.TimeoutExpired, OSError) as exc:
        raise Problem(f'{args[0]} unavailable. {exc}') from exc
    if p.returncode:
        raise Problem((p.stderr.strip() or f'{args[0]} failed')[:400])
    return p.stdout.strip()


def properties(sid):
    if not re.fullmatch(r'[a-zA-Z0-9_][a-zA-Z0-9_.-]*', sid):
        raise Problem('Unexpected session ID.')
    fields = ('Id', 'User', 'Type', 'Remote', 'Seat', 'Class', 'Desktop',
              'State', 'Active', 'LockedHint', 'VTNr', 'Leader')
    text = command('loginctl', 'show-session', sid, '--no-pager',
                   *('--property=' + x for x in fields))
    return dict(line.split('=', 1) for line in text.splitlines() if '=' in line)


def eligible(info):
    return (info.get('User') == str(os.getuid()) and info.get('Class') in ('user', 'user-early')
            and info.get('Remote') == 'no' and info.get('Type') in ('wayland', 'x11')
            and bool(info.get('Seat')) and info.get('State') in ('active', 'online')
            and bool(info.get('Id')) and bool(info.get('Leader')))


def current():
    sid = os.environ.get('XDG_SESSION_ID') or 'auto'
    data = properties(sid)
    if not eligible(data) or data.get('Active') != 'yes':
        raise Problem('No active local graphical login could be confirmed. Open the switcher from the desktop.')
    return data


def identity(info):
    return tuple(info.get(k) for k in ('Id', 'Seat', 'Leader', 'User', 'Type'))


def greeter():
    path = os.environ.get('XDG_SEAT_PATH', '')
    if not re.fullmatch('/org/freedesktop/DisplayManager/[A-Za-z0-9_/]+', path):
        return ''
    try:
        available = command('busctl', '--system', 'get-property', DM, path, IFACE, 'CanSwitch')
        return path if available == 'b true' else ''
    except Problem:
        return ''


@dataclasses.dataclass(frozen=True)
class Destination:
    label: str
    source: tuple
    target: tuple = ()
    greeter_path: str = ''


def choices():
    src = current()
    options = []
    listing = command('loginctl', 'list-sessions', '--no-legend', '--no-pager')
    for line in listing.splitlines():
        cols = line.split()
        if not cols or cols[0] == src['Id']:
            continue
        try:
            data = properties(cols[0])
        except Problem:
            continue
        if (eligible(data) and data['Seat'] == src['Seat'] and data['Id'] != src['Id']
                and 'gamescope' not in data.get('Desktop', '').lower()):
            name = data.get('Desktop') or data['Type']
            options.append(Destination(f'{name}  ·  session {data["Id"]}', identity(src), identity(data)))
    path = greeter()
    if path:
        options.append(Destination('Open the login screen', identity(src), greeter_path=path))
    return options


def switch(option):
    src = current()
    if identity(src) != option.source:
        raise Problem('The active login changed. Reopen the switcher.')
    if option.target:
        target = properties(option.target[0])
        if (not eligible(target) or identity(target) != option.target or
                target['Seat'] != src['Seat'] or target['Id'] == src['Id']):
            raise Problem('That desktop is no longer available.')
    elif not option.greeter_path or greeter() != option.greeter_path:
        raise Problem('The login screen is unavailable on this seat.')
    command('loginctl', 'lock-session', src['Id'])
    for _ in range(25):
        locked = properties(src['Id'])
        if identity(locked) != option.source or locked.get('Active') != 'yes':
            raise Problem('The active desktop changed before switching.')
        if locked.get('LockedHint') == 'yes':
            break
        time.sleep(.2)
    else:
        raise Problem('This desktop did not confirm a lock. Stayed in the current session.')
    if option.target:
        target = properties(option.target[0])
        if not eligible(target) or identity(target) != option.target:
            raise Problem('Destination closed while locking.')
        command('loginctl', 'activate', target['Id'])
    else:
        if greeter() != option.greeter_path:
            raise Problem('Login screen unavailable after locking.')
        command('busctl', '--system', 'call', DM, option.greeter_path, IFACE, 'SwitchToGreeter')
