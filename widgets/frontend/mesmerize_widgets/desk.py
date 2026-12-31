"""Putting the desktop in the state the layout describes, by asking eww.

eww opens a window at a given place, size and screen from its command line. Moving one that is open by opening it anew
makes it blink, so windows already there are moved by the small module this has GTK load into eww (native/eww-place.c).
Without that module everything still works, with the blink.
"""
import fcntl
import json
import math
import os
import re
import socket
import subprocess
import tempfile
import time
from dataclasses import replace

from .model import FONT, SMALLEST, Problem, scale

PATIENCE = 20       # seconds one eww command may take


class Eww:
    """The eww program, with one configuration folder."""

    def __init__(self, config, program=None):
        self.config, self.program = config, program or os.environ.get('EWW', 'eww')
        self.ours = False       # started by this program, which starts it again itself when it ends

    def run(self, *arguments):
        """Run one eww command and see it through. Gives (exit status, what it printed).

        eww gives its daemon a tenth of a second to answer. When that is not enough (many widgets opening on a busy
        computer) `eww open` takes the daemon for dead, throws its socket away and starts a second one, whose widgets
        nobody can move. --no-daemonize keeps it from that; here it is asked again until it has answered.
        """
        if arguments[0] in ('daemon', 'ping', 'kill'):
            return self._run(*arguments)
        status, text = 1, ''
        for turn in range(6):
            status, text = self._run('--no-daemonize', *arguments)
            if not status or not re.search('to (server|daemon)', text):
                break
            time.sleep(0.1 * turn)
            if arguments[0] == 'open' and arguments[arguments.index('--id') + 1] in self.active():
                return 0, ''        # it was only late with its answer
            if turn == 2 and arguments[0] == 'open' and not self.ours and self._run('ping')[0]:
                self._run('daemon')
        return status, text

    def _run(self, *arguments):
        """Run one eww command as it is.

        The output goes to a file, not a pipe: `eww open` starts the daemon when none is running, the daemon keeps
        what it was given as output, and a pipe would then never close.
        """
        with tempfile.TemporaryFile() as output:
            try:
                status = subprocess.run([self.program, '--config', self.config, *arguments], stdin=subprocess.DEVNULL,
                                        stdout=output, stderr=output, timeout=PATIENCE).returncode
            except FileNotFoundError:
                raise Problem(f'eww is not installed: there is no program called {self.program}.') from None
            except subprocess.TimeoutExpired:
                return 124, f'eww did not answer within {PATIENCE} seconds'
            output.seek(0)
            return status, output.read().decode(errors='replace').strip()

    def active(self):
        """The windows eww has open, as {name of this one: name of the window}. Empty when eww is not running."""
        status, text = self.run('active-windows')
        pairs = (line.split(': ', 1) for line in text.splitlines() if ': ' in line) if status == 0 else ()
        return {name: window for name, window in pairs}

    def windows(self):
        """Every window the configuration defines. Only a running eww can say, so this starts it if need be."""
        if self.run('ping')[0]:
            self.run('daemon')
            end = time.monotonic() + PATIENCE
            while self.run('ping')[0] and time.monotonic() < end:
                time.sleep(0.2)
        status, text = self.run('list-windows')
        if status:
            raise Problem(f'eww could not read {self.config}:\n{text}')
        return text.split()


class Place:
    """The module inside eww. Every call gives whether it was there to hear it."""

    def __init__(self, path):
        self.path, self.count = path, 0

    def say(self, *words):
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as line:
                line.sendto(' '.join(str(word) for word in words).encode(), self.path)
            return True
        except OSError:
            return False

    def box(self, one):
        name, _kind, screen, anchor, x, y, width, height, font, *whole = one
        down, across = anchor.split()
        return self.say('box', name, screen, down[0] + across[0], x, y, width, height, font, *(whole or (0, 0)))

    def sizes(self):
        """How large the widgets really are: {name: (width, height)}. Empty when the module is not there."""
        return self._ask('list')

    def needs(self):
        """The least each widget's content can be drawn in at the text size it has now, and how many of its texts are cut
        with dots: {name: (width, height, cut)}."""
        return self._ask('need')

    def _ask(self, what):
        own = f'{self.path}.{os.getpid()}'
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as line:
                line.bind(own)
                line.settimeout(1)
                line.sendto(what.encode(), self.path)
                rows = [row.split() for row in line.recv(65536).decode().splitlines()]
            return {row[0]: tuple(map(int, row[1:])) for row in rows}
        except OSError:
            return {}
        finally:
            if os.path.exists(own):
                os.remove(own)


def text():
    """How large the system's own text is, 1 being SMALLEST pixels: the widgets' text is never smaller than that."""
    said = os.environ.get('MESMERIZE_WIDGETS_TEXT')
    if said:
        return max(0.5, min(4, float(said) / SMALLEST))
    from gi.repository import Gio
    name = 'org.gnome.desktop.interface'
    source = Gio.SettingsSchemaSource.get_default()
    if not source or not source.lookup(name, True):
        return 1
    settings = Gio.Settings.new(name)
    points = re.search(r'([\d.]+)\s*$', settings.get_string('font-name'))
    pixels = float(points[1]) * 96 / 72 * settings.get_double('text-scaling-factor') if points else SMALLEST
    return max(0.5, min(4, pixels / SMALLEST))


