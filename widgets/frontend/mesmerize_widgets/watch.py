"""The desktop's widgets, for as long as the session lasts: starts eww, shows the layout, feeds the widgets, and shows
everything again when a screen appears.

A screen that goes away (a TV switched off) takes the widgets on it along, and eww 0.6.0 does not put them back.
"""
import ctypes
import faulthandler
import json
import os
import signal
import subprocess
import sys
import time

import gi

gi.require_version('Gdk', '3.0')
from gi.repository import Gdk, Gio, GLib  # noqa: E402

from .feeds import Server  # noqa: E402
from .model import Problem  # noqa: E402

SETTLE = 1000       # milliseconds after the last screen appeared; it has its size and scale by then


BEAT = float(os.environ.get('MESMERIZE_WIDGETS_BEAT') or 15)         # seconds between two looks at whether all still moves
NAME = 'net.mesmerize.Widgets'      # held while this runs: Mesmerize's process protection asks it whether all is well


def _with_us():
    """In eww's process before it starts: it goes when this program goes, even one that no longer listens."""
    ctypes.CDLL(None).prctl(1, signal.SIGKILL)          # PR_SET_PDEATHSIG


def _bus(name, path, face, method, arguments=None):
    """One call on the session bus; None when nobody answers."""
    try:
        return Gio.bus_get_sync(Gio.BusType.SESSION).call_sync(name, path, face, method, arguments, None, Gio.DBusCallFlags.NO_AUTO_START, 2000).unpack()
    except GLib.Error:
        return None


def alone():
    """Take the name. False when another one of these has it."""
    free = _bus('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus', 'RequestName', GLib.Variant('(su)', (NAME, 4)))
    return free is None or free[0] in (1, 4)


def protected():
    """Whether Mesmerize's session looks after the widgets (Settings, Process protection), so that systemd must not as well."""
    path = '/net/mesmerize/Recovery1'
    said = _bus('net.mesmerize.Recovery1', path, 'net.mesmerize.Recovery1', 'Ledger')
    return bool(said) and any(one.get('id') == 'mesmerize-widgets' for one in json.loads(said[0]).get('services', []))


def start_eww(session):
    """Our own eww, with the module that moves its windows. One left from before is asked to go first."""
    if session.eww.run('ping')[0] == 0:
        session.eww.run('kill')
        time.sleep(0.3)
    if os.path.exists(session.state):
        os.remove(session.state)
    env = {**os.environ, 'MESMERIZE_WIDGETS_SOCKET': os.path.join(session.runtime, 'socket'),
           'MESMERIZE_WIDGETS_FEED': session.tool('mesmerize-widgets-feed')}
    module = session.tool('libmesmerize-eww-place.so')
    if os.path.exists(module):
        env['MESMERIZE_EWW_PLACE'] = session.place.path
        env['GTK_MODULES'] = ':'.join(filter(None, (os.environ.get('GTK_MODULES'), module)))
    session.eww.ours = True
    process = subprocess.Popen([session.eww.program, '--config', session.config, 'daemon', '--no-daemonize'],
                               stdin=subprocess.DEVNULL, env=env, preexec_fn=_with_us)
    end = time.monotonic() + 20
    while session.eww.run('ping')[0]:
        if process.poll() is not None or time.monotonic() > end:
            raise Problem('eww did not start; what it said is above.')
        time.sleep(0.05)
    return process


def run(session):
    display = Gdk.Display.get_default()
    if display is None:
        raise Problem('There is no desktop to show widgets on (no Wayland display).')
    if not alone():
        print('mesmerize-widgets is running already.', file=sys.stderr)
        return 0
    server = Server(session)
    eww = start_eww(session)
    loop, due, status, silent = GLib.MainLoop(), None, 0, 0

    def show(force):
        try:
            session.apply(session.layout(), force)
        except Problem as problem:      # a file with a mistake in it: say so and wait, it may be put right
            print(problem, file=sys.stderr, flush=True)

    def again():
        nonlocal due
        due = None
        server.refresh()
        show(True)          # every widget anew: eww may still count as open what the screen took with it
        return GLib.SOURCE_REMOVE

    def came(*_):
        nonlocal due
        if due:
            GLib.source_remove(due)
        due = GLib.timeout_add(SETTLE, again)

    def stop():
        loop.quit()
        return GLib.SOURCE_REMOVE

    def ended(_number, _status):        # the service starts both again
        nonlocal status
        print('eww has ended', file=sys.stderr, flush=True)
        status = 1
        loop.quit()

    def beat():
        """Nothing may stand still unnoticed. When this is not reached for four beats the program says where it hangs and
        ends; when eww does not answer for four, it ends too. Whoever protects it starts both again."""
        nonlocal silent, status
        faulthandler.dump_traceback_later(4 * BEAT, exit=True)
        silent = silent + 1 if session.eww.run('ping')[0] else 0
        if silent >= 4:
            print('eww has stopped answering', file=sys.stderr, flush=True)
            status = 1
            eww.kill()
            loop.quit()
        return GLib.SOURCE_CONTINUE

    # the system's text made larger or smaller: the widgets follow
    source = Gio.SettingsSchemaSource.get_default()
    look = Gio.Settings.new('org.gnome.desktop.interface') if source and source.lookup('org.gnome.desktop.interface', True) else None
    for key in ('font-name', 'text-scaling-factor') if look else ():
        look.connect(f'changed::{key}', lambda *_: (server.refresh(), show(False)))
        look.get_value(key)         # only keys that were read are reported
    display.connect('monitor-added', came)
    display.connect('closed', lambda *_: loop.quit())
    GLib.child_watch_add(GLib.PRIORITY_DEFAULT, eww.pid, ended)
    for number in (signal.SIGTERM, signal.SIGINT):
        GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, number, stop)
    beat()
    GLib.timeout_add(int(1000 * BEAT), beat)
    GLib.idle_add(lambda: (show(False), GLib.SOURCE_REMOVE)[1])
    loop.run()
    faulthandler.cancel_dump_traceback_later()
    server.close()
    if status == 0:
        eww.terminate()
    return status
