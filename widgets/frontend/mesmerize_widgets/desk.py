"""Putting the desktop in the state the layout describes, by asking eww.

eww opens a window at a given place, size and screen from its command line. Moving one that is open by opening it anew
makes it blink, so windows already there are moved by the small module this has GTK load into eww (native/eww-place.c).
Without that module everything still works, with the blink.
"""
import fcntl
import json
import os
import socket
import subprocess
import tempfile
import time

from .model import FONT, Problem, scale

PATIENCE = 20       # seconds one eww command may take


class Eww:
    """The eww program, with one configuration folder."""

    def __init__(self, config, program=None):
        self.config, self.program = config, program or os.environ.get('EWW', 'eww')

    def run(self, *arguments):
        """Run one eww command. Gives (exit status, what it printed).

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
        name, _kind, screen, anchor, x, y, width, height, font = one
        down, across = anchor.split()
        return self.say('box', name, screen, down[0] + across[0], x, y, width, height, font)

    def sizes(self):
        """How large the widgets really are: {name: (width, height)}. Empty when the module is not there."""
        own = f'{self.path}.{os.getpid()}'
        try:
            with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as line:
                line.bind(own)
                line.settimeout(1)
                line.sendto(b'list', self.path)
                rows = [row.split() for row in line.recv(65536).decode().splitlines()]
            return {row[0]: (int(row[1]), int(row[2])) for row in rows}
        except OSError:
            return {}
        finally:
            if os.path.exists(own):
                os.remove(own)


def sizes():
    """How large the screens are, in the order of screens()."""
    from gi.repository import Gdk
    display = Gdk.Display.get_default()
    found = [display.get_monitor(number).get_geometry() for number in range(display.get_n_monitors())] if display else []
    return [(one.width, one.height) for one in found]


def spec(widget, kind, screen, size=None):
    """What eww has to be told about one widget. Two equal specs are the same window in the same place. On a screen of
    this `size` that is too small for its place it is pulled in; the layout keeps the place for the larger one."""
    x, y = widget.x, widget.y
    if size:
        x, y = max(0, min(x, size[0] - widget.w)), max(0, min(y, size[1] - widget.h))
    return (widget.id, widget.kind, screen, widget.anchor, x, y, widget.w, widget.h,
            round(100 * FONT * scale(widget, kind)))


def arguments(wanted):
    name, kind, screen, anchor, x, y, width, height, _font = wanted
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
        wanted = [spec(widget, layout.catalog.kinds[widget.kind], seats[widget.id], large.get(seats[widget.id]))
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
