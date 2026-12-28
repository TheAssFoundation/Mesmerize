#!/usr/bin/env python3
"""Edit mode as it is, plus one thing for the tests: on SIGUSR2 it writes where every button is, to $OUT/buttons.json."""
import json
import os
import signal
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent.parent))
from mesmerize_widgets import cli, edit  # noqa: E402
from gi.repository import GLib, Gtk, GtkLayerShell as Layer  # noqa: E402


def words(widget):
    if isinstance(widget, Gtk.Label):
        return widget.get_text()
    if isinstance(widget, Gtk.Entry):
        return widget.get_placeholder_text()
    return ' / '.join(filter(None, map(words, widget.get_children()))) if isinstance(widget, Gtk.Container) else ''


def tell(editor):
    found = []
    for screen in editor.screens:
        area = screen.area()
        for window in filter(None, (screen.bar, screen.open and screen.open[0])):
            wide, high = window.get_allocated_width(), window.get_allocated_height()
            left = Layer.get_margin(window, Layer.Edge.LEFT) if Layer.get_anchor(window, Layer.Edge.LEFT) else (area[0] - wide) / 2
            top = (area[1] - high - Layer.get_margin(window, Layer.Edge.BOTTOM) if Layer.get_anchor(window, Layer.Edge.BOTTOM) else
                   Layer.get_margin(window, Layer.Edge.TOP) if Layer.get_anchor(window, Layer.Edge.TOP) else (area[1] - high) / 2)

            def walk(widget, beside=''):
                if isinstance(widget, (Gtk.Button, Gtk.Entry, Gtk.Switch, Gtk.TextView)):
                    at = widget.translate_coordinates(window, 0, 0)
                    shut = widget.get_ancestor(Gtk.ScrolledWindow)
                    first = shut.translate_coordinates(window, 0, 0)[1] if shut else 0
                    found.append({'words': words(widget) or beside,
                                  'seen': [top + first, top + first + (shut.get_allocated_height() if shut else high)], 'kind': type(widget).__name__, 'screen': screen.number,
                                  'x': left + at[0] + widget.get_allocated_width() / 2, 'y': top + at[1] + widget.get_allocated_height() / 2})
                elif isinstance(widget, Gtk.Container):
                    labels = ' / '.join(one.get_text() for one in widget.get_children() if isinstance(one, Gtk.Label))
                    for child in widget.get_children():
                        walk(child, labels or beside)
            walk(window)
    path = Path(os.environ['OUT']) / 'buttons.json'
    path.with_suffix('.part').write_text(json.dumps(found))
    path.with_suffix('.part').rename(path)
    return GLib.SOURCE_CONTINUE


class Editor(edit.Editor):
    def __init__(self, session):
        super().__init__(session)
        GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR2, tell, self)


edit.Editor = Editor
sys.exit(cli.main(['edit']))
