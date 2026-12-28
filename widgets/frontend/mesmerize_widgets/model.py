"""What is on the desktop and where: the catalog of widgets, the layout file, and the sums for moving and resizing.

Nothing here talks to eww or to the screen, so all of it can be tested without either.

A box is (left, top, width, height) in the pixels eww counts in, measured from the top left of the area widgets can
use (the screen less the panels). The layout file stores each widget by its nearest corner instead, so a widget on the
right stays on the right when the screen gets wider.
"""
import json
import math
import os
import re
from dataclasses import asdict, dataclass, field, replace

STEP = 32               # a new widget lands this far from one already in the middle
BUTTON, INSET = 32, 8   # a widget's buttons in edit mode (settings, remove): this large, this far in from the corner
GRIP = 14               # this close to an edge a press takes the edge; two edges at once are a corner
PULL = 10               # an edge this close to a line jumps onto it
GAP = 16                # widgets side by side leave this much between them
FONT = 16               # the size of text all other sizes in eww.scss are counted from, at a widget's normal size
SMALLEST = 14        # pixels: the smallest text in a widget at that size (0.875em in eww.scss)
ANCHORS = ('top left', 'top right', 'bottom left', 'bottom right')
RESIZE = ('both', 'width', 'height', 'none')


class Problem(Exception):
    """Something the person has to put right. The text says what, in words they can act on."""


@dataclass(frozen=True)
class Kind:
    """One sort of widget: an eww window that can be put on the desktop."""
    name: str           # the name after defwindow
    title: str          # what people read
    about: str          # one line under the title
    size: tuple         # how large a new one is
    min: tuple          # the least it can be: what its content needs when its smallest text is as large as the system's
    resize: str         # which way the corner may be dragged: both, width, height, none
    many: bool          # whether a second one may be added
    icon: str = 'preferences-desktop-symbolic'
    need: tuple = None  # what the content needs at a text size of FONT; everything is drawn in proportion to this
    each: tuple = ()            # (a setting that is a list, width per entry, entries when it is empty): that much more
    settings: tuple = ()        # what can be set: tables with "key", "title", "type", "default" (see catalog.json)

    def defaults(self):
        return {one['key']: one['default'] for one in self.settings}


@dataclass
class Widget:
    """One widget on the desktop."""
    id: str             # eww's name for this one: clock-1, clock-2
    kind: str
    screen: int         # the number eww and GTK give the screen
    anchor: str         # the corner x and y are measured from
    x: int
    y: int
    w: int
    h: int
    display: str = ''   # the screen's own name (a TV's model): the widget goes where that screen is
    settings: dict = field(default_factory=dict)        # only what differs from the kind's defaults


def glass():
    """Whether the compositor draws glass behind widgets and panes. MESMERIZE_WIDGETS_GLASS=1 or 0 says so outright; left to
    itself this goes by whether Mesmerize's glass settings are there."""
    said = os.environ.get('MESMERIZE_WIDGETS_GLASS')
    if said in ('0', '1'):
        return said == '1'
    home = os.environ.get('XDG_CONFIG_HOME') or os.path.expanduser('~/.config')
    return os.path.isdir(os.path.join(home, 'cosmic', 'net.mesmerize.Glass', 'v1'))


def scale(widget, kind):
    """How much larger than normal everything in the widget is: it fills its card, whichever way that is shaped."""
    need = kind.need or kind.size
    return min(widget.w / need[0], widget.h / need[1])


def _pair(value):
    return (isinstance(value, list) and len(value) == 2
            and all(isinstance(n, int) and not isinstance(n, bool) and n > 0 for n in value))


def _whole(value, least=0):
    return isinstance(value, int) and not isinstance(value, bool) and value >= least


