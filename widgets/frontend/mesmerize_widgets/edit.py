"""Edit mode: every widget gets a frame. Drag it to move it, drag an edge or corner to resize it; its gear opens its
settings, its cross takes it off. A bar at the bottom offers Add widgets, Undo and Done, and so does a right click.

One clear sheet per screen goes over everything; the frames are drawn on it and it gets the pointer. The widgets under it
come up above the windows meanwhile, and follow the pointer themselves: the module inside eww moves them (desk.Place).

The sheet covers the area widgets can use (the screen less the panels), which is also what eww counts from, so a point
on the sheet and a place in the layout are the same numbers.

The panes (bar, list, settings, menu) are surfaces of their own, named `mesmer-glass`: Mesmerize's compositor draws its
glass behind surfaces of that name. Where there is no such compositor they paint a dark fill themselves.
"""
import copy
import fcntl
import json
import math
import os
import re
import signal
import socket
import sys
import threading
import urllib.parse
import urllib.request
import zoneinfo

import cairo
import gi

gi.require_version('Gtk', '3.0')
gi.require_version('Gdk', '3.0')
gi.require_version('GtkLayerShell', '0.1')
gi.require_version('Pango', '1.0')
gi.require_version('PangoCairo', '1.0')
from gi.repository import Gdk, Gio, GLib, Gtk, GtkLayerShell as Layer, Pango, PangoCairo  # noqa: E402

from . import desk, model  # noqa: E402
from .model import Problem  # noqa: E402

SHEET = 'mesmerize-widgets-edit'    # the sheet's name to the compositor: anything but a name that gets glass
PANE = 'mesmer-glass'               # the panes' name: Mesmerize's compositor puts glass behind it
RADIUS = 24                         # the corner radius of that glass, and so of frames and panes
DIM = 0.25                          # how much darker the desktop gets
BAR_BOTTOM = 24                     # the bar's distance from the bottom
GAP = 8
MOST_PROGRAMS = 8                   # in one Shortcuts widget
CURSORS = {'move': 'grab', 'remove': 'pointer', 'settings': 'pointer', None: 'default',
           **{edges: f'{edges}-resize' for edges in ('n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw')}}

STYLE = b"""
window.sheet, window.holder { background: none; }
.pane, .pane * { all: unset; }
.pane { border-radius: 24px; border: 1px solid rgba(255, 255, 255, 0.25); color: white; font-size: 14px; }
.pane.solid { background-color: rgba(28, 28, 32, 0.94); }
.pane { padding: 15px; }
.pane.bar { padding: 11px; }
.pane.menu { padding: 7px; border-radius: 24px; }
.pane label { text-shadow: 0 1px 3px rgba(0, 0, 0, 0.55); }
.pane button { background-color: rgba(255, 255, 255, 0.10); border-radius: 14px; padding: 0 18px; font-weight: 600; }
.pane button:hover { background-color: rgba(255, 255, 255, 0.22); }
.pane button:disabled { color: rgba(255, 255, 255, 0.45); background-color: rgba(255, 255, 255, 0.04); }
.pane button.main { background-color: rgba(255, 255, 255, 0.38); }
.pane button.main:hover { background-color: rgba(255, 255, 255, 0.5); }
.pane button.row { padding: 8px 12px; }
.pane.menu button { background-color: transparent; padding: 9px 16px; font-weight: 400; }
.pane.menu button:hover { background-color: rgba(255, 255, 255, 0.2); }
.pane .heading { font-weight: 700; font-size: 16px; }
.pane .title { font-weight: 700; }
.pane .about { font-size: 14px; font-weight: 400; color: rgba(255, 255, 255, 0.8); }
.pane button:disabled .about { color: rgba(255, 255, 255, 0.45); }
.pane button.choice { padding: 6px 12px; border-radius: 10px; font-weight: 400; }
.pane button.choice.on { background-color: rgba(255, 255, 255, 0.38); font-weight: 600; }
.pane switch { min-width: 46px; min-height: 26px; border-radius: 13px; background-color: rgba(255, 255, 255, 0.18); }
.pane switch:checked { background-color: rgba(255, 255, 255, 0.55); }
.pane switch slider { min-width: 20px; min-height: 20px; margin: 3px; border-radius: 10px; background-color: white; }
.pane switch image { -gtk-icon-transform: scale(0); }
.pane entry, .pane .paper { background-color: rgba(0, 0, 0, 0.28); border-radius: 10px; padding: 8px 12px; caret-color: white; }
.pane entry image.left { margin-right: 10px; }
.pane entry:focus, .pane .paper:focus { background-color: rgba(0, 0, 0, 0.42); }
.pane textview text { color: white; caret-color: white; }
.pane selection { background-color: rgba(255, 255, 255, 0.35); }
tooltip label { font-size: 18px; }
.pane scrollbar slider { min-width: 6px; min-height: 40px; border-radius: 3px; background-color: rgba(255, 255, 255, 0.35); }
"""



def rounded(context, left, top, width, height, radius):
    radius = min(radius, width / 2, height / 2)
    context.new_sub_path()
    context.arc(left + width - radius, top + radius, radius, -math.pi / 2, 0)
    context.arc(left + width - radius, top + height - radius, radius, 0, math.pi / 2)
    context.arc(left + radius, top + height - radius, radius, math.pi / 2, math.pi)
    context.arc(left + radius, top + radius, radius, math.pi, 3 * math.pi / 2)
    context.close_path()


def box(vertical=True, spacing=GAP, **more):
    return Gtk.Box(orientation=Gtk.Orientation.VERTICAL if vertical else Gtk.Orientation.HORIZONTAL, spacing=spacing, **more)


PLAIN_WORDS = {'app', 'editor', 'viewer', 'the', 'for', 'and', 'desktop', 'gnome', 'kde', 'x', 'program', 'tool'}


