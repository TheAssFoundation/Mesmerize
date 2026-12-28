# mesmerize-widgets: the desktop widgets' front end

Keeps which widgets are on the desktop, where, how large and set up how; feeds them; and has an edit mode to change all that with the
mouse. It drives a stock eww 0.6.0. Based on a first version from 26 December 2026.

```
mesmerize-widgets edit | finish | status     edit mode
mesmerize-widgets watch                      start eww, show the widgets, feed them (the session's service)
mesmerize-widgets list                       what is on the desktop, and what can be added
mesmerize-widgets protected                  status 0 when Mesmerize's process protection looks after `watch`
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

**Text can always be read.** The smallest text in a widget is never smaller than the system's own (its font size and scaling factor, followed
while it runs). So a widget can be made as small as its text allows and no smaller; when the system's text is made larger, widgets that are
too small for it grow, and those that would then lie on each other make room. The layout file keeps the sizes and places you chose, for when
the text is smaller again. In `catalog.json`, `min` is what the content needs at 14-pixel text; `each` adds width per entry of a setting
that is a list. In `eww.scss` nothing is smaller than `0.875em`, which is that text. Long names from outside end in dots, with the whole
name in a tooltip; a note wraps, breaks long words and scrolls.

**What keeps it going.** On Mesmerize the session starts and protects `watch` (Settings, Process protection); elsewhere the systemd unit
does. `watch` ends when eww ends, when eww stops answering for a minute, or when it hangs itself (it then says where), and takes eww with
it, so there are never two sets of widgets. `Eww.run` in `desk.py` also works around eww 0.6.0 starting a second daemon when the first
needs more than a tenth of a second to answer.

**A new widget** is a `defwindow NAME [id]` in `eww.yuck` whose first widget is a `card`, an entry in `catalog.json`, and, when it shows
something that changes, a `Feed` in `feeds.py`. All sizes in `em`; the content has to fit the `min` in the catalog
(`tests/desktop/needs.sh` measures it).

## Tests

```sh
python3 -m unittest discover -s tests                              # no screen needed
tests/desktop/bench.sh OUT tests/desktop/run.sh                    # edit mode on an invisible Mesmerize desktop, with a real pointer (SCALE=1.5)
tests/desktop/bench.sh OUT tests/desktop/run.sh load               # what they cost at rest; "film" makes the video
tests/desktop/bench.sh OUT tests/desktop/run.sh switches           # every switch in the settings changes the picture
LONG=1 tests/desktop/bench.sh OUT tests/desktop/needs.sh           # least sizes with the longest words (MESMERIZE_WIDGETS_TEXT=28: large text)
tests/desktop/bench.sh OUT tests/desktop/text.sh                   # the system's text made larger and back while they run
tests/desktop/bench.sh OUT tests/desktop/protect.sh                # killed, frozen, eww frozen, eww killed
SESSION=... FAKE=... tests/desktop/bench.sh OUT tests/desktop/session.sh   # under Mesmerize's process protection (cosmic-session's test build)
dbus-run-session -- python3 tests/desktop/screens.py OUT           # two screens, and screens switched off and on (headless Sway)
```

`bench.sh` needs the invisible desktop under `dist-local/tools/headless` and `MW`, the folder with the two native parts.

Written with the help of an AI (Claude).
