#!/usr/bin/env python3
# Test window for the notification click test (NCLK30): a GTK4 window with the given app id. Every change of its
# "active" state is logged with a time stamp, so the test can tell whether the window came forward.
# Usage: window.py APP_ID LOG_FILE
import sys
import time

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gio, Gtk  # noqa: E402

app_id, log = sys.argv[1], sys.argv[2]


def note(message):
    with open(log, "a") as f:
        f.write(f"{time.time():.3f} {message}\n")


def on_activate(app):
    win = Gtk.ApplicationWindow(application=app, title=f"TEST {app_id}")
    win.set_default_size(420, 220)
    win.set_child(Gtk.Label(label=f"TEST WINDOW {app_id}"))
    win.connect("notify::is-active", lambda w, _p: note(f"active={w.is_active()}"))
    win.connect("map", lambda _w: note("mapped"))
    win.present()
    note("created")


app = Gtk.Application(application_id=app_id, flags=Gio.ApplicationFlags.NON_UNIQUE)
app.connect("activate", on_activate)
app.run([])
