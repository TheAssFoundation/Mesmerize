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
import threading
import time

import cairo
import gi

gi.require_version('Gtk', '3.0')
gi.require_version('Gdk', '3.0')
gi.require_version('GtkLayerShell', '0.1')
from gi.repository import Gdk, Gio, GLib, Gtk, GtkLayerShell as Layer  # noqa: E402

from . import panel  # noqa: E402
from .feeds import Server  # noqa: E402
from .model import Problem  # noqa: E402

SETTLE = 1000       # milliseconds after the last screen appeared; it has its size and scale by then


BEAT = float(os.environ.get('MESMERIZE_WIDGETS_BEAT') or 15)         # seconds between two looks at whether all still moves
NAME = 'net.mesmerize.Widgets'      # held while this runs: Mesmerize's process protection asks it whether all is well


class Room:
    """How much of each screen the panels leave free. Two clear strips per screen, one pixel wide, lie along its edges behind
    everything: the compositor makes them as long as the room there is, and tells when that changes."""

    def __init__(self, path, changed):
        self.path, self.changed, self.strips, self.said, self.due = path, changed, [], None, None
        self.look()

    def look(self):
        for _number, _axis, strip in self.strips:
            strip.destroy()
        display = Gdk.Display.get_default()
        self.strips = [(number, axis, self.strip(display.get_monitor(number), axis)) for number in range(display.get_n_monitors()) for axis in (0, 1)]

    def strip(self, monitor, axis):
        window = Gtk.Window(app_paintable=True, can_focus=False, accept_focus=False)
        window.set_visual(window.get_screen().get_rgba_visual() or window.get_screen().get_system_visual())
        Layer.init_for_window(window)
        Layer.set_namespace(window, 'mesmerize-widgets-room')
        Layer.set_monitor(window, monitor)
        Layer.set_layer(window, Layer.Layer.BACKGROUND)
        for edge in (Layer.Edge.LEFT, Layer.Edge.TOP, (Layer.Edge.RIGHT, Layer.Edge.BOTTOM)[axis]):
            Layer.set_anchor(window, edge, True)
        window.set_size_request(1, 1)
        window.connect('draw', lambda *_: True)
        window.connect('realize', lambda one: one.get_window().input_shape_combine_region(cairo.Region(), 0, 0))
        window.connect('size-allocate', self.soon)
        window.show()
        return window

    def soon(self, *_):
        if not self.due:
            self.due = GLib.timeout_add(100, self.tell)

    def tell(self):
        self.due, display = None, Gdk.Display.get_default()
        found = {}
        for number, axis, strip in self.strips:
            found.setdefault(number, [0, 0])[axis] = strip.get_allocated_height() if axis else strip.get_allocated_width()
        rows = []
        for number, free in found.items():
            monitor = display.get_monitor(number)
            if monitor and min(free) > 1:
                whole = monitor.get_geometry()
                rows.append([number, whole.width, whole.height, min(free[0], whole.width), min(free[1], whole.height)])
        if rows and len(rows) == display.get_n_monitors() and rows != self.said:
            self.said = rows
            with open(f'{self.path}.part', 'w') as file:
                json.dump(rows, file)
            os.replace(f'{self.path}.part', self.path)
            self.changed()
        return GLib.SOURCE_REMOVE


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


WEDGE = 2           # beats in a row without an answer from eww's state before eww is restarted (about 30 s; a fresh eww has wedged often)


def state_probe(session):
    """Asks eww for its state in a thread (the answer needs eww's GUI thread, so it can take long or never come).
    The result dict gets 'bytes' (what eww printed; 0 on no answer) and 'done' when the answer is in."""
    result = {}

    def ask():
        try:
            done = subprocess.run([session.eww.program, '--config', session.config, 'state'], capture_output=True, timeout=5)
            result['bytes'] = len(done.stdout)
        except (subprocess.TimeoutExpired, OSError):
            result['bytes'] = 0
        result['done'] = True
    threading.Thread(target=ask, daemon=True).start()
    return result


def gui_trace(pid):
    """What eww's GUI thread (its thread id is the process id) waits on: for the journal, when eww is restarted."""
    try:
        with open(f'/proc/{pid}/task/{pid}/wchan') as file:
            return file.read().strip() or 'running'
    except OSError as error:
        return type(error).__name__


