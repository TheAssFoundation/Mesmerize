# mesmerize-cosmic-hdr 1.12.0+hdr1.mz40-2

The HDR compositor Mesmerize runs is [cosmic-hdr](https://github.com/FisiFla/cosmic-hdr) by FisiFla (COSMIC's
compositor, smithay and settings with HDR; GPL-3.0-only, the smithay part MIT) plus the commits below. They
are kept here as patch series, one folder per cosmic-hdr branch, so that upstream can take any of them with
`git am` and so that Mesmerize needs no fork of cosmic-hdr.

| Folder | Applies on cosmic-hdr branch (commit) | What |
|---|---|---|
| `smithay/` | `smithay/hdr` (4180cb02) | an out-of-bounds SHM buffer is refused instead of asserting (the assert took the whole compositor down); a VRR toggle is tested with the kernel instead of assuming HDMI needs a modeset; tearing page flips |
| `cosmic-comp/` | `comp/hdr` (c2cba4ad) | cursor theme fix; KMS VRR state notification ordering; VRR pacing of the desktop and of static fullscreen windows; Automatic VRR refused only with a reason; Mesmerize glass: lens on blurred surfaces (values from the store `net.mesmerize.Glass`), glass behind desktop widgets (eww), the pointer is drawn into the frame by default, because the HDR cursor plane cut it off at the bottom (`cursor_plane = true` in the store puts it back on the plane), widgets tinted like COSMIC's own glass containers (so Glass opacity applies to them), a shadow under every glass surface (panels, docks, popups, widgets; store key `shadow`) that goes away with a hidden panel, the same setting for window shadows, tiled windows included, Reveal (`reveal`) fades blur, lens, tint and shadow together, a glass body for the Mineral Kite pointer (default arrow of the `MineralKiteMesh` theme only; `cursor_glass = false` turns it off), and the 44 still materials of Mineral Glass (store key `material`; `src/backend/render/shaders/materials`, imported unchanged but for what GLSL ES 1.00 lacks) |
| `cosmic-settings/` | `settings/hdr` (7946b8b1) | one fractional scale control (50–300 %); Appearance: GTK, KDE and Qt apps beside COSMIC, compact section; Process protection page; scale as a dropdown (50–200 % in 10 % steps) |
| `top/` | `main` (8a5313f8) | Arch packaging (`packaging/arch-mesmerize`), nested UI test tools, live VRR check |

`PKGBUILD` is the one the installed package was built from (in a cosmic-hdr checkout that has these commits).
To build from this repository alone: `scripts/build-hdr-from-patches.sh OUTDIR` (fetches the four upstream branches at the
revisions in `packaging/series.tsv`, applies these series, checks the resulting trees, runs makepkg in RAM).
Unfinished work that is not in any build is kept in [`wip/`](wip).
Tested on one machine (RX 9070 XT, RADV, 4K 120 Hz HDMI TV with VRR). The SHM fix has not been exercised by
a real bad client since it was installed; the other changes are in daily use.

**One login entry.** Since mz8-2 this package ships no login entry of its own. The entry "Mesmerize" of
`mesmerize-cosmic-session` (1.12.0.mz4 and later) runs `start-mesmerize`, which starts this compositor when
the package is installed and the stock one otherwise. HDR itself is off until it is switched on in Settings,
and the switch is only offered for a display and port that can do HDR. mz8-2 on the reference machine is the
mz8-1 package repacked without the entry (binaries unchanged); the `PKGBUILD` here produces the same layout.

## Licences and credits

