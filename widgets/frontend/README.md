# mesmerize-widgets: the desktop widgets' front end

Keeps which widgets are on the desktop, where, how large and set up how; feeds them; and has an edit mode to change all that with the
mouse. It drives a stock eww 0.6.0. Based on a first version from 26 December 2026.

```
mesmerize-widgets edit | finish | status     edit mode
mesmerize-widgets watch                      start eww, show the widgets, feed them (the session's service)
mesmerize-widgets list                       what is on the desktop, and what can be added
mesmerize-widgets add KIND | move NAME X Y | resize NAME W H | remove NAME | set NAME [KEY VALUE] | reset
```

| Piece | |
|---|---|
| `model.py` | the catalog and the layout file; where a widget sits, what a drag does, the lines it is pulled to. No screen needed |
| `desk.py` | turns the layout into eww commands, and talks to the module inside eww |
| `edit.py` | edit mode: a clear sheet over each screen, the frames, the glass panes (GTK 3, gtk-layer-shell, as eww itself) |
| `feeds.py`, `controls.py` | what the widgets show and what their buttons do |
| `watch.py` | the service: eww, the feeds, and everything again when a screen comes back |
| `native/eww-place.c` | a GTK module eww loads (`GTK_MODULES`): moves and resizes its windows while they are open |
| `native/feed.c` | the tiny program eww runs per kind of widget, a line to the service |

The layout is `~/.config/mesmerize/widgets.json`, written only once something is changed. A widget is stored by its nearest corner and the
name of its screen. A widget taken off stops everything that ran for it.

**Why a module inside eww.** eww sets a window's place once. Opening it anew elsewhere works and is what happens without the module, but it
blinks, and it cannot follow a pointer. The module sets the same margins and size from inside; eww's own code is untouched.

**A new widget** is a `defwindow NAME [id]` in `eww.yuck` whose first widget is a `card`, an entry in `catalog.json`, and, when it shows
something that changes, a `Feed` in `feeds.py`. All sizes in `em`; the content has to fit the `size` in the catalog.

## Tests

```sh
python3 -m unittest discover -s tests                              # no screen needed
tests/desktop/bench.sh OUT tests/desktop/run.sh                    # edit mode on an invisible Mesmerize desktop, with a real pointer (SCALE=1.5)
tests/desktop/bench.sh OUT tests/desktop/run.sh load               # what they cost at rest; "film" makes the video
dbus-run-session -- python3 tests/desktop/screens.py OUT           # two screens, and screens switched off and on (headless Sway)
```

`bench.sh` needs the invisible desktop under `dist-local/tools/headless` and `MW`, the folder with the two native parts.

Written with the help of an AI (Claude).
