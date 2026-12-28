"""The mesmerize-widgets command."""
import argparse
import fcntl
import json
import os
import signal
import sys

from . import desk
from .model import Catalog, Layout, Problem

ABOUT = """Desktop widgets drawn by eww: which ones are on the desktop, where, and how large.

  mesmerize-widgets edit      edit mode: drag widgets, resize them, add and remove them, change their settings
  mesmerize-widgets finish    end edit mode
  mesmerize-widgets status    "editing" or "not editing"
  mesmerize-widgets apply     show the desktop as the layout file describes it
  mesmerize-widgets watch     start eww, show them and feed them, for as long as the session lasts (its service)
  mesmerize-widgets list      what is on the desktop and what can be added

The widgets are eww windows in the folder --config names. Which of them are shown is kept in the layout file."""


# beside this program when it is run from its source
SOURCE = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), 'eww')


class Session:
    """The folders and files one run works with."""

    def __init__(self, config, layout):
        self.config = os.path.abspath(os.path.expanduser(config))
        self.layout_path = os.path.abspath(os.path.expanduser(layout))
        self.runtime = desk.runtime()
        self.state = os.path.join(self.runtime, 'applied.json')
        if not os.path.isdir(self.config):
            raise Problem(f'There is no folder {self.config}. Say where the eww widgets are with --config, or set '
                          'MESMERIZE_WIDGETS_CONFIG.')
        self.eww = desk.Eww(self.config)
        self.place = desk.Place(os.path.join(self.runtime, 'place'))

    @staticmethod
    def tool(name):
        """One of the two small native parts: beside this program when it is run from its source, else installed."""
        own = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'native', 'build')
        folder = os.environ.get('MESMERIZE_WIDGETS_NATIVE') or (own if os.path.isdir(own) else '/usr/lib/mesmerize-widgets')
        return os.path.join(folder, name)

    def catalog(self):
        path = os.path.join(self.config, 'catalog.json')
        return Catalog.load(path, desk.text()) if os.path.exists(path) else Catalog.from_windows(self.eww.windows())

    def layout(self):
        layout = Layout.load(self.layout_path, self.catalog())
        names = desk.screens()
        if not os.path.exists(self.layout_path):
            layout.wrap(next((height for _width, height in desk.sizes()), 1080))
        layout.make_room(layout.seat(names), desk.sizes())
        return layout

    def apply(self, layout, force=False, names=None):
        """Show the layout. Gives the exit status: 1 when eww could not show something, and says what."""
        problems = desk.apply(self.eww, self.place, layout, self.state, desk.screens() if names is None else names, force)
        for problem in problems:
            print(problem, file=sys.stderr)
        return 1 if problems else 0


def _apply(session, options):
    return session.apply(session.layout(), options.force)


def _list(session, options):
    layout = session.layout()
    kinds = layout.catalog.kinds
    print('On the desktop:')
    for widget in layout.widgets:
        across, down = reversed(widget.anchor.split())
        title = kinds[widget.kind].title if widget.kind in kinds else f'{widget.kind} (not in the catalog)'
        print(f'  {widget.id:<20} {title:<30} screen {widget.screen}, {widget.x} from the {across}, '
              f'{widget.y} from the {down}, {widget.w} x {widget.h}')
    print('Can be added:')
    for kind in kinds.values():
        once = '' if layout.addable(kind.name) else ' (already there, and there can be only one)'
        print(f'  {kind.name:<20} {kind.title}{": " + kind.about if kind.about else ""}{once}')
    return 0


def _add(session, options):
    layout = session.layout()
    try:
        left, top = (int(part) for part in options.at.split(','))
    except ValueError:
        raise Problem(f'--at takes two whole numbers, as in --at 40,40. Got: {options.at}') from None
    widget = layout.add(options.kind, options.screen, (max(0, left), max(0, top)))
    layout.save()
    print(widget.id)
    return session.apply(layout)


def _move(session, options):
    layout = session.layout()
    widget = layout.get(options.id)
    widget.anchor, widget.x, widget.y = 'top left', max(0, options.x), max(0, options.y)
    layout.save()
    return session.apply(layout)


def _resize(session, options):
    layout = session.layout()
    widget = layout.get(options.id)
    if widget.kind not in layout.catalog.kinds:
        raise Problem(f'{widget.id} is a {widget.kind}, which the catalog no longer has, so its sizes are not known.')
    kind = layout.kind(widget)
    if kind.resize in ('both', 'width'):
        widget.w = max(kind.min[0], options.width)
    if kind.resize in ('both', 'height'):
        widget.h = max(kind.min[1], options.height)
    layout.save()
    return session.apply(layout)


def _remove(session, options):
    layout = session.layout()
    layout.remove(options.id)
    layout.save()
    return session.apply(layout)


def _reset(session, options):
    session.layout()                    # a file that cannot be read is not thrown away unseen
    if os.path.exists(session.layout_path):
        os.remove(session.layout_path)
    return session.apply(session.layout())


def editor(session):
    """The process number of edit mode, or None. Whoever holds the lock is it; the number in the file alone is not."""
    try:
        with open(os.path.join(session.runtime, 'edit.lock')) as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_SH | fcntl.LOCK_NB)
            except OSError:
                return int(lock.read() or 0) or None
    except (OSError, ValueError):
        pass
    return None


def _finish(session, options):
    number = editor(session)
    if number:
        os.kill(number, signal.SIGTERM)
    return 0


def _status(session, options):
    print('editing' if editor(session) else 'not editing')
    return 0


