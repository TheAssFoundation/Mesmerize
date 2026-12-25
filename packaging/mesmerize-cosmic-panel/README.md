# mesmerize-cosmic-panel 1:1.12.0.mz1-1

COSMIC's panel ([pop-os/cosmic-panel](https://github.com/pop-os/cosmic-panel), tag `epoch-1.12.0`, commit 7e3dc12e) plus one
patch. Replaces the `cosmic-panel` package (same files).

`0001-middle-section-as-a-popout.patch`: the middle section is the System tray. With "Open from one button" (Settings >
Panel or Dock > Configure applets; key `center_popout`) an arrow button takes its place and opens its applets in a glass popup. They are the same running
applets, at the size they ask for, in even rows. The popup grows and shrinks while it is open, for example when tray icons come
and go. Which applets stay in view is decided by the section they are in (drag them between the sections on that page).
It builds on the panel's own popup for applets that do not fit. In that popup, resting the pointer on an applet without an
automatic hover popup ended the panel; it no longer does.

Tested in a nested Mesmerize session with the maintainer's panel: opening, an applet's own popup from inside, tray icons coming
and going while open, an applet crashing inside, switching on and off, an empty middle section, a dock, a full-width panel at
the bottom and top, a panel on the left, 150 % scale.

Needs mesmerize-cosmic-hdr mz27 or newer in the Mesmerize session: older builds of the compositor end the session when a
starting panel reports more padding than its own size while glass shadows are on.

## Licence and credits

cosmic-panel: (c) System76, GPL-3.0-only. The patch carries the same licence. It was written with AI assistance; COSMIC's pull
request rules do not accept such content, so it is not offered to pop-os and is kept here.
