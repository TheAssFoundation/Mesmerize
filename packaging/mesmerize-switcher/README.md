# mesmerize-switcher

Alt+Tab for Mesmerize, and nothing else: the open windows as a carousel of live preview cards in the middle of the
screen. Hold Alt, press Tab, let go.

- `src/app.rs`: the running program: windows in the order they were used, their live copies, keys and mouse
- `src/carousel.rs`: where each card is (arithmetic only, tested without a screen)
- `src/gl.rs`: the drawing; `src/buffers.rs`: video memory for the copies; `src/text.rs`, `src/icons.rs`: titles and icons
- `src/ipc.rs`: how the short-lived `mesmerize-switcher next` reaches the running one

The compositor starts `mesmerize-switcher next` for Alt+Tab and Super+Tab because the settings daemon's package says
so (`WindowSwitcher` in `/usr/share/cosmic/com.system76.CosmicSettings.Shortcuts/v1/system_actions`).

While the row is open it holds the keyboard. It closes when the keyboard goes elsewhere (screen lock), when it gets no
keyboard within 1.5 seconds, and should it ever hang it ends itself after 3 seconds; the session starts it again.

Licence: GPL-3.0-only. Following windows, copying them, looking up icons and drawing text come from
[Pivot](https://github.com/Sigma-studios/pivot), Copyright (c) 2026 Sigma Studios, MIT (`LICENSE.pivot`).
Written with AI assistance (Claude).