- cosmic-hdr: © FisiFla and contributors, GPL-3.0-only; its smithay part MIT. <https://github.com/FisiFla/cosmic-hdr>
- cosmic-comp, cosmic-settings: © System76, GPL-3.0-only. <https://github.com/pop-os>
- smithay: © the Smithay contributors, MIT. <https://github.com/Smithay/smithay>
- Auto HDR (cosmic-comp 0018, cosmic-settings 0006, since mz18): optional brighter highlights for SDR games and video on an HDR output, from the inverse of Report ITU-R BT.2446-1 Method A applied above middle grey; settings store `net.mesmerize.AutoHdr`. Audit, method, checks and limits: `docs/AUTO-HDR.md` in the patched source. Gamescope (BSD-2-Clause) and libplacebo (LGPL-2.1-or-later) were read and compared numerically; no code of theirs is included.
- Labradorite's live sweep (cosmic-comp 0019, since mz19): the flash travels by itself, store key `sweep`, default on; the switch is in the Mesmer Glass applet. Behaviour as in Mineral Glass, code written anew (its clock is AGPL).
- Jade, patina, marble and labradorite are drawn once into textures (cosmic-comp 0020 and 0021, since mz20) instead of being worked out for every frame, the other stones read their noise from a table, the glass pointer has the chosen material, and refraction ends at 0.2 (above it the bend reaches past the rim).
- The lens follows the outline of the window (cosmic-comp 0027, since mz24): depth below the outline decides how much is enlarged, refraction points along the outline's normal, and what would lie beyond the display is mirrored. Store keys `magnify` (0.5 to 2, default 2; fixed at 2 from mz24 to mz27) and `refraction` (0 to 0.3). Since mz28 (cosmic-comp 0034) the enlargement begins inside the bevel, because it pulls the other way and hid the refraction, and the stones bend the backdrop like clear glass. Solid stones (granite, basalt, malachite and the like) let nothing through and show neither.
- Every shape of the MineralKiteMesh pointer theme is glass (cosmic-comp 0028, since mz25), not only the arrow: outline and thickness are read from the picture, whose colour is reduced to its relief. A copy that a GTK 3 or X11 program sends is recognised by its pixels and drawn from the theme. Its outline is drawn dark over light backgrounds and bright over dark ones (cosmic-comp 0029, since mz26). Other themes and pointers a program draws itself are left alone; `cursor_glass=false` turns it off.
- A panel that asks for more padding than it is wide, for a moment while it starts, no longer ends the session (cosmic-comp 0030 to 0032, since mz27; the shadow under glass got a negative width).
- Settings > Panel or Dock > Applets: the middle section is called System tray, says what it does, and has the switch "Open from one button" (cosmic-settings 0010 to 0012, since mz27; needs mesmerize-cosmic-panel).
- Frame pacing (cosmic-comp 0023, since mz23) follows pop-os/cosmic-comp#2797 (skygrango) and #1549 (Ian Douglas Scott); tearing (cosmic-comp 0026, smithay 0003) follows Smithay #1325, #1948 and #2276. Check them without touching the display: `tools/kms-guest-test.sh` in the patched source.
- VSync (cosmic-comp 0054, cosmic-settings 0023, since mz40): one switch in Settings > Displays. On, every program is shown one new picture per refresh of the display, whatever it asks for (immediate, mailbox, X11 without waiting), so nothing draws thousands of pictures that are never seen. Off, nothing is held back.
- Frame generation (cosmic-comp 0052, since mz40): a switch in Settings > Displays > Auto FSR; `mesmerize-auto-fsr` 0.3.0 makes the pictures between two of the game's own.
- `cosmic-hdr try on|off` (cosmic-comp 0053, since mz40): switches HDR and has cosmic-osd ask whether to keep it; no answer in 15 seconds goes back. Settings, the panel applet and the desktop widget all use it.
- A program that starts in the tiling layout on an otherwise still desktop no longer freezes at its first picture (cosmic-comp 0055, since mz40-2): the wait for its new size ends after 300 ms also when nothing else happens.
- X11 windows are told the size of their frame before they are mapped (smithay 0010, since mz40); without it Java windows could stay blank in a tiled layout.
- The material shaders come from Mineral Glass (GPL-3.0; with work adapted from MineralGL and OpalGL by LucipurrsDad).
- The patches in this folder carry the licence of the file they change. Offered to cosmic-hdr in
  [FisiFla/cosmic-hdr#1](https://github.com/FisiFla/cosmic-hdr/issues/1).

Like cosmic-hdr itself, these commits were written with AI assistance. COSMIC's pull request rules do not
accept such content, so none of this is offered to pop-os.
