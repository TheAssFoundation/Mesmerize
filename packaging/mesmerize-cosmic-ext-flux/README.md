# mesmerize-cosmic-ext-flux

Flux (video wallpapers for COSMIC) by franz-net, GPL-3.0-only: https://github.com/franz-net/cosmic-ext-flux
Built from upstream commit cc9897d with one patch of ours and the 2 s cross-fade the maintainer prefers.

`0001-…patch` (written with AI assistance; offered upstream, see the issue linked in SESSION.md when filed):

- The daemon crashed on every display scale change: the decode size changes while a frame of the old size
  is still in the shared buffer and in the cross-fade snapshot, and the fade stretched it with the new size
  (`index out of bounds` in `copy_row_lut`, 11 restarts in one test on 2026-12-23).
  Now every reader checks a frame against the size it is used with (`frame_fits`).
- The cross-fade started its clock when the source was switched, before the new video had a frame, so it
  blended the old picture with itself and then jumped. Now the old picture is held until the first frame
  of the new source and the fade (eased) runs from there.

Build: `bash scripts/build-package.sh mesmerize-cosmic-ext-flux` (runs the daemon's tests).

Not in makedepends here: `wayland-protocols` (upstream AUR recipe lists it; the build does not use it, the protocol files come with the crates).
