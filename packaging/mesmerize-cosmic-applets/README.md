# mesmerize-cosmic-applets 1:1.12.0.mz1-1

COSMIC's panel applets ([pop-os/cosmic-applets](https://github.com/pop-os/cosmic-applets), tag `epoch-1.12.0`,
commit c0fca14c) plus one patch. Replaces the `cosmic-applets` package (same files).

`0001-app-list-window-previews-on-hover.patch`: in the app list (taskbar and dock), the window previews of a
running app open when the pointer rests on its icon for 0.45 s, without a click, as in KDE. Moving to another
icon switches the previews (0.12 s); they stay while the pointer is on them and close 0.35 s after it has left
both the icon and the previews. A click on a preview activates that window; the close button works. The
right-click menu and the click behaviour of the icons are unchanged. The name tooltip is not shown for icons
that have windows (the previews carry the titles).

Tested in a nested Mesmerize compositor with the real cosmic-panel (six pointer sequences, pictures in the
maintainer's evidence page); on one machine.

## Licence and credits

cosmic-applets: (c) System76, GPL-3.0-only. The patch carries the same licence. It was written with AI
assistance; COSMIC's pull request rules do not accept such content, so it is not offered to pop-os and is kept
here.

`0002-…patch` (mz3): applets leave quietly when the panel or the display is gone, where each one used to abort with a core
dump at logout. Checked in a private session with the panel lost once and then a logout: 0 dumps in three runs.

`0003-…patch` (mz4): the tray's watcher announces an icon with its bus name and path, as KDE's does. Without the path other
tray programs (eww's `systray`, used by the desktop widget) ignored every icon that registers with a name only.