def program_icon(info):
    """A program's own icon. Without one: the icon of the file type it opens (its MimeType), else an installed icon
    named after the program's own words (XDvi: its id and "DVI Viewer" give dvi, so application-x-dvi), else a plain one."""
    icon = info.get_icon()
    if icon is not None:
        return icon
    for kind in info.get_supported_types() or []:
        return Gio.content_type_get_icon(kind)
    theme = Gtk.IconTheme.get_default()
    words = re.findall(r'[a-z0-9]+', ' '.join([info.get_id() or '', getattr(info, 'get_generic_name', lambda: '')() or '',
                                              info.get_display_name() or '']).lower())
    for word in dict.fromkeys(words):
        if len(word) < 3 or word in PLAIN_WORDS:
            continue
        for candidate in (f'application-x-{word}', f'text-x-{word}', f'application-{word}', word):
            if theme and theme.has_icon(candidate):
                return Gio.ThemedIcon.new(candidate)
    return Gio.ThemedIcon.new('application-x-executable')


def icon_of(value):
    """The icon of a picker row: a GIO icon as it is, a file path, or a theme name. No icon at all gets a plain one
    (many programs have none, and the picker used to fail on them)."""
    if isinstance(value, Gio.Icon):
        return value
    name = value or ''
    if name.startswith('/'):
        return Gio.FileIcon.new(Gio.File.new_for_path(name))
    return Gio.ThemedIcon.new(name or 'application-x-executable')


def text(words, style='', **more):
    label = Gtk.Label(label=words, xalign=0, **more)
    label.set_ellipsize(Pango.EllipsizeMode.END)
    if style:
        label.get_style_context().add_class(style)
    return label


def button(content, pressed, *styles, height=44):
    one = Gtk.Button(label=content) if isinstance(content, str) else Gtk.Button()
    if not isinstance(content, str):
        one.add(content)
    one.set_size_request(-1, height)
    one.set_can_focus(False)
    for style in styles:
        one.get_style_context().add_class(style)
    one.connect('clicked', lambda *_: pressed())
    return one


def clear(container):
    for child in container.get_children():
        child.destroy()


class Finder:
    """An entry with a list of what matches under it: a city, a time zone, a program, a folder."""

    def __init__(self, hint, find, chosen, web=False, ready=False):
        self.find, self.chosen, self.web, self.due, self.asked = find, chosen, web, None, 0
        self.widget, self.rows = box(), box(spacing=4)
        self.entry = Gtk.Entry(placeholder_text=hint)
        self.entry.connect('changed', lambda *_: self.later())
        self.entry.connect('activate', lambda *_: self.look())
        self.widget.pack_start(self.entry, False, False, 0)
        self.widget.pack_start(self.rows, False, False, 0)
        self.entry.connect('destroy', lambda *_: self.stop())
        if ready:
            self.look()

    def stop(self):
        if self.due:
            GLib.source_remove(self.due)
            self.due = None
        self.asked += 1

    def later(self):
        if self.due:
            GLib.source_remove(self.due)
        self.due = GLib.timeout_add(400 if self.web else 80, self.look)

    def look(self):
        if self.due:
            GLib.source_remove(self.due)
            self.due = None
        words, self.asked = self.entry.get_text().strip(), self.asked + 1
        if not self.web:
            self.show(self.find(words))
        elif len(words) >= 2:
            def ask(number=self.asked):
                found = self.find(words)
                GLib.idle_add(lambda: (self.show(found) if number == self.asked else None, GLib.SOURCE_REMOVE)[1])
            threading.Thread(target=ask, daemon=True).start()
        else:
            self.show([])
        return GLib.SOURCE_REMOVE

    def show(self, found):
        """`found` is [(words, value)], or a sentence saying why there is nothing."""
        clear(self.rows)
        if isinstance(found, str):
            self.rows.pack_start(text(found, 'about'), False, False, 0)
        else:
            for words, value in found[:6]:
                self.rows.pack_start(button(text(words), lambda value=value: self.chosen(value), 'choice', height=34), False, False, 0)
        self.rows.show_all()


def find_place(words):
    """Towns of that name, from the same service as the weather. Only what was typed is sent."""
    address = os.environ.get('MESMERIZE_PLACES_URL', 'https://geocoding-api.open-meteo.com/v1/search')
    try:
        request = urllib.request.Request(address + '?' + urllib.parse.urlencode({'name': words, 'count': 6}), headers={'User-Agent': 'mesmerize-widgets'})
        with urllib.request.urlopen(request, timeout=10) as answer:
            found = json.load(answer).get('results') or []
        return [(', '.join(filter(None, (one['name'], one.get('admin1'), one.get('country')))),
                 {'name': one['name'], 'lat': one['latitude'], 'lon': one['longitude']}) for one in found] or 'Nothing of that name.'
    except (OSError, ValueError, KeyError, TypeError):
        return 'The place search does not answer. Is the computer online?'


def find_zone(words):
    words = words.lower().replace(' ', '_')
    here = [('Here', '')]
    if not words:
        return here
    zones = [zone for zone in sorted(zoneinfo.available_timezones()) if '/' in zone and not zone.startswith(('Etc/', 'posix', 'right', 'SystemV'))]
    found = [zone for zone in zones if words in zone.lower()]
    found.sort(key=lambda zone: not zone.lower().rsplit('/', 1)[-1].startswith(words))
    return [(zone.rsplit('/', 1)[-1].replace('_', ' ') + '  ·  ' + zone.split('/')[0], zone) for zone in found] or 'No city of that name; try a larger one near it.'


def find_folder(words):
    """Folders under the pictures folder, or below what was typed when that is a path."""
    pictures = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_PICTURES) or os.path.expanduser('~/Pictures')
    if words.startswith(('/', '~')):
        path = os.path.expanduser(words)
        base, part = (path, '') if os.path.isdir(path) else os.path.split(path)
    else:
        base, part = pictures, words
    try:
        inside = sorted(one for one in os.listdir(base) if part.lower() in one.lower() and not one.startswith('.') and os.path.isdir(os.path.join(base, one)))
    except OSError:
        inside = []
    found = ([base] if not part and os.path.isdir(base) else []) + [os.path.join(base, one) for one in inside]
    if not words:
        found.append('/usr/share/backgrounds')
    home = os.path.expanduser('~')
    return [(path.replace(home, '~', 1) if path.startswith(home + '/') else path, path) for path in found] or 'No such folder.'