def runtime():
    return os.path.join(os.environ.get('XDG_RUNTIME_DIR') or f'/tmp/mesmerize-widgets-{os.getuid()}', 'mesmerize-widgets')


def sizes():
    """How much room for widgets the screens have, in the order of screens(): less the panels, as far as `watch` has seen them."""
    from gi.repository import Gdk
    try:
        with open(os.path.join(runtime(), 'room.json')) as file:
            room = {tuple(one[:3]): tuple(one[3:]) for one in json.load(file)}
    except (OSError, ValueError, TypeError):
        room = {}
    display = Gdk.Display.get_default()
    found = [display.get_monitor(number).get_geometry() for number in range(display.get_n_monitors())] if display else []
    return [room.get((number, one.width, one.height), (one.width, one.height)) for number, one in enumerate(found)]


def spec(widget, kind, screen, size=None):
    """What eww has to be told about one widget. Two equal specs are the same window in the same place. On a screen of
    this `size` that is too small for its place it is pulled in; the layout keeps the place for the larger one."""
    x, y = widget.x, widget.y
    if kind.fixed:
        widget = replace(widget, w=kind.size[0], h=kind.size[1])
    if size:
        widget = replace(widget, w=min(widget.w, size[0]), h=min(widget.h, size[1]))
        x, y = max(0, min(x, size[0] - widget.w)), max(0, min(y, size[1] - widget.h))
    size = scale(widget, kind)
    whole = tuple(math.ceil(part * size) for part in kind.need or kind.size)
    squeezed = whole if whole[0] > widget.w + 1 or whole[1] > widget.h + 1 else ()       # its content is this large, and scrolls
    return (widget.id, widget.kind, screen, widget.anchor, x, y, widget.w, widget.h, round(100 * FONT * size), *squeezed)


def arguments(wanted):
    name, kind, screen, anchor, x, y, width, height = wanted[:8]
    return ['open', kind, '--id', name, '--arg', f'id={name}', '--screen', str(screen), '--anchor', anchor,
            '--pos', f'{x}x{y}', '--size', f'{width}x{height}']


def plan(wanted, active, applied, force=False):
    """The steps that turn what is open into what is wanted: [('close', name) | ('open', spec) | ('move', spec)].

    `active` is what eww says is open, `applied` what this tool last opened and how. Only windows this tool opened
    are ever closed, so a bar or anything else from the same eww is safe.
    """
    names = {one[0] for one in wanted}
    steps = [('close', name) for name in applied if name not in names and name in active]
    for one in wanted:
        if force or one[0] not in active or active[one[0]] != one[1]:
            steps.append(('open', one))
        elif tuple(applied.get(one[0], ())) != one:
            steps.append(('move', one))
    return steps


def _remembered(path):
    try:
        with open(path) as file:
            return {name: tuple(one) for name, one in json.load(file).items()}
    except (OSError, ValueError, AttributeError, TypeError):
        return {}


def name_screens(found):
    """A name for every screen of [(model, x, y)]. Screens of one model are told apart by where they stand, left to right:
    the order they are given in is not the same every time."""
    names = []
    for one in found:
        same = sorted(other[1:] for other in found if other[0] == one[0])
        names.append(one[0] if len(same) < 2 else f'{one[0]} ({same.index(one[1:]) + 1})')
    return names


def screens():
    """The names of the screens, in GTK's order, which is the one eww counts in."""
    import gi
    gi.require_version('Gdk', '3.0')
    from gi.repository import Gdk
    display = Gdk.Display.get_default()
    if display is None:
        return ['']
    found = [display.get_monitor(number) for number in range(display.get_n_monitors())]
    return name_screens([(one.get_model() or 'Screen', one.get_geometry().x, one.get_geometry().y) for one in found])


def apply(eww, place, layout, state, names, force=False):
    """Make the desktop match the layout. Gives the problems met, as sentences; an empty list means all is as wanted.

    `state` is the file where this remembers what it opened; it lives in the session's runtime folder, so it is gone
    after a restart, as the windows are. One at a time: the service and edit mode may both want to.
    """
    known, seats = layout.known(), layout.seat(names)
    problems = [f'{widget.id} is in the layout, but the catalog has no widget called {widget.kind}; it is not shown.'
                for widget in layout.widgets if widget not in known]
    os.makedirs(os.path.dirname(state), mode=0o700, exist_ok=True)
    with open(f'{state}.lock', 'w') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        applied = _remembered(state)
        large = dict(enumerate(sizes()))
        wanted = [spec(widget, layout.kind(widget), seats[widget.id], large.get(seats[widget.id]))
                  for widget in known if widget.id in seats]
        for step, what in plan(wanted, eww.active(), applied, force):
            if step == 'close':
                eww.run('close', what)
                place.say('forget', what)
                del applied[what]
                continue
            heard = place.box(what)
            if step == 'move' and heard:
                applied[what[0]] = what
                continue
            status, text = eww.run(*arguments(what))
            if status:
                applied.pop(what[0], None)
                problems.append(f'eww could not show {what[0]}: {text}')
            else:
                applied[what[0]] = what
        here = {one[0] for one in wanted}
        applied = {name: one for name, one in applied.items() if name in here}
        partial = f'{state}.{os.getpid()}.part'
        with open(partial, 'w') as file:
            json.dump(applied, file)
        os.replace(partial, state)
    return problems