class Catalog:
    """The widgets that can be added, and the desktop a new user starts with."""

    def __init__(self, kinds, start=()):
        self.kinds = kinds
        self.start = list(start)

    @classmethod
    def load(cls, path, text=1):
        """`text`: how large the system's own text is, 1 being SMALLEST. No widget may be so small that its text is smaller."""
        try:
            with open(path) as file:
                data = json.load(file)
        except ValueError as error:
            raise Problem(f'{path} is not valid JSON: {error}') from None
        return cls.from_data(data, path, text)

    @classmethod
    def from_windows(cls, names):
        """With no catalog file, every window eww knows can be added, at a guessed size."""
        return cls({name: Kind(name, name, '', (300, 200), (48, 48), 'both', True, need=(300, 200)) for name in names})

    @classmethod
    def from_data(cls, data, path, text=1):
        def wrong(what):
            return Problem(f'{path}: {what}')

        if not isinstance(data, dict) or data.get('version') != 1:
            raise wrong('"version" must be 1')
        if not isinstance(data.get('widgets'), dict):
            raise wrong('"widgets" must be a table of name: settings')
        kinds = {}
        for name, entry in data['widgets'].items():
            if not isinstance(entry, dict) or not _pair(entry.get('size')):
                raise wrong(f'{name}: "size" must be [width, height]')
            least = entry.get('min', entry['size'])
            if not _pair(least) or least[0] > entry['size'][0] or least[1] > entry['size'][1]:
                raise wrong(f'{name}: "min" must be [width, height] and no larger than "size"')
            resize = entry.get('resize', 'both')
            if resize not in RESIZE:
                raise wrong(f'{name}: "resize" must be one of {", ".join(RESIZE)}')
            each = entry.get('each', [])
            if each and (len(each) != 3 or not isinstance(each[0], str) or not _pair(each[1:])):
                raise wrong(f'{name}: "each" must be [setting, width, how many when it is empty]')
            readable = tuple(math.ceil(part * text) for part in least)
            kinds[name] = Kind(name, str(entry.get('title', name)), str(entry.get('about', '')),
                               tuple(map(max, entry['size'], readable)), readable, resize, entry.get('many', True) is not False,
                               str(entry.get('icon', Kind.icon)), tuple(least), tuple(each),
                               cls._settings(entry.get('settings', []), name, wrong))
        start = data.get('start', [])
        if not isinstance(start, list):
            raise wrong('"start" must be a list')
        for entry in start:
            if not isinstance(entry, dict) or entry.get('kind') not in kinds:
                raise wrong(f'"start" names {entry.get("kind") if isinstance(entry, dict) else entry!r}, '
                            'which is not under "widgets"')
            if (entry.get('anchor') not in ANCHORS or not _whole(entry.get('x')) or not _whole(entry.get('y'))
                    or not _whole(entry.get('screen', 0)) or not _whole(entry.get('w', 1), 1)
                    or not _whole(entry.get('h', 1), 1)):
                raise wrong(f'"start", {entry["kind"]}: needs "anchor" (one of {", ".join(ANCHORS)}) and whole '
                            'numbers for "x" and "y"')
        return cls(kinds, start)


    @staticmethod
    def _settings(entries, name, wrong):
        for one in entries:
            if not isinstance(one, dict) or not {'key', 'title', 'type', 'default'} <= one.keys():
                raise wrong(f'{name}: every setting needs "key", "title", "type" and "default"')
        return tuple(entries)