class Screen:
    """Edit mode on one screen: its sheet, its bar and, while open, one pane."""

    def __init__(self, editor, number, monitor):
        self.editor, self.number, self.monitor = editor, number, monitor
        self.pressed = self.hover = self.open = None

        self.sheet = Gtk.Window()
        Layer.init_for_window(self.sheet)
        Layer.set_namespace(self.sheet, SHEET)
        Layer.set_monitor(self.sheet, monitor)
        Layer.set_layer(self.sheet, Layer.Layer.OVERLAY)
        for edge in (Layer.Edge.TOP, Layer.Edge.BOTTOM, Layer.Edge.LEFT, Layer.Edge.RIGHT):
            Layer.set_anchor(self.sheet, edge, True)
        Layer.set_keyboard_mode(self.sheet, Layer.KeyboardMode.EXCLUSIVE)
        self.sheet.get_style_context().add_class('sheet')
        self.sheet.set_app_paintable(True)
        self.sheet.set_visual(self.sheet.get_screen().get_rgba_visual())
        self.sheet.connect('key-press-event', self.on_key)
        self.canvas = Gtk.DrawingArea()
        self.canvas.add_events(Gdk.EventMask.BUTTON_PRESS_MASK | Gdk.EventMask.BUTTON_RELEASE_MASK
                               | Gdk.EventMask.POINTER_MOTION_MASK | Gdk.EventMask.LEAVE_NOTIFY_MASK)
        self.canvas.connect('draw', self.on_draw)
        self.canvas.connect('button-press-event', self.on_press)
        self.canvas.connect('button-release-event', self.on_release)
        self.canvas.connect('motion-notify-event', self.on_motion)
        self.canvas.connect('leave-notify-event', self.on_leave)
        self.canvas.drag_dest_set(Gtk.DestDefaults.ALL, [Gtk.TargetEntry.new('text/uri-list', 0, 0)], Gdk.DragAction.COPY)
        self.canvas.connect('drag-motion', self.on_drag_files)
        self.canvas.connect('drag-data-received', self.on_drop_files)
        self.sheet.add(self.canvas)
        self.sheet.show_all()

        self.undo = button('Undo', editor.undo)
        buttons = box(False, homogeneous=True)
        for one in (button('Add widgets', self.toggle_gallery), self.undo, button('Done', editor.leave, 'main')):
            one.set_size_request(140, 44)
            buttons.pack_start(one, True, True, 0)
        self.bar = self.pane(buttons, 'bar')
        Layer.set_anchor(self.bar, Layer.Edge.BOTTOM, True)
        Layer.set_margin(self.bar, Layer.Edge.BOTTOM, BAR_BOTTOM)
        self.bar.show_all()

    def pane(self, content, name, keyboard=False):
        """A glass pane: a surface of its own, above the sheet."""
        window = Gtk.Window()
        Layer.init_for_window(window)
        Layer.set_namespace(window, PANE)
        Layer.set_monitor(window, self.monitor)
        Layer.set_layer(window, Layer.Layer.OVERLAY)
        Layer.set_keyboard_mode(window, Layer.KeyboardMode.EXCLUSIVE if keyboard else Layer.KeyboardMode.NONE)
        if keyboard:
            window.connect('key-press-event', self.on_pane_key)
        window.get_style_context().add_class('holder')
        window.set_app_paintable(True)
        window.set_visual(window.get_screen().get_rgba_visual())
        holder = Gtk.Box()
        for style in ('pane', name) + (() if self.editor.glass else ('solid',)):
            holder.get_style_context().add_class(style)
        holder.pack_start(content, True, True, 0)
        window.add(holder)
        return window

    def show(self, pane, name):
        self.close()
        self.open = pane, name
        pane.show_all()

    def close(self):
        if self.open:
            pane, name = self.open
            self.open = None
            if name == 'settings':
                self.editor.settled()
            pane.destroy()

    # what is on this screen
    def area(self):
        return self.canvas.get_allocated_width(), self.canvas.get_allocated_height()

    def boxes(self):
        """[(name, box)] in drawing order; the widget being dragged is where the drag has it."""
        area, held, seats = self.area(), self.editor.held, self.editor.seats()
        return [(widget.id, held.box if held and held.name == widget.id else model.box_of(widget, area))
                for widget in self.editor.layout.known()
                if (held.screen if held and held.name == widget.id else seats.get(widget.id)) == self.number]

    def at(self, x, y):
        return model.hit(self.boxes(), x, y, self.editor.kind)

    # the panes
    def toggle_gallery(self):
        if self.open and self.open[1] == 'gallery':
            self.close()
        else:
            self.gallery()

    def gallery(self):
        wide, room = round(300 * self.editor.text), self.area()[0] - 100
        beside = 2 if 2 * wide <= room else 1
        layout, rows = self.editor.layout, Gtk.FlowBox(homogeneous=True, column_spacing=GAP, row_spacing=GAP, min_children_per_line=beside,
                                                       max_children_per_line=beside, selection_mode=Gtk.SelectionMode.NONE)
        for kind in layout.catalog.kinds.values():
            free, row = layout.addable(kind.name), box(False, 14)
            row.pack_start(Gtk.Image(gicon=Gio.ThemedIcon.new(kind.icon), pixel_size=26), False, False, 2)
            words = box(spacing=2, valign=Gtk.Align.CENTER)
            words.pack_start(text(kind.title, 'title'), False, False, 0)
            about = text(kind.about if free else 'Already on the desktop', 'about', max_width_chars=30)
            words.pack_start(about, False, False, 0)
            row.pack_start(words, True, True, 0)
            one = button(row, lambda name=kind.name: self.add(name), 'row', height=60)
            one.set_tooltip_text(kind.about)
            one.set_size_request(min(wide, room), 60)
            one.set_sensitive(free)
            rows.add(one)
            one.get_parent().set_can_focus(False)
        page = box(spacing=12)
        page.pack_start(text('Add a widget', 'heading'), False, False, 4)
        page.pack_start(self.scroll(rows), True, True, 0)
        page.pack_start(button('Close', self.close), False, False, 0)
        self.show(self.pane(page, 'gallery'), 'gallery')

    def scroll(self, content):
        """As tall as its content while the screen has room for it."""
        view = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER, propagate_natural_width=True)
        most = max(200, int(self.area()[1] * 0.68))
        view.add(content)

        def fit(*_):            # a layer surface gets its least size, so the least has to be what the content wants
            wanted = min(most, content.get_preferred_height()[1])
            if view.get_min_content_height() != wanted:
                view.set_min_content_height(wanted)
                top = view.get_toplevel()
                if isinstance(top, Gtk.Window):
                    top.resize(1, 1)
            return GLib.SOURCE_REMOVE
        content.connect('size-allocate', lambda *_: GLib.idle_add(fit))
        view.connect('realize', fit)
        return view

    def add(self, name):
        layout, area = self.editor.layout, self.area()
        self.editor.before()
        spot = model.place(layout.catalog.kinds[name], area, [one for _, one in self.boxes()])
        widget = layout.add(name, self.number, (spot[0], spot[1]))
        layout.set_box(widget, spot, area)
        widget.display = self.editor.names[self.number]
        self.close()
        self.editor.changed()

    def menu(self, x, y, name):
        """The right click's menu."""
        rows = box(spacing=2)
        if name and self.editor.kind(name).settings:
            rows.pack_start(button(text('Settings…'), lambda: self.settings(name), height=36), False, False, 0)
        if name:
            rows.pack_start(button(text('Remove'), lambda: self.remove(name), height=36), False, False, 0)
        for words, what in (('Add widgets…', self.gallery), ('Undo', self.editor.undo), ('Finish editing', self.editor.leave)):
            one = button(text(words), lambda what=what: (self.close(), what()), height=36)
            one.set_sensitive(what != self.editor.undo or bool(self.editor.past))
            rows.pack_start(one, False, False, 0)
        for one in rows.get_children():
            one.get_child().set_ellipsize(Pango.EllipsizeMode.NONE)
        pane = self.pane(rows, 'menu')
        area = self.area()
        for edge, at, room in ((Layer.Edge.LEFT, x, area[0] - 200), (Layer.Edge.TOP, y, area[1] - 60 - 38 * len(rows.get_children()))):
            Layer.set_anchor(pane, edge, True)
            Layer.set_margin(pane, edge, int(max(0, min(at, room))))
        self.show(pane, 'menu')

    def settings(self, name):
        editor = self.editor
        widget, kind = editor.layout.get(name), editor.kind(name)
        page, now = box(spacing=12), editor.layout.settings_of(widget)
        page.set_size_request(min(round(380 * self.editor.text), self.area()[0] - 60), -1)
        page.pack_start(text(kind.title, 'heading'), False, False, 4)
        rows = box(spacing=12)

        def choose(key, value):
            editor.setting(widget, key, value)
        for one in kind.settings:
            key, kind_of = one['key'], one['type']
            if kind_of == 'switch':
                row, switch = box(False), Gtk.Switch(active=bool(now[key]), valign=Gtk.Align.CENTER, can_focus=False)
                switch.connect('notify::active', lambda switch, _what, key=key: choose(key, switch.get_active()))
                row.pack_start(text(one['title']), True, True, 0)
                row.pack_end(switch, False, False, 0)
                rows.pack_start(row, False, False, 0)
            elif kind_of == 'choice':
                self.choice(rows, one['title'], one['options'], now[key], lambda value, key=key: choose(key, value))
            elif kind_of == 'text':
                buffer = Gtk.TextBuffer(text=now[key])
                paper = Gtk.TextView(buffer=buffer, wrap_mode=Gtk.WrapMode.WORD_CHAR, accepts_tab=False)
                holder = Gtk.Box()
                holder.get_style_context().add_class('paper')
                holder.pack_start(paper, True, True, 0)
                holder.set_size_request(-1, 150)
                buffer.connect('changed', lambda buffer, key=key: choose(key, buffer.get_text(*buffer.get_bounds(), False)[:4000]))
                rows.pack_start(holder, False, False, 0)
                paper.grab_focus()
            elif kind_of == 'outputs':
                self.outputs(rows, one['title'], now[key], lambda value, key=key: choose(key, value))
            elif kind_of == 'apps':
                self.applications(rows, one['title'], now[key], lambda value, key=key: choose(key, value),
                                  crates=kind.name == 'crates', hidden=now.get('hidden') or (),
                                  hide=lambda value: choose('hidden', value))
            else:
                self.lookup(rows, one, now[key], lambda value, key=key: choose(key, value))
        if kind.name == 'crates':
            tip = text('In the Super menu, middle click a program: it starts in a box and shows up here. The first time you are asked whether '
                       'it may. A new box has no Internet; right click the program in the menu, or use its switch here, to turn it on.', 'about')
            tip.set_ellipsize(Pango.EllipsizeMode.NONE)
            tip.set_line_wrap(True)
            tip.set_max_width_chars(30)
            rows.pack_start(tip, False, False, 0)

            def open_crates(*_):
                from .feeds import launch
                launch('crate-app')                              # the same window as the Settings button on the widget
            rows.pack_start(button('Open Crate Yard: each app\'s switches, limits and folders', open_crates, 'choice', height=36),
                            False, False, 0)
        if len(editor.screens) > 1:
            def go(number):
                editor.move_to(widget, number)
                self.close()
            self.choice(rows, 'Screen', [[number, name or f'Screen {number + 1}'] for number, name in enumerate(editor.names)], self.number, go)
        page.pack_start(self.scroll(rows), True, True, 0)
        page.pack_start(button('Done', self.close, 'main'), False, False, 0)
        editor.before()
        pane = self.pane(page, 'settings', keyboard=True)

        def beside(*_):         # next to the widget, so that one sees what a setting does
            left, top, width, _height = dict(self.boxes()).get(name, (0, 0, 0, 0))
            area, wide, high = self.area(), pane.get_allocated_width(), pane.get_allocated_height()
            x = left + width + 16 if left + width + 16 + wide <= area[0] else left - 16 - wide
            if x < 0:           # no room on either side
                x = (area[0] - wide) // 2
            for edge, at in ((Layer.Edge.LEFT, x), (Layer.Edge.TOP, max(16, min(top, area[1] - high - 100)))):
                Layer.set_anchor(pane, edge, True)
                if Layer.get_margin(pane, edge) != at:
                    Layer.set_margin(pane, edge, at)
        pane.connect('size-allocate', beside)
        self.show(pane, 'settings')

    def choice(self, rows, title, options, now, chosen):
        rows.pack_start(text(title), False, False, 0)
        line, buttons = box(False, 4), []

        def press(which, value):
            for one in buttons:
                (one.get_style_context().add_class if one is which else one.get_style_context().remove_class)('on')
            chosen(value)
        for value, words in options:
            one = Gtk.Button(label=words, can_focus=False)
            one.set_size_request(-1, 34)
            one.get_style_context().add_class('choice')
            if value == now:
                one.get_style_context().add_class('on')
            one.connect('clicked', lambda one, value=value: press(one, value))
            buttons.append(one)
            line.pack_start(one, True, True, 0)
        rows.pack_start(line, False, False, 0)

    def lookup(self, rows, one, now, chosen):
        find, hint = {'place': (find_place, 'Type a town'), 'zone': (find_zone, 'Type a large city'),
                      'folder': (find_folder, 'Type a folder or pick one')}[one['type']]
        said = text('')

        def say(value):
            if one['type'] == 'place':
                words = value['name'] if value else "The desktop's own place"
            elif one['type'] == 'zone':
                words = value.rsplit('/', 1)[-1].replace('_', ' ') if value else 'Here'
            else:
                words = value.replace(os.path.expanduser('~'), '~', 1) if value else '/usr/share/backgrounds'
            said.set_text(f'{one["title"]}: {words}')

        def pick(value):
            say(value)
            chosen(value)
            finder.entry.set_text('')
        say(now)
        finder = Finder(hint, find, pick, web=one['type'] == 'place', ready=one['type'] == 'folder')
        words = box(spacing=2)
        words.pack_start(said, False, False, 0)
        words.pack_start(text(hint + ' to change it.', 'about'), False, False, 0)
        rows.pack_start(words, False, False, 0)
        rows.pack_start(finder.widget, False, False, 0)

    def outputs(self, rows, title, now, chosen):
        """A label of one's own for each sound output. Only the widget shows it; the system's name stays."""
        from .controls import outputs
        labels = dict(now) if isinstance(now, dict) else {}
        there = outputs()
        rows.pack_start(text(title), False, False, 0)
        rows.pack_start(text('Only shown in this widget.', 'about'), False, False, 0)

        def typed(entry, fixed):
            words = entry.get_text().strip()
            if words:
                labels[fixed] = words
            else:
                labels.pop(fixed, None)
            chosen(dict(labels))
        for fixed, name in {**{fixed: f'{fixed} (not connected)' for fixed in labels if fixed not in there}, **there}.items():
            line, own = box(spacing=4), labels.get(fixed)
            about = text(name, 'about', max_width_chars=30)
            about.set_tooltip_text(name)
            entry = Gtk.Entry(text=own if isinstance(own, str) else '', placeholder_text='Its own name', max_length=60)
            entry.connect('changed', typed, fixed)
            line.pack_start(about, False, False, 0)
            line.pack_start(entry, False, False, 0)
            rows.pack_start(line, False, False, 0)

    def applications(self, rows, title, now, chosen, crates=False, hidden=(), hide=None):
        """The programs in the widget, and under them every program there is: a click adds it, typing makes the list shorter.
        For crates, the apps of the crate app window instead."""
        from .feeds import application, usual_applications, crate_apps, crate_add
        if crates:
            # The boxed apps first, then every installed program that is not boxed yet; a program is put in the box on click.
            boxed = crate_apps()
            everyone = [one['name'] for one in boxed]
            off = set(hidden or ())
            # Shown: the chosen ones, plus every crate app not taken off the widget (a new app shows at once)
            picked = [name for name in everyone if name not in off] if now is None else \
                list(now) + [name for name in everyone if name not in now and name not in off]
            labels = {one['name']: one['label'] for one in boxed}
            boxed_labels = {one['label'].lower() for one in boxed}
            everything = [(one['label'], one['name'], one['icon']) for one in sorted(boxed, key=lambda one: one['label'].lower())]
            for info in sorted(Gio.AppInfo.get_all(), key=lambda one: one.get_display_name().lower()):
                path = info.get_filename() if hasattr(info, 'get_filename') else None
                if info.should_show() and path and info.get_display_name().lower() not in boxed_labels:
                    everything.append((info.get_display_name(), path, program_icon(info)))
            icons = {name: icon_of(icon) for _title, name, icon in everything}
        else:
            picked = usual_applications() if now is None else list(now)
            everything = [(one.get_display_name(), one.get_id(), program_icon(one))
                          for one in sorted(Gio.AppInfo.get_all(), key=lambda one: one.get_display_name().lower()) if one.should_show() and one.get_id()]
            icons = {name: icon for _title, name, icon in everything}
        line, found = box(spacing=4), box(spacing=4)
        search = Gtk.Entry(placeholder_text='Type to search', primary_icon_name='system-search-symbolic')
        note = text('', 'about')
        size = round(24 * self.editor.text)

        def row(words, name):
            inside, icon = box(False, 10), icons.get(name) or Gio.ThemedIcon.new('application-x-executable')
            image = Gtk.Image.new_from_gicon(icon, Gtk.IconSize.BUTTON)
            image.set_pixel_size(size)
            inside.pack_start(image, False, False, 0)
            inside.pack_start(text(words), True, True, 0)
            return inside

        def matching():
            words = search.get_text().strip().lower()
            free = [one for one in everything if one[1] not in picked and words in one[0].lower()]
            return sorted(free, key=lambda one: not one[0].lower().startswith(words)) if words else free

        def show():
            clear(line)
            for name in picked:
                about = {'name': labels[name]} if crates and name in labels else (None if crates else application(name))
                if about:
                    inside = row(about['name'], name)
                    inside.pack_end(button('Remove', lambda name=name: change(name, False), 'choice', height=30), False, False, 0)
                    line.pack_start(inside, False, False, 0)
            if not picked:
                line.pack_start(text('None yet.', 'about'), False, False, 0)
            line.show_all()
            look()

        def look(*_):
            clear(found)
            some = matching()
            if len(picked) >= MOST_PROGRAMS:
                found.pack_start(text(f'{MOST_PROGRAMS} is the most. Remove one first.', 'about'), False, False, 0)
            elif not some:
                found.pack_start(text('No program of that name.', 'about'), False, False, 0)
            else:
                for words, name, _icon in some:
                    found.pack_start(button(row(words, name), lambda name=name: change(name, True), 'choice', height=34), False, False, 0)
            found.show_all()

        def change(name, more):
            """Shown apps are `picked`; the crate apps not shown go into `hidden`, so a new crate app still appears."""
            if crates and more and name.startswith('/'):          # an installed program or a file: put it in crate first
                made = crate_add(name)
                if not made:
                    note.set_text('Could not put that program in its box. Try another one.')
                    return
                note.set_text('')
                labels.update({one['name']: one['label'] for one in crate_apps()})
                name = made
            if more and name not in picked and len(picked) < MOST_PROGRAMS:
                picked.append(name)
            elif not more and name in picked:
                picked.remove(name)
            chosen(list(picked))
            if crates and hide is not None:
                hide(sorted(set(everyone) - set(picked)))

            def after():                    # not while the button that was pressed is still at it
                search.set_text('')
                show()
                return GLib.SOURCE_REMOVE
            GLib.idle_add(after)

        def first(*_):
            some = matching()
            if search.get_text().strip() and some:
                change(some[0][1], True)
        search.connect('changed', look)
        search.connect('activate', first)
        show()
        rows.pack_start(text(title), False, False, 0)
        rows.pack_start(line, False, False, 0)
        rows.pack_start(text('Click a program to add it'), False, False, 0)
        rows.pack_start(search, False, False, 0)
        if crates:
            def open_file(*_):
                dialog = Gtk.FileChooserDialog(title='Choose a program or a .desktop file', transient_for=rows.get_toplevel(),
                                               action=Gtk.FileChooserAction.OPEN)
                dialog.add_buttons('Cancel', Gtk.ResponseType.CANCEL, 'Add', Gtk.ResponseType.OK)
                apps = os.path.join(os.environ.get('XDG_DATA_HOME') or os.path.expanduser('~/.local/share'), 'applications')
                if os.path.isdir(apps):
                    dialog.set_current_folder(apps)

                def answered(chooser, response):
                    path = chooser.get_filename() if response == Gtk.ResponseType.OK else None
                    chooser.destroy()
                    if path:
                        change(path, True)
                dialog.connect('response', answered)
                dialog.show()
            rows.pack_start(button('Open a file...', open_file, 'choice', height=30), False, False, 0)
        rows.pack_start(note, False, False, 0)
        view = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER, overlay_scrolling=False)
        view.add(found)
        view.set_size_request(-1, min(round(230 * self.editor.text), self.area()[1] // 3))
        rows.pack_start(view, False, False, 0)

    def remove(self, name):
        self.close()
        self.editor.before()
        self.editor.layout.remove(name)
        self.hover = None
        self.editor.changed()

    # the pointer and the keyboard
    def point(self, name):
        if self.canvas.get_window():
            self.canvas.get_window().set_cursor(Gdk.Cursor.new_from_name(self.canvas.get_display(), name))

    def on_motion(self, _canvas, event):
        if self.editor.held:
            self.editor.drag_to(self, event.x, event.y)
            return True
        hover = self.at(event.x, event.y)
        if hover != self.hover:
            self.hover = hover
            self.point(CURSORS[hover[1]])
            self.canvas.queue_draw()
        return True

    def on_drag_files(self, _canvas, context, x, y, time):
        """Files come over a crates widget (drop on it in edit mode); anywhere else is refused."""
        name, _part = self.at(x, y)
        widget = self.editor.layout.get(name) if name else None
        Gdk.drag_status(context, Gdk.DragAction.COPY if widget is not None and widget.kind == 'crates' else 0, time)
        return True

    def on_drop_files(self, _canvas, context, x, y, data, _info, time):
        """A program or a .desktop file dropped on a crates widget goes into its box and onto the widget."""
        from .feeds import crate_add, crate_apps
        name, _part = self.at(x, y)
        widget = self.editor.layout.get(name) if name else None
        if widget is None or widget.kind != 'crates':
            Gtk.drag_finish(context, False, False, time)
            return
        paths = [GLib.filename_from_uri(uri)[0] for uri in data.get_uris() if uri.startswith('file:')]
        added = [made for made in (crate_add(path) for path in paths) if made]
        if added:
            current = self.editor.layout.settings_of(widget).get('apps')
            if current is None:                                  # None means every boxed app: keep them all, and add
                current = [one['name'] for one in crate_apps()]
            self.editor.before()
            self.editor.layout.set(widget, 'apps', current + [one for one in added if one not in current][:8])
            self.editor.changed()
        Gtk.drag_finish(context, bool(added), False, time)

    def on_leave(self, *_):
        if not self.editor.held and self.hover:
            self.hover = None
            self.canvas.queue_draw()
        return True

    def on_press(self, _canvas, event):
        if event.type != Gdk.EventType.BUTTON_PRESS or self.editor.held:
            return True
        closing = self.open is not None
        for screen in self.editor.screens:
            screen.close()
        name, part = self.at(event.x, event.y)
        if event.button == 3:
            self.menu(event.x, event.y, name)
        elif event.button == 1 and not (closing and not part):
            if part in ('remove', 'settings'):
                self.pressed = name, part
            elif part:
                self.editor.take(self, name, part, event.x, event.y)
                self.point('grabbing' if part == 'move' else CURSORS[part])
        self.canvas.queue_draw()
        return True

    def on_release(self, _canvas, event):
        if event.button != 1:
            return True
        if self.pressed:
            (name, part), self.pressed = self.pressed, None
            if self.at(event.x, event.y) == (name, part):
                self.remove(name) if part == 'remove' else self.settings(name)
        elif self.editor.held:
            self.editor.drop()
            self.hover = self.at(event.x, event.y)
            self.point(CURSORS[self.hover[1]])
        self.canvas.queue_draw()
        return True

    def escape(self):
        """The nearest thing first: a drag, a pane, edit mode itself."""
        if self.editor.held:
            self.editor.take_back()
        elif any(screen.open for screen in self.editor.screens):
            for screen in self.editor.screens:
                screen.close()
        else:
            self.editor.leave()

    def on_key(self, _sheet, event):
        if event.keyval == Gdk.KEY_Escape:
            self.escape()
        elif event.keyval in (Gdk.KEY_z, Gdk.KEY_Z) and event.state & Gdk.ModifierType.CONTROL_MASK and not self.editor.held:
            self.editor.undo()
        return True

    def on_pane_key(self, _pane, event):
        if event.keyval == Gdk.KEY_Escape:
            self.escape()
            return True
        return False

    # drawing
    def on_draw(self, canvas, context):
        context.set_operator(cairo.Operator.CLEAR)      # start from a see-through sheet
        context.paint()
        context.set_operator(cairo.Operator.OVER)
        context.set_source_rgba(0, 0, 0, DIM)
        context.paint()
        # no dark over the widgets: they are what this is about
        boxes = self.boxes()
        for _name, one in boxes:
            rounded(context, *one, RADIUS)
            context.set_operator(cairo.Operator.CLEAR)
            context.fill()
        context.set_operator(cairo.Operator.OVER)
        held = self.editor.held
        if held and held.screen == self.number:
            width, height = self.area()
            context.set_line_width(1)
            for axis, at in held.guides:
                at = min(max(at, 0.5), (width, height)[axis] - 0.5)
                context.move_to(*((at, 0) if axis == 0 else (0, at)))
                context.line_to(*((at, height) if axis == 0 else (width, at)))
                context.set_source_rgba(0.45, 0.85, 1, 0.95)
                context.stroke()
        for name, one in boxes:
            self.draw_frame(canvas, context, name, one)
        return True

    def tab(self, canvas, context, words, left, top):
        """Words on a small dark plate."""
        title = canvas.create_pango_layout('')
        title.set_markup(f'<b>{GLib.markup_escape_text(words)}</b>')
        wide, high = title.get_pixel_size()
        rounded(context, left, top, wide + 20, high + 8, 10)
        context.set_source_rgba(0, 0, 0, 0.72)
        context.fill()
        context.move_to(left + 10, top + 4)
        context.set_source_rgba(1, 1, 1, 1)
        PangoCairo.show_layout(context, title)
        return wide + 20, high + 8

    def draw_frame(self, canvas, context, name, one):
        left, top, width, height = one
        kind, held = self.editor.kind(name), self.editor.held
        mine = held and held.name == name
        over = self.hover[1] if self.hover and self.hover[0] == name else None
        rounded(context, left + 1, top + 1, width - 2, height - 2, RADIUS)
        context.set_source_rgba(1, 1, 1, 0.95 if mine or over else 0.6)
        context.set_line_width(2)
        context.stroke()
        if mine:
            if held.part == 'move':
                return
            across, down = left + width / 2, top + height / 2
            words = f'{width} × {height}'
            layout = canvas.create_pango_layout(words)
            self.tab(canvas, context, words, across - layout.get_pixel_size()[0] / 2 - 12, down - 12)
            return
        if kind.resize != 'none':       # a round handle on every edge and corner that can be taken
            ways = {'both': (0, .5, 1), 'width': (0, 1), 'height': (.5,)}
            for x in ways[kind.resize] if kind.resize != 'height' else (.5,):
                for y in (0, .5, 1) if kind.resize == 'both' else (0, 1) if kind.resize == 'height' else (.5,):
                    if (x, y) == (.5, .5):
                        continue
                    inset = 7 if x != .5 and y != .5 else 1      # the corners are round: on the curve
                    at = (left + (inset if x == 0 else width - inset if x == 1 else width / 2),
                          top + (inset if y == 0 else height - inset if y == 1 else height / 2))
                    edges = ('n' if y == 0 else 's' if y == 1 else '') + ('w' if x == 0 else 'e' if x == 1 else '')
                    context.arc(*at, 7 if over == edges else 5, 0, 2 * math.pi)
                    context.set_source_rgba(1, 1, 1, 1)
                    context.fill_preserve()
                    context.set_source_rgba(0, 0, 0, 0.55)
                    context.set_line_width(1)
                    context.stroke()
        if not over:
            return
        # The widget's name above its frame, or below when the frame is at the top of the screen
        self.tab(canvas, context, kind.title, left + RADIUS / 2, top - 34 if top >= 36 else top + height + 8)
        for which, part in enumerate(('remove', 'settings')):
            if part == 'settings' and not kind.settings:
                continue
            at_x, at_y, size = model.button(one, which)
            middle = at_x + size / 2, at_y + size / 2
            context.arc(*middle, size / 2, 0, 2 * math.pi)
            context.set_source_rgba(*((0.86, 0.22, 0.22, 0.96) if over == part == 'remove' else
                                      (0.35, 0.35, 0.4, 0.96) if over == part else (0, 0, 0, 0.7)))
            context.fill()
            context.set_source_rgba(1, 1, 1, 1)
            context.set_line_width(2)
            if part == 'remove':
                for slope in (1, -1):
                    context.move_to(middle[0] - 5, middle[1] - 5 * slope)
                    context.line_to(middle[0] + 5, middle[1] + 5 * slope)
                context.stroke()
            else:                       # a gear: a ring with eight teeth
                context.arc(*middle, 5, 0, 2 * math.pi)
                context.stroke()
                context.set_line_width(3)
                for tooth in range(8):
                    angle = tooth * math.pi / 4
                    context.move_to(middle[0] + 6 * math.cos(angle), middle[1] + 6 * math.sin(angle))
                    context.line_to(middle[0] + 9 * math.cos(angle), middle[1] + 9 * math.sin(angle))
                context.stroke()


class Held:
    """The widget in the pointer's hand."""

    def __init__(self, screen, name, part, start, x, y):
        self.first, self.screen, self.name, self.part = screen, screen, name, part
        self.box, self.start, self.guides = start, start, []
        self.drag = model.Drag(start, part, x, y)


class Editor:
    def __init__(self, session):
        self.session = session
        self.layout = session.layout()          # a file with a mistake in it stops here, before anything is shown
        self.glass, self.held, self.past, self.kept, self.queued = model.glass(), None, [], None, None
        style, display = Gtk.CssProvider(), Gdk.Display.get_default()
        narrow = min(display.get_monitor(number).get_geometry().width for number in range(display.get_n_monitors()))
        self.text = min(max(1, desk.text()), max(1, narrow / 420))      # the panes' text is the system's size too; the widest still fits
        style.load_from_data(re.sub(rb'font-size: (\d+)px', lambda size: b'font-size: %dpx' % round(int(size[1]) * self.text), STYLE))
        Gtk.StyleContext.add_provider_for_screen(Gdk.Screen.get_default(), style, Gtk.STYLE_PROVIDER_PRIORITY_USER + 1)
        self.names = desk.screens()
        for widget in self.layout.known():      # from now on a widget knows its screen by name
            number = self.seats().get(widget.id)
            if number is not None and not widget.display:
                widget.display = self.names[number]
        self.service = self.reach_service()
        self.screens = [Screen(self, number, display.get_monitor(number)) for number in range(display.get_n_monitors())]
        for change in ('monitor-added', 'monitor-removed'):     # the screens are no longer what was drawn on: stop
            display.connect(change, lambda *_: self.leave())
        self.mark_undo()

    def reach_service(self):
        """While this line is open the widgets are above the windows. It closes with this program, however that ends."""
        line = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        try:
            line.connect(os.path.join(self.session.runtime, 'socket'))
            line.sendall(b'editing\n')
        except OSError:
            print('mesmerize-widgets watch is not running; the widgets stay behind the windows.', file=sys.stderr, flush=True)
        return line

    def seats(self):
        return self.layout.seat(self.names)

    def kind(self, name):
        return self.layout.kind(self.layout.get(name))

    # undo
    def before(self):
        """Remember how it is, ahead of a change."""
        self.kept = copy.deepcopy(self.layout.picture())

    def mark_undo(self):
        for screen in self.screens:
            screen.undo.set_sensitive(bool(self.past))

    def undo(self):
        for screen in self.screens:
            screen.close()
        if self.past:
            self.layout.go_back(self.past.pop())
            self.kept = None
            self.changed()

    def settled(self):
        """The settings were closed: all that was set in them is one step back."""
        if self.queued:
            GLib.source_remove(self.queued)
            self.queued = None
        if self.kept is not None and self.kept != self.layout.picture():
            self.changed()
        self.kept = None

    def setting(self, widget, key, value):
        was = widget.w, widget.h
        self.layout.set(widget, key, value)
        if (widget.w, widget.h) != was:         # one more program takes more room: make it at once
            self.show_all()
        if self.queued:
            GLib.source_remove(self.queued)

        def save():
            self.queued = None
            self.layout.save()              # the service sees the file and tells the widget
            return GLib.SOURCE_REMOVE
        self.queued = GLib.timeout_add(150, save)

    # moving
    def take(self, screen, name, part, x, y):
        self.before()
        self.held = Held(screen.number, name, part, dict(screen.boxes())[name], x, y)
        widget = self.layout.get(name)          # on top of the others from here on
        self.layout.widgets.append(self.layout.widgets.pop(self.layout.widgets.index(widget)))

    def drag_to(self, screen, x, y):
        """The pointer is at x, y as `screen` counts, which may be on another screen by now."""
        held = self.held
        target = screen
        if held.part == 'move' and len(self.screens) > 1:
            here = screen.monitor.get_geometry()
            for other in self.screens:
                there = other.monitor.get_geometry()
                if there.x <= here.x + x < there.x + there.width and there.y <= here.y + y < there.y + there.height:
                    target, x, y = other, x + here.x - there.x, y + here.y - there.y
                    break
        others = [one for name, one in target.boxes() if name != held.name]
        was = held.screen
        held.screen = target.number
        held.box, held.guides = held.drag.to(x, y, target.area(), self.kind(held.name), others)
        self.session.place.box(self.spec_of(held, target))
        for one in self.screens:
            if one.number in (was, held.screen):
                one.canvas.queue_draw()

    def spec_of(self, held, screen):
        widget = copy.copy(self.layout.get(held.name))
        self.layout.set_box(widget, held.box, screen.area())
        return desk.spec(widget, self.kind(held.name), screen.number)

    def drop(self):
        held, self.held = self.held, None
        if held.box != held.start or held.screen != held.first:
            widget = self.layout.get(held.name)
            self.layout.set_box(widget, held.box, self.screens[held.screen].area())
            widget.screen, widget.display = held.screen, self.names[held.screen]
            self.changed()
        else:
            self.kept = None

    def take_back(self):
        """Escape while dragging: as if it had not been touched."""
        held, self.held = self.held, None
        self.layout.go_back(self.kept)
        self.kept = None
        self.session.place.box(desk.spec(self.layout.get(held.name), self.kind(held.name), held.first))
        for screen in self.screens:
            screen.point('default')
            screen.canvas.queue_draw()

    def move_to(self, widget, number):
        widget.screen, widget.display = number, self.names[number]
        spot = model.fit(model.box_of(widget, self.screens[number].area()), self.screens[number].area(), self.kind(widget.id))
        self.layout.set_box(widget, spot, self.screens[number].area())

    def changed(self):
        """Something was moved, resized, added or removed: keep it, and have eww show it."""
        if self.kept is not None:
            self.past = [*self.past[-49:], self.kept]
            self.kept = None
        self.show_all()
        self.mark_undo()

    def show_all(self):
        self.layout.save()
        for problem in desk.apply(self.session.eww, self.session.place, self.layout, self.session.state, self.names):
            print(problem, file=sys.stderr, flush=True)
        for screen in self.screens:
            screen.canvas.queue_draw()

    def leave(self):
        for screen in self.screens:
            screen.close()
        if self.held:
            self.take_back()
        Gtk.main_quit()
        return GLib.SOURCE_REMOVE


def run(session):
    if Gdk.Display.get_default() is None:
        raise Problem('There is no desktop to edit (no Wayland display).')
    if not Layer.is_supported():
        raise Problem('This desktop cannot do edit mode: it has no layer-shell, which COSMIC, Mesmerize, Sway and '
                      'Hyprland have and GNOME does not.')
    os.makedirs(session.runtime, mode=0o700, exist_ok=True)
    lock = open(os.path.join(session.runtime, 'edit.lock'), 'a+')
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        print('Edit mode is already open.')
        return 0
    lock.truncate(0)
    lock.write(str(os.getpid()))
    lock.flush()
    editor = Editor(session)
    for number in (signal.SIGTERM, signal.SIGINT):
        GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, number, editor.leave)
    Gtk.main()
    return 0