def _set(session, options):
    layout = session.layout()
    widget = layout.get(options.id)
    if options.key is None:
        for key, value in layout.settings_of(widget).items():
            print(f'{key} = {json.dumps(value)}')
        return 0
    if widget.kind not in layout.catalog.kinds or options.key not in layout.catalog.kinds[widget.kind].defaults():
        raise Problem(f'{options.id} has no setting called {options.key}.')
    try:
        value = json.loads(options.value)
    except (TypeError, ValueError):
        value = {'on': True, 'off': False}.get(options.value, options.value)
    layout.set(widget, options.key, value)
    layout.save()
    return 0


def _watch(session, options):
    from . import watch
    return watch.run(session)


def _protected(session, options):
    from . import watch
    return 0 if watch.protected() else 1


def _edit(session, options):
    from . import edit
    return edit.run(session)


def remind(arguments):
    """mesmerize-widgets remind add | list | remove: reminders for the desktop calendar. No widgets need to run for it."""
    from . import reminders
    parser = argparse.ArgumentParser(prog='mesmerize-widgets remind', description='Reminders on the desktop calendar.')
    actions = parser.add_subparsers(dest='action', required=True, metavar='ACTION')
    add = actions.add_parser('add', help='a reminder for a day, e.g. add 2027-01-15 "text" --time 09:30')
    add.add_argument('date', help='the day, YYYY-MM-DD')
    add.add_argument('text', help='what to remember')
    add.add_argument('--time', default=None, metavar='HH:MM', help='optional: a notification at this time (24 hours)')
    actions.add_parser('list', help='all reminders')
    remove = actions.add_parser('remove', help='remove one by its id (see list)')
    remove.add_argument('id')
    options = parser.parse_args(arguments)
    try:
        if options.action == 'add':
            print('added ' + reminders.describe(reminders.add(options.date, options.text, options.time)))
        elif options.action == 'list':
            entries = sorted((entry for entry in reminders.load() if isinstance(entry, dict)),
                             key=lambda entry: (str(entry.get('date', '')), str(entry.get('time', ''))))
            for entry in entries:
                print(reminders.describe(entry))
            if not entries:
                print('no reminders')
        else:
            print('removed ' + reminders.describe(reminders.remove(options.id)))
    except reminders.Problem as problem:
        print(problem, file=sys.stderr)
        return 2
    return 0


def main(arguments=None):
    arguments = sys.argv[1:] if arguments is None else list(arguments)
    if arguments[:1] == ['remind']:
        return remind(arguments[1:])
    home = os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config')
    parser = argparse.ArgumentParser(prog='mesmerize-widgets', description=ABOUT,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--config', metavar='FOLDER',
                        default=os.environ.get('MESMERIZE_WIDGETS_CONFIG')
                        or (SOURCE if os.path.isdir(SOURCE) else '/usr/share/mesmerize/widgets'),
                        help='the eww configuration with the widgets (default: %(default)s)')
    parser.add_argument('--layout', metavar='FILE',
                        default=os.environ.get('MESMERIZE_WIDGETS_LAYOUT')
                        or os.path.join(home, 'mesmerize', 'widgets.json'),
                        help='the layout file (default: %(default)s)')
    commands = parser.add_subparsers(dest='command', required=True, metavar='COMMAND')
    commands.add_parser('edit', help='edit mode').set_defaults(run=_edit)
    commands.add_parser('finish', help='end edit mode').set_defaults(run=_finish)
    commands.add_parser('status', help='whether edit mode is on').set_defaults(run=_status)
    change = commands.add_parser('set', help="a widget's settings: shows them, or changes one")
    change.add_argument('id')
    change.add_argument('key', nargs='?')
    change.add_argument('value', nargs='?')
    change.set_defaults(run=_set)
    apply = commands.add_parser('apply', help='show the desktop as the layout describes it')
    apply.add_argument('--force', action='store_true', help='open every widget again, also those that seem to be there')
    apply.set_defaults(run=_apply)
    commands.add_parser('watch', help='apply, and apply again whenever a screen appears').set_defaults(run=_watch)
    commands.add_parser('protected', help="exit status 0 when Mesmerize's process protection looks after `watch`").set_defaults(run=_protected)
    commands.add_parser('list', help='what is on the desktop and what can be added').set_defaults(run=_list)
    add = commands.add_parser('add', help='put one more widget on the desktop; prints its name')
    add.add_argument('kind')
    add.add_argument('--screen', type=int, default=0, help='the number of the screen (default: 0)')
    add.add_argument('--at', default='40,40', metavar='X,Y', help='where its top left corner goes (default: 40,40)')
    add.set_defaults(run=_add)
    move = commands.add_parser('move', help='move a widget: its top left corner to X Y')
    move.add_argument('id')
    move.add_argument('x', type=int)
    move.add_argument('y', type=int)
    move.set_defaults(run=_move)
    resize = commands.add_parser('resize', help='give a widget a new width and height')
    resize.add_argument('id')
    resize.add_argument('width', type=int)
    resize.add_argument('height', type=int)
    resize.set_defaults(run=_resize)
    remove = commands.add_parser('remove', help='take a widget off the desktop')
    remove.add_argument('id')
    remove.set_defaults(run=_remove)
    commands.add_parser('reset', help='back to the desktop the catalog starts with').set_defaults(run=_reset)
    options = parser.parse_args(arguments)
    try:
        return options.run(Session(options.config, options.layout), options)
    except Problem as problem:
        print(problem, file=sys.stderr)
        return 2
