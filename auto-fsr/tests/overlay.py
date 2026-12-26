# A message above everything, as notifications are (a layer surface on the overlay layer). MIT licence, see ../LICENSE.
import gi
gi.require_version("Gtk", "3.0"); gi.require_version("GtkLayerShell", "0.1")
from gi.repository import Gtk, GtkLayerShell as L
w = Gtk.Window(); L.init_for_window(w); L.set_layer(w, L.Layer.OVERLAY)
for edge in (L.Edge.TOP, L.Edge.RIGHT): L.set_anchor(w, edge, True); L.set_margin(w, edge, 20)
w.add(Gtk.Label(label="A message over the game\nSharp at the screen's own resolution", margin=24)); w.show_all(); Gtk.main()