class Layout:
    """The widgets on the desktop, as the layout file has them."""

    def __init__(self, path, catalog, widgets):
        self.path, self.catalog, self.widgets = path, catalog, widgets
        self.grown = {}         # {id: (width, height) in the file} of those that had to become larger to be readable

    @classmethod
    def load(cls, path, catalog):
        """Read the file. With no file the desktop is the catalog's starting one, and nothing is written."""
        layout = cls(path, catalog, [])
        if not os.path.exists(path):
            for entry in catalog.start:
                kind = catalog.kinds[entry['kind']]
                layout.widgets.append(Widget(layout._name(kind.name), kind.name, entry.get('screen', 0),
                                             entry['anchor'], entry['x'], entry['y'], entry.get('w', kind.size[0]),
                                             entry.get('h', kind.size[1]), '', dict(entry.get('settings', {}))))
            return layout
        try:
            with open(path) as file:
                data = json.load(file)
        except ValueError as error:
            raise Problem(f'{path} is not valid JSON: {error}') from None
        if not isinstance(data, dict) or data.get('version') != 1 or not isinstance(data.get('widgets'), list):
            raise Problem(f'{path}: "version" must be 1 and "widgets" a list')
        for entry in data['widgets']:
            name = entry.get('id') if isinstance(entry, dict) else None
            if not isinstance(name, str) or not name or not isinstance(entry.get('kind'), str):
                raise Problem(f'{path}: every widget needs an "id" and a "kind", this one does not: {entry!r}')
            if any(widget.id == name for widget in layout.widgets):
                raise Problem(f'{path}: {name} is there twice')
            if entry.get('anchor') not in ANCHORS:
                raise Problem(f'{path}: {name}: "anchor" must be one of {", ".join(ANCHORS)}')
            if not (_whole(entry.get('screen')) and _whole(entry.get('x')) and _whole(entry.get('y'))
                    and _whole(entry.get('w'), 1) and _whole(entry.get('h'), 1)):
                raise Problem(f'{path}: {name}: "screen", "x" and "y" must be whole numbers from 0, "w" and "h" from 1')
            if not re.fullmatch(r'[A-Za-z0-9_-]{1,100}', name):
                raise Problem(f'{path}: "{name}" cannot be an "id": letters, digits, - and _ only')
            settings = entry.get('settings', {})
            if not isinstance(settings, dict) or not isinstance(entry.get('display', ''), str):
                raise Problem(f'{path}: {name}: "settings" must be a table and "display" a text')
            layout.widgets.append(Widget(name, entry['kind'], entry['screen'], entry['anchor'], entry['x'], entry['y'],
                                         entry['w'], entry['h'], entry.get('display', ''), settings))
            layout.hold(layout.widgets[-1])
            if (layout.widgets[-1].w, layout.widgets[-1].h) != (entry['w'], entry['h']):
                layout.grown[name] = (entry['w'], entry['h'])
        return layout

    def make_room(self, seats, sizes):
        """Widgets that had to grow for their text may now lie on others, and covered text cannot be read either: those
        go to the nearest free place. What lay on each other before is left so: somebody wanted that. `seats` says which
        screen each is on, `sizes` how large the screens are."""
        if not self.grown:
            return
        for screen, area in enumerate(sizes):
            settled = []        # (widget, its box in the file, its box now)
            here = [widget for widget in self.known() if seats.get(widget.id) == screen]
            for widget in sorted(here, key=lambda one: box_of(one, area)[1::-1]):
                size = self.grown.get(widget.id, (widget.w, widget.h))
                old = fit(box_of(replace(widget, w=size[0], h=size[1]), area), area)
                box = fit(box_of(widget, area), area)
                if any(_overlap(box, now) and not _overlap(old, before) for before, now in settled):
                    taken = [now for _before, now in settled]
                    across = [box[0], GAP, area[0] - GAP - box[2]] + [at for one in taken for at in (one[0], one[0] + one[2] + GAP, one[0] - GAP - box[2])]
                    down = [box[1], GAP, area[1] - GAP - box[3]] + [at for one in taken for at in (one[1], one[1] + one[3] + GAP, one[1] - GAP - box[3])]
                    free = [spot for x in across for y in down if (spot := (x, y, *box[2:])) == fit(spot, area)
                            and not any(_overlap(spot, one) for one in taken)]
                    if free:
                        box = min(free, key=lambda one: math.hypot(one[0] - box[0], one[1] - box[1]))
                        self.set_box(widget, box, area)
                settled.append((old, box))
        self.grown = {}

    def save(self):
        """Write the file whole or not at all: a crash half way leaves the old one."""
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        partial = f'{self.path}.{os.getpid()}.part'
        with open(partial, 'w') as file:
            json.dump({'version': 1, 'widgets': self.picture()}, file, indent=2)
            file.write('\n')
            file.flush()
            os.fsync(file.fileno())
        os.replace(partial, self.path)

    def wrap(self, height):
        """The starting desktop on a screen this high: what does not fit under the others goes beside them."""
        over, wide, top = 0, 0, min((widget.y for widget in self.widgets), default=0)
        at = top
        for widget in self.widgets:
            if at > top and at + widget.h > height:
                over, wide, at = over + wide + GAP, 0, top
            wide = max(wide, widget.w)
            widget.x, widget.y, at = widget.x + over, at, at + widget.h + GAP

    def picture(self):
        """Everything on the desktop as plain tables: for the file, and for undo."""
        return [asdict(widget) for widget in self.widgets]

    def go_back(self, picture):
        self.widgets = [Widget(**one) for one in picture]

    def kind(self, widget):
        """The widget's kind, with the room this very one needs: one more program in the shortcuts takes more."""
        kind = self.catalog.kinds[widget.kind]
        if not kind.each:
            return kind
        key, wide, usual = kind.each
        more = wide * (len(self.settings_of(widget).get(key) or ()) or usual)
        text = kind.min[1] / kind.need[1]
        return replace(kind, need=(kind.need[0] + more, kind.need[1]), min=(kind.min[0] + math.ceil(more * text), kind.min[1]),
                       size=(kind.size[0] + math.ceil(more * text), kind.size[1]))

    def hold(self, widget):
        """No smaller than its text can be read at."""
        if widget.kind in self.catalog.kinds:
            widget.w, widget.h = map(max, (widget.w, widget.h), self.kind(widget).min)

    def settings_of(self, widget):
        """Every setting of the widget, with the kind's defaults where nothing was chosen."""
        kind = self.catalog.kinds.get(widget.kind)
        return {**(kind.defaults() if kind else {}), **widget.settings}

    def set(self, widget, key, value):
        if value == self.catalog.kinds[widget.kind].defaults().get(key):
            widget.settings.pop(key, None)
        else:
            widget.settings[key] = value
        self.hold(widget)

    def seat(self, names):
        """Which screen each widget is on now, as {id: number}, for screens called `names` in the order GTK has them.
        A widget goes to the screen it knows by name; without a name, to the number. One whose screen is not there is
        left out, unless none of them has its screen (the TV was exchanged): then all go to the first."""
        seats = {}
        for widget in self.widgets:
            named = [number for number, name in enumerate(names) if name and name == widget.display]
            if named:
                seats[widget.id] = widget.screen if widget.screen in named else named[0]
            elif not widget.display and widget.screen < len(names):
                seats[widget.id] = widget.screen
        if not seats and names:
            seats = {widget.id: 0 for widget in self.widgets}
        return seats

    def _name(self, kind):
        taken, number = {widget.id for widget in self.widgets}, 1
        while f'{kind}-{number}' in taken:
            number += 1
        return f'{kind}-{number}'

    def known(self):
        """The widgets whose kind the catalog still has. The others stay in the file, unshown."""
        return [widget for widget in self.widgets if widget.kind in self.catalog.kinds]

    def get(self, name):
        for widget in self.widgets:
            if widget.id == name:
                return widget
        raise Problem(f'There is no widget called {name} on the desktop.')

    def addable(self, kind):
        return self.catalog.kinds[kind].many or all(widget.kind != kind for widget in self.widgets)

    def add(self, kind, screen, where):
        """A new widget of this kind with its top left corner at `where`."""
        if kind not in self.catalog.kinds:
            raise Problem(f'There is no widget called {kind}. The catalog has: {", ".join(self.catalog.kinds)}.')
        if not self.addable(kind):
            raise Problem(f'{self.catalog.kinds[kind].title} is already on the desktop, and there can be only one.')
        widget = Widget(self._name(kind), kind, screen, 'top left', where[0], where[1], 1, 1)
        widget.w, widget.h = self.kind(widget).size
        self.widgets.append(widget)
        return widget

    def remove(self, name):
        self.widgets.remove(self.get(name))

    def set_box(self, widget, box, area):
        """Put the widget at this box, measured from whichever corner of the area it is now nearest."""
        widget.anchor, widget.x, widget.y = corner_of(box, area)
        widget.w, widget.h = box[2], box[3]


