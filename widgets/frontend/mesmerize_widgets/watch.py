"""The desktop's widgets, for as long as the session lasts: starts eww, shows the layout, feeds the widgets, and shows
everything again when a screen appears.

A screen that goes away (a TV switched off) takes the widgets on it along, and eww 0.6.0 does not put them back.
"""
import os
import signal
import subprocess
import sys
import time

import gi

gi.require_version('Gdk', '3.0')
from gi.repository import Gdk, GLib  # noqa: E402

from .feeds import Server  # noqa: E402
from .model import Problem  # noqa: E402

SETTLE = 1000       # milliseconds after the last screen appeared; it has its size and scale by then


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
    process = subprocess.Popen([session.eww.program, '--config', session.config, 'daemon', '--no-daemonize'],
                               stdin=subprocess.DEVNULL, env=env)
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
    server = Server(session)
    eww = start_eww(session)
    loop, due, status = GLib.MainLoop(), None, 0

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

    display.connect('monitor-added', came)
    display.connect('closed', lambda *_: loop.quit())
    GLib.child_watch_add(GLib.PRIORITY_DEFAULT, eww.pid, ended)
    for number in (signal.SIGTERM, signal.SIGINT):
        GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, number, stop)
    GLib.idle_add(lambda: (show(False), GLib.SOURCE_REMOVE)[1])
    loop.run()
    server.close()
    if status == 0:
        eww.terminate()
    return status
