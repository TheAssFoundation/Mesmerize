# mesmerize-cosmic-hdr 1.12.0+hdr1.mz8

The HDR compositor Mesmerize runs is [cosmic-hdr](https://github.com/FisiFla/cosmic-hdr) by FisiFla (COSMIC's
compositor, smithay and settings with HDR; GPL-3.0-only, the smithay part MIT) plus the commits below. They
are kept here as patch series, one folder per cosmic-hdr branch, so that upstream can take any of them with
`git am` and so that Mesmerize needs no fork of cosmic-hdr.

| Folder | Applies on cosmic-hdr branch (commit) | What |
|---|---|---|
| `smithay/` | `smithay/hdr` (4180cb02) | an out-of-bounds SHM buffer is refused instead of asserting (the assert took the whole compositor down); a VRR toggle is tested with the kernel instead of assuming HDMI needs a modeset |
| `cosmic-comp/` | `comp/hdr` (c2cba4ad) | cursor theme fix; KMS VRR state notification ordering; VRR pacing of the desktop and of static fullscreen windows; Automatic VRR refused only with a reason |
| `cosmic-settings/` | `settings/hdr` (7946b8b1) | one fractional scale control (50–300 %); Appearance: GTK, KDE and Qt apps beside COSMIC, compact section |
| `top/` | `main` (8a5313f8) | Arch packaging (`packaging/arch-mesmerize`), nested UI test tools, live VRR check |

`PKGBUILD` is the one the installed package was built from (in a cosmic-hdr checkout that has these commits).
Tested on one machine (RX 9070 XT, RADV, 4K 120 Hz HDMI TV with VRR). The SHM fix has not been exercised by
a real bad client since it was installed; the other changes are in daily use.

Like cosmic-hdr itself, these commits were written with AI assistance. COSMIC's pull request rules do not
accept such content, so none of this is offered to pop-os.
