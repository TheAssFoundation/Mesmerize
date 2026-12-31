# mesmer-gtk

GTK programs (GTK 3, GTK 4, libhandy, libadwaita) in a Mesmerize session: one title bar, the desktop's, and glass.

- `mesmer-gtk status` lists the programs it found, `mesmer-gtk off [PROGRAM...]` and `on [PROGRAM...]` switch. It counts from
  the program's next start.
- One run without it: `/usr/bin/gnome-calculator` (the full path goes past it).

GTK 2 programs have the desktop's title bar anyway; they get its colours (`mesmer-gtk gtk2`, read when the program starts) but no
glass, which GTK 2 cannot do.

## How it works

1. A pacman hook runs `mesmer-gtk scan`: every program with a desktop file that is linked against GTK, or is a script that uses
   it, gets a link in `/var/lib/mesmer-gtk/bin`. A Mesmerize session has that folder first in its `PATH`, so the launcher,
   the panel and a terminal all start programs through it. Programs that D-Bus would start past the
   links get a desktop file without `DBusActivatable`, and Flatpaks on GNOME's runtime an override (`mesmer-gtk off` takes it back).
2. The link starts the real program with two libraries in `LD_PRELOAD`: [GTK-NoCSD](https://codeberg.org/MorsMortium/gtk-nocsd)
   takes away the title bar the program draws itself, and `libmesmer-gtk.so` (`src/mesmer-gtk.c`)
   - takes both out of the environment as soon as the program has a window system, so that what it starts (games from a launcher,
     for example) does not have them,
   - asks the compositor for glass behind GTK 3 windows and menus, which GTK 3 cannot,
   - loads COSMIC's stylesheet again when it changes, so open programs follow the theme.
3. The see-through colours come from COSMIC's theme (`mesmerize-cosmic-settings-daemon`, files in `~/.config/gtk-4.0/cosmic/`). GTK 4 asks
   for the glass itself (`backdrop-filter`).

Never set for the whole session: Steam, games, Unreal and everything that is not GTK start without a trace of it.

Browsers (Chromium's family and Firefox's) draw a title bar of their own, but have a setting for the desktop's. `mesmer-gtk scan`
makes that the default: a file `initial_preferences` beside a Chromium browser, which it reads at a user's first start (a profile
that exists keeps what it has), and `mesmerize.js` among Firefox's defaults, which also counts for profiles that exist. What the user
picks in the browser goes over it. A file someone else put there is left alone; a folder name in the skip file (`firefox`,
`brave-bin`) leaves that browser alone. Browsers from Flatpak are not covered.

Programs it leaves alone: `/usr/share/mesmer-gtk/skip`, and yours in `/etc/mesmer-gtk/skip`.

Tests: `tests/test.py` (made-up system and home).

Written with AI assistance (Claude). GPL-3.0-or-later; `src/ext-background-effect-v1.xml` is from wayland-protocols (MIT).
