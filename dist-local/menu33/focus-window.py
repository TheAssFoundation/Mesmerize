# A plain focused window standing in for the owner's terminal: the menu is started from a shell as the owner does.
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk
app = Gtk.Application(application_id="net.mesmerize.TestTerminal")
def activate(a):
    w = Gtk.ApplicationWindow(application=a, title="test terminal")
    w.set_default_size(600, 300)
    w.present()
app.connect("activate", activate)
app.run([])