def box_of(widget, area):
    """Where the widget is, counted from the top left of the area."""
    left = widget.x if 'left' in widget.anchor else area[0] - widget.x - widget.w
    top = widget.y if 'top' in widget.anchor else area[1] - widget.y - widget.h
    return (left, top, widget.w, widget.h)


def corner_of(box, area):
    """The corner the middle of the box is nearest to, and the box's distance from it: (anchor, x, y)."""
    left, top, width, height = box
    across = 'left' if 2 * left + width <= area[0] else 'right'
    down = 'top' if 2 * top + height <= area[1] else 'bottom'
    return (f'{down} {across}', left if across == 'left' else area[0] - left - width,
            top if down == 'top' else area[1] - top - height)


def _overlap(one, other):
    return all(one[axis] < other[axis] + other[axis + 2] and other[axis] < one[axis] + one[axis + 2] for axis in (0, 1))


def fit(box, area, kind=None):
    """The nearest box that is on the screen, no smaller than the kind's least size and no larger than the screen."""
    left, top, width, height = box
    if kind:
        width = max(kind.min[0], min(width, area[0]))
        height = max(kind.min[1], min(height, area[1]))
    return (max(0, min(left, area[0] - width)), max(0, min(top, area[1] - height)), width, height)


def _lines(others, area, axis):
    """Where an edge may jump to along one axis (0 across, 1 down): [(place, which edges)]; which is 'low' (left or
    top), 'high' (right or bottom), 'both' or 'middle'."""
    lines = [(0, 'low'), (GAP, 'low'), (area[axis], 'high'), (area[axis] - GAP, 'high'), (area[axis] / 2, 'middle')]
    for other in others:
        low, high = other[axis], other[axis] + other[axis + 2]
        lines += [(low, 'both'), (high, 'both'), ((low + high) / 2, 'middle'), (high + GAP, 'low'), (low - GAP, 'high')]
    return lines


def _nearest(edges, lines):
    """The line one of the `edges` ({'low': place, ...}) is nearest to, as (how far to move, line), or (0, None)."""
    best = (PULL + 1, None)
    for which, at in edges.items():
        for line, fits in lines:
            if (fits == which or fits == 'both' and which != 'middle') and abs(line - at) < abs(best[0]):
                best = (line - at, line)
    return best if best[1] is not None else (0, None)