def run(session):
    display = Gdk.Display.get_default()
    if display is None:
        raise Problem('There is no desktop to show widgets on (no Wayland display).')
    if not alone():
        print('mesmerize-widgets is running already.', file=sys.stderr)
        return 0
    server = Server(session)
    eww = start_eww(session)
    loop, due, status, silent, first = GLib.MainLoop(), None, 0, 0, None
    probe, mute = None, 0          # the state answers in a row missing (see state_probe)

    def show(force):
        try:
            session.apply(session.layout(), force)
        except Problem as problem:      # a file with a mistake in it: say so and wait, it may be put right
            print(problem, file=sys.stderr, flush=True)

    def settle():
        """The room is known, or has changed (a panel came or went)."""
        nonlocal first
        if first:
            GLib.source_remove(first)
            first = None
        server.refresh()
        show(False)

    def late():
        nonlocal first
        first = None
        show(False)
        return GLib.SOURCE_REMOVE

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

    def ended(number, _status):         # the service starts both again (an eww we ended on purpose is not this one)
        nonlocal status
        if number != eww.pid:
            return
        print('eww has ended', file=sys.stderr, flush=True)
        status = 1
        loop.quit()

    def restart_eww():
        """A fresh eww, inside this watch: the service counts an exit as a failure and pauses after a few, so it is not
        ended for this. The old one is ended by its exact process id first."""
        nonlocal eww
        old = eww
        old.kill()
        old.wait()
        eww = start_eww(session)
        GLib.child_watch_add(GLib.PRIORITY_DEFAULT, eww.pid, ended)
        show(True)

    def beat():
        """Nothing may stand still unnoticed. When this is not reached for four beats the program says where it hangs and
        ends; when eww does not answer for four, it ends too. Whoever protects it starts both again."""
        nonlocal silent, status, probe, mute
        faulthandler.dump_traceback_later(4 * BEAT, exit=True)
        silent = silent + 1 if session.eww.run('ping')[0] else 0
        if silent >= 4:
            print('eww has stopped answering', file=sys.stderr, flush=True)
            status = 1
            eww.kill()
            loop.quit()
        # eww answers ping from another thread: its state needs the GUI thread, which can wedge after a restart (the
        # widgets then stay blank although the feeds print). Counted here; restarted after WEDGE silent beats.
        if probe is None or probe.get('done'):
            if probe is not None:
                mute = 0 if probe.get('bytes') else mute + 1
                if mute == 1:
                    print(f'eww gave no state (GUI thread: {gui_trace(eww.pid)})', file=sys.stderr, flush=True)
            probe = state_probe(session)
        if silent == 0 and mute == WEDGE:
            # the automatic restart is off (owner, 31 Dec: it made the widgets flash every 30 s); this line says it once
            print(f'eww gave no state for {WEDGE * BEAT:g} s (GUI thread: {gui_trace(eww.pid)}): not restarting it',
                  file=sys.stderr, flush=True)
        return GLib.SOURCE_CONTINUE

    # the system's text made larger or smaller: the widgets follow
    source = Gio.SettingsSchemaSource.get_default()
    look = Gio.Settings.new('org.gnome.desktop.interface') if source and source.lookup('org.gnome.desktop.interface', True) else None
    for key in ('font-name', 'text-scaling-factor') if look else ():
        look.connect(f'changed::{key}', lambda *_: (server.refresh(), show(False)))
        look.get_value(key)         # only keys that were read are reported
    def fit_panel():
        """The top panel's size follows the narrowest screen (panel.py). A file that cannot be written is said, not fatal."""
        try:
            panel.fit(display)
        except OSError as error:
            print(f'the panel size was not changed: {error}', file=sys.stderr, flush=True)
        return GLib.SOURCE_REMOVE

    def screens_changed():
        room.look()
        return fit_panel()

    display.connect('monitor-added', came)
    for change in ('monitor-added', 'monitor-removed'):
        display.connect(change, lambda *_: GLib.idle_add(screens_changed))
    display.connect('closed', lambda *_: loop.quit())
    GLib.child_watch_add(GLib.PRIORITY_DEFAULT, eww.pid, ended)
    for number in (signal.SIGTERM, signal.SIGINT):
        GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, number, stop)
    beat()
    GLib.timeout_add(int(1000 * BEAT), beat)
    first = GLib.timeout_add(700, late)       # a compositor that never says how much room there is
    room = Room(os.path.join(session.runtime, 'room.json'), settle)
    fit_panel()
    loop.run()
    faulthandler.cancel_dump_traceback_later()
    server.close()
    if status == 0:
        eww.terminate()
    return status
