# An edit mode for eww widgets

Drag widgets around the desktop, pull an edge or a corner to resize them (everything inside grows along), snap them to the screen's edges,
its middle and each other, change their settings, add and remove them. All with the mouse, no file to edit. Drawn by a stock
[eww](https://github.com/elkowar/eww) 0.6.0 on Wayland.

![Edit mode](https://raw.githubusercontent.com/TheAssFoundation/Mesmerize/main/docs/images/widgets-edit.gif)
![The widgets](https://raw.githubusercontent.com/TheAssFoundation/Mesmerize/main/docs/images/widgets.jpg)

## Try it

Nothing is installed and your own eww configuration is not touched; this one runs as a second eww beside it.

```sh
# Arch: eww (AUR), gtk-layer-shell, python-gobject, python-cairo; to build: base-devel
make
./frontend/mesmerize-widgets watch &      # the widgets
./frontend/mesmerize-widgets edit         # edit mode; bind this to a key or a menu entry
```

The layout is kept in `~/.config/mesmerize/widgets.json`; delete it to start again. To have it at every login, start `mesmerize-widgets watch`
with your session.

## What works where

Any Wayland compositor with layer-shell. In use on COSMIC; tested on Sway, also with two screens. On the
[Mesmerize](https://github.com/TheAssFoundation/Mesmerize) desktop the compositor draws glass behind the cards; elsewhere they are dark and
see-through (`MESMERIZE_WIDGETS_GLASS=1` leaves that away). The buttons for HDR, quiet, moving wallpaper and settings are for COSMIC and
Mesmerize, and hide where those programs are missing. Not for X11.

## How it is made

| | |
|---|---|
| [`eww/`](eww) | the widgets: ordinary yuck and scss, all sizes in `em`, and `catalog.json` with each kind's settings |
| [`frontend/`](frontend) | the program: layout, edit mode, the data feeds (Python, GTK 3) |
| [`frontend/native/eww-place.c`](frontend/native/eww-place.c) | a GTK module loaded into eww (`GTK_MODULES`): moves and resizes windows that are already open. eww itself is unchanged |

Dropping a program on the crates widget needs an eww that hands the dropped name over as `$1`, which 0.6.0 does not do yet: patch in
[`packaging/mesmerize-eww/0002-values-as-shell-arguments.patch`](https://github.com/TheAssFoundation/Mesmerize/blob/main/packaging/mesmerize-eww/0002-values-as-shell-arguments.patch).
With a stock eww a drop does nothing; `{}` in its place would let a file's name run commands.

Your own widgets can be edited the same way: see "A new widget" in [frontend/README.md](frontend/README.md).

This is the `widgets` folder of Mesmerize, published on its own; changes are made there and copied here.

GPL-3.0. eww may take any of it under its own MIT licence. Written with the help of an AI (Claude).