def snap_move(box, others, area, kind):
    """Pull a moved box to the edges, the middle and other widgets. Gives (box, guides); a guide is (axis, place)."""
    box, guides = list(fit(box, area, kind)), []
    for axis in (0, 1):
        low, size = box[axis], box[axis + 2]
        by, line = _nearest({'low': low, 'high': low + size, 'middle': low + size / 2}, _lines(others, area, axis))
        if line is not None and 0 <= low + by and low + by + size <= area[axis]:
            box[axis] = round(low + by)
            guides.append((axis, line))
    return tuple(box), guides


def stretch(box, part, across, down, others, area, kind):
    """The box with the edges in `part` (letters of n, s, e, w) moved by this much. Gives (box, guides)."""
    box, guides = list(box), []
    for axis, by, low_edge, high_edge in ((0, across, 'w', 'e'), (1, down, 'n', 's')):
        low, high, least = box[axis], box[axis] + box[axis + 2], kind.min[axis]
        if kind.resize not in ('both', ('width', 'height')[axis]):
            continue
        if high_edge in part or low_edge in part:
            which = 'high' if high_edge in part else 'low'
            at = (high if which == 'high' else low) + by
            pulled, line = _nearest({which: at}, _lines(others, area, axis))
            wanted = round(at + pulled)
            at = min(max(wanted, low + least), area[axis]) if which == 'high' else max(min(wanted, high - least), 0)
            if line is not None and at == wanted:
                guides.append((axis, line))
            box[axis], box[axis + 2] = (low, at - low) if which == 'high' else (at, high - at)
    return tuple(box), guides


def place(kind, area, taken):
    """Where a new widget goes: the middle of the screen, or a step down and right of one that is already there."""
    width, height = kind.size
    left, top = (area[0] - width) // 2, (area[1] - height) // 2
    corners = {(box[0], box[1]) for box in taken}
    for _ in range(len(corners) + 1):
        box = fit((left, top, width, height), area, kind)
        if (box[0], box[1]) not in corners:
            break
        left, top = left + STEP, top + STEP
    return box


def button(box, which):
    """The square of one of a widget's buttons, counted from the right: 0 remove, 1 settings. (left, top, size)."""
    return box[0] + box[2] - INSET - BUTTON - which * (BUTTON + INSET), box[1] + INSET, BUTTON


def zone(box, x, y, kind):
    """What a press at this point of the box means: 'remove', 'settings', 'move', the edges it takes ('n', 'se', ...),
    or None when it misses the box."""
    left, top, width, height = box
    reach = GRIP // 2       # an edge can be taken from just outside, too
    if not (left - reach <= x < left + width + reach and top - reach <= y < top + height + reach):
        return None
    for which, name in enumerate(('remove', 'settings')):
        at_x, at_y, size = button(box, which)
        if at_x <= x < at_x + size and at_y <= y < at_y + size and (name == 'remove' or kind.settings):
            return name
    edges = ''
    if kind.resize in ('both', 'height'):
        edges += 'n' if y < top + GRIP else 's' if y >= top + height - GRIP else ''
    if kind.resize in ('both', 'width'):
        edges += 'w' if x < left + GRIP else 'e' if x >= left + width - GRIP else ''
    if len(edges) == 1 and kind.resize == 'both':       # near a corner one edge is enough: corners are rounded
        near = 2 * GRIP
        if edges in 'ns':
            edges += 'w' if x < left + near else 'e' if x >= left + width - near else ''
        else:
            edges = ('n' if y < top + near else 's' if y >= top + height - near else '') + edges
    return edges or ('move' if left <= x < left + width and top <= y < top + height else None)


def hit(boxes, x, y, kind_of):
    """Which box a press lands on. `boxes` is [(name, box)] in drawing order, so the last one is on top."""
    for name, box in reversed(boxes):
        part = zone(box, x, y, kind_of(name))
        if part:
            return name, part
    return None, None


class Drag:
    """One press-and-drag on a box. `to` gives the box for where the pointer is now, and the guide lines it is on."""

    def __init__(self, box, part, x, y):
        self.box, self.part, self.x, self.y = box, part, x, y

    def to(self, x, y, area, kind, others=()):
        across, down = round(x - self.x), round(y - self.y)
        if self.part == 'move':
            left, top, width, height = self.box
            return snap_move((left + across, top + down, width, height), others, area, kind)
        return stretch(self.box, self.part, across, down, others, area, kind)
