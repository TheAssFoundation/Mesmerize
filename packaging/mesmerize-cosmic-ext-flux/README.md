# mesmerize-cosmic-ext-flux

Flux (video wallpapers for COSMIC) by franz-net, GPL-3.0-only: https://github.com/franz-net/cosmic-ext-flux
Built from upstream commit cc9897d with nine patches of ours.

`0001-…patch` (written with AI assistance; offered upstream: https://github.com/franz-net/cosmic-ext-flux/issues/28):

- The daemon crashed on every display scale change: the decode size changes while a frame of the old size
  is still in the shared buffer and in the cross-fade snapshot, and the fade stretched it with the new size
  (`index out of bounds` in `copy_row_lut`, 11 restarts in one test on 2026-12-23).
  Now every reader checks a frame against the size it is used with (`frame_fits`).
- The cross-fade started its clock when the source was switched, before the new video had a frame, so it
  blended the old picture with itself and then jumped. Now the old picture is held until the first frame
  of the new source and the fade (eased) runs from there.

`0002-…patch` (pkgrel 5, written with AI assistance, offered upstream in the same issue):

- During a cross-fade every frame callback (120 a second on a 120 Hz display) blended a full picture with
  a scalar loop and committed a full-size buffer, which the compositor then uploaded: the desktop slowed
  down for the length of the fade and the fade itself stuttered. Now a step is drawn for each new video
  frame and otherwise at most every 16 ms, nothing is redrawn while the new video has no frame yet, and
  the blend runs vectorised on four threads (4K: about 1.5 ms on the reference machine, was 13 ms and more).

`0003-…patch` (pkgrel 6, written with AI assistance, not offered yet):

- The applet is built with a newer libcosmic (3479b2f, the one the Mesmer Glass applet uses), which asks the
  compositor to blur behind an applet's popup when the theme has frosted applets on. The popup was the only
  one on the panel without glass. Two calls follow the new API; `Cargo.lock` carries the rest.

`0004-…patch` (pkgrel 7, written with AI assistance, not offered yet):

- With tiling on, a single window fills the screen without being maximized, and the video played on behind it.
  New switch "Pause with only one tiled window" (on by default, D-Bus `SetPauseOnSingleTile`):
  one tile pauses, two or more play. Windows stacked in one place count as one tile.
- Only windows on the workspace that is shown count, and minimized ones do not. Before, a fullscreen window on
  another workspace paused the wallpaper on this one.
- Closing the only window while it was fullscreen left the wallpaper paused, because the window was still in the
  list when the player looked.

`0005-…patch` (pkgrel 8, written with AI assistance, not offered yet): the applet leaves quietly when the panel is gone
(logout); before, reporting the lost display on the closed log pipe aborted it, with a core dump each time.

`0006-…patch` (pkgrel 10, written with AI assistance, not offered yet):

- The last picture is kept on the disk every 30 minutes instead of every 10 seconds. On a 4K screen one picture is
  about 15 MB, which came to about 5 GB an hour of writing.
- For the login screen: `--source FILE` plays one video without reading or writing the user's settings, `--publish FILE`
  keeps its position in a file, `--at FILE` starts at such a position, `--remember FILE` notes which video was last played.

`0007-…patch` (pkgrel 11, written with AI assistance, not offered yet): a video starts again without a pause. Its last picture is
followed by the first one on time (17 ms at 60 pictures a second; it was 25 to 37 ms). GIFs loop as before. Short loops need this.

`0008-…patch` (pkgrel 12, written with AI assistance, not offered yet): the graphics card turns the pictures into the display's colours
and the compositor reads them there. 4K 60 with 10 bits: 95 % of a processor thread and 17 pictures a second before, 1.5 % and 60 now.
Without VA-API the processor does it on four threads.

`0009-…patch` (pkgrel 13, written with AI assistance, not offered yet):

- A cross-fade of two playing videos. The next one gets ready beside the one that plays; then both play, and the compositor makes the
  old one, on top, transparent. No picture is copied or mixed by the processor. Kron Shuffle gives Flux the next video early, so that
  the old one is at its end when the fade is.
- The popup has a switch and a length from 0 to 2 seconds. D-Bus: `SetCrossfade` (milliseconds, 0 is off), property `Crossfade`.
- Mends pkgrel 12, whose fades were sheared at widths the graphics card does not like (2743, which is 4K at 140 %).

`0010-…patch` (pkgrel 14, written with AI assistance, not offered yet): the popup's sliders are wide enough to be used.

Tests: `tests/matrix.sh` (1080p and 4K, each at 100 % and 200 %, and 4K at 140 %; look at sheet.jpg), `tests/hard.sh`.

Build: `bash scripts/build-package.sh mesmerize-cosmic-ext-flux` (runs the daemon's tests).

Not in makedepends here: `wayland-protocols` (upstream AUR recipe lists it; the build does not use it, the protocol files come with the crates).
