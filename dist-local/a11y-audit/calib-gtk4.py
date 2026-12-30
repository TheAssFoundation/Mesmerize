# Calibration (not a product): a GTK 4 window with a switch, a slider and a button, to see whether the audit pipeline
# reads a toolkit's controls at all. Run by run-calibration.sh as the "settings" program.
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
app = Gtk.Application(application_id="org.mesmerize.A11yCalibration")
def on_activate(app):
    win = Gtk.ApplicationWindow(application=app, title="calibration")
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12, margin_top=20, margin_start=20)
    row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
    row.append(Gtk.Label(label="Screen reader"))
    switch = Gtk.Switch(); row.append(switch); box.append(row)
    scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 100, 1); scale.set_value(40); box.append(scale)
    button = Gtk.Button(label="Apply"); box.append(button)
    unnamed = Gtk.Switch(); box.append(unnamed)
    win.set_child(box); win.present()
    GLib.timeout_add_seconds(80, lambda: app.quit() or False)
app.connect("activate", on_activate)
app.run([])
