# iced and COSMIC quirks, for this setup

Written 2026-12-22 while building the Mesmer Glass applet. The compositor stack is fixed: COSMIC with the
Mesmerize HDR/VRR build (cosmic-comp, cosmic-hdr) is the only setup that does HDR and VRR together at 4K here.
Fixes go into that stack, not around it.

## Sliders (iced / libcosmic fork)

- **Default step is 1.** `iced::widget::slider` has `step = 1` unless you call `.step(...)`. On a 0..1 range every
  drag snaps to 0 or 1. Always set a step for a fractional range (Mesmer Glass uses range/400).
- **Stock wheel is Ctrl-only.** The slider handles `WheelScrolled` only with Ctrl held. A plain wheel needs a
  `mouse_area(...).on_scroll(...)` wrapper. Its `ScrollDelta` is `Lines { y }` (mouse wheel) or `Pixels { y }`
  (trackpad); convert pixels to notches yourself.
- **Wheel direction.** The owner wanted wheel up to lower the value. Check the sign with the owner before
  assuming the usual mapping.
- **A drag ends on `CursorLeft`** in the stock slider (`widget/src/slider.rs`, the release arm). Removing that
  alone is not enough: without a compositor grab the release never reaches the slider (see cosmic-comp below).
- **`locate()` clamps** to the range ends, so a position past either end gives min or max.

## Pointer focus (cosmic-comp, Mesmerize repo)

- **No implicit grab on a plain press.** `input/mod.rs` recomputes the pointer target from the cursor position on
  every motion (`State::surface_under`). Only the logo-key move/resize sets a grab. So once the cursor leaves
  the popup, the popup gets `CursorLeft`, not the release. Wayland clients expect the press target to keep
  motion and release while a button is held.
- Two places clear the focus during a drag: the motion path (`input/mod.rs`) and `update_pointer_focus`
  (`shell/focus/mod.rs`, which re-picks the focus from the cursor position with no button check).
- Fix, committed locally as `74e50392` on `mesmerize/implicit-pointer-grab` in `~/Documents/Mesmerize/cosmic-comp`
  (not pushed): per-seat `HeldPointerFocus` keeps the press target and origin while any button is held, and
  motion (relative and absolute) and `update_pointer_focus` use it.
- Verified in a nested cosmic-comp: stock behaviour leaves the slider dragging after release (0.289 after moving
  back); the patched build ends the drag on release (0.300 and 0.000 at the edges). Test: `mesmer-glass/tools/drag-test.sh`.
- The compositor logger forces `cosmic_comp=warn` in release builds. `tracing::info!` lines in cosmic-comp are
  dropped; use `eprintln!` for temporary debugging.
- Not installed: the compositor runs the owner's session, so installing it needs a session restart (owner decision).

## Applets

- Run outside the panel, `mesmer-glass-applet` is a normal 48x48 toplevel. The panel embeds applets through
  `X_PRIVILEGED_WAYLAND_SOCKET`. A tiling manager just places the toplevel.
- The panel config lists applets by desktop-file id (`plugins_wings` in
  `~/.config/cosmic/com.system76.CosmicPanel.Panel/v1/`). The applet's `APP_ID` must match its desktop file name.
- The panel does not respawn a stopped applet until it is clicked or the panel restarts.

## Build and test

- `pkg-config` for libdisplay-info: use `PKG_CONFIG_PATH=~/Documents/Mesmerize/upstream/libdisplay-info-0.3-prefix/lib/pkgconfig`
  (the system one is 0.4.0; cosmic-comp fails without the prefix).
- libcosmic's iced fork is a submodule (`upstream/libcosmic/iced`). Run `git submodule update --init --recursive`
  before the first build.
- Sandbox bash has no GPU or Wayland session. Run UI builds and tests on the desktop (`desktop: true`).
- Shot tool: `WAYLAND_DISPLAY=wayland-1 .../toolkit-three/bin/shot file.ppm` writes the whole 3840x2160 desktop,
  including private windows. Crop to the target and delete the full capture.
- Nested compositor test: `upstream/cosmic-hdr/packaging/arch-mesmerize/nested-cursor-test.sh` (kwin --virtual,
  Xwayland, cosmic-comp with a private config, pointer injected by `eipointer` over libei).

## Known limits

- iced `Event::CursorLeft` and `CursorEntered` are the only hints a surface lost the pointer; the mouse button
  state is not in the event. A widget cannot tell "released outside" from "still held outside". The fix belongs
  in the compositor (implicit grab), not in the widget.
- Preview lenses: a lens larger than its surface shows no rim. Keep lens size below the surface.
