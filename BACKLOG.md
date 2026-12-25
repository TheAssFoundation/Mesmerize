# Mesmerize backlog

Everything that is open, unverified or only partly done. An item leaves this list only when it has been checked, and
the check is named. Newest reconciliation: 24 December 2026 (against the repository, the installed packages listed in
the README milestone, and the maintainer's session notes).

Status words: **open** (not started or not finished), **unverified** (built or installed, not yet seen working where it
matters), **blocked** (waiting on something named), **decision** (needs the maintainer's choice).

## Repository and source preservation

| Item | Status | Detail |
|---|---|---|
| The HDR recipe's source pins and the newest packaging commit | open | The recipe builds the packaging commit of patch 0014 (`_top`), while the top series has 21 patches; `scripts/hdr-source.sh` follows the recipe. Whether the newest packaging commits build as `_top` is untested. |
| Uncommitted compositor work: implicit pointer grab for the HDR compositor | open | Saved as [`packaging/mesmerize-cosmic-hdr/wip/`](packaging/mesmerize-cosmic-hdr/wip) (two uncommitted diffs). Not built, not tested, not part of any package. Finish and move into the numbered series, or drop. |
| Uncommitted packaging edits in cosmic-hdr (two login entries, `pointer-trace.sh`) | decision | Saved in the same `wip/` folder. The two-entry login idea was replaced by the single "Mesmerize" entry; keep `pointer-trace.sh`, drop the rest? |
| `mesmerize-cosmic-settings-daemon` mz4 cannot be built from this repository | open | The installed mz4 needs a patched libcosmic through a local path. Sources are tracked and verified (`cosmic-settings-daemon`, `libcosmic` in `packaging/series.tsv`); the PKGBUILD in the repository is still mz3. Needs a PKGBUILD that applies the libcosmic patch during the build. |
| `mesmerize-iced` patch (slider keeps the drag outside the surface) | open | Tracked and verified as a patch on pop-os/iced; no package applies it yet. |
| `mesmerize-cosmic-comp` patches (implicit pointer grab for the stock compositor) | open | Tracked and verified; no PKGBUILD. The stock compositor is not what the session runs when the HDR package is installed. |
| `mesmerize-cosmic-terminal` mz3: numbered command output (OSC 133 marks) | unverified | Installed 24 December 2026. Package tests pass and the numbers were seen in a nested session; scrolling, copy and paste with numbers, performance and scrollback trimming are not checked on the real desktop. |
| `mesmerize-readline` series is not in `packaging/series.tsv` | open | Its upstream checkout lives outside this repository, so `verify-patches.sh` does not check it. The patch and its tests are tracked. |
| Component checkouts show as modified in `git status` | by design | The repository records the upstream pins (`docs/epoch-1.12.0-pins.txt`); working checkouts sit on patched branches. Never commit a component pointer that upstream does not have: `scripts/prepare-rustoleum.sh --check` catches it. |
| GitHub rules that block force-pushes and tag changes | see evidence | Rule set on the repository; the maintainer can lift it in the repository settings when a deliberate rewrite is wanted. |
| CI on GitHub | open | No workflow runs. `scripts/verify-patches.sh --fetch` and `scripts/test-maintenance.sh` are the candidates. Upstream's workflows are kept, inactive, in `docs/upstream-github/`. |
| `iced-glass-tester`, `Documents/MesmerWidget`, `Documents/MesmerPaper` | decision | Untracked folders in the maintainer's checkout (a shader test app with a 941 MB build folder; two near-empty folders). Track the tester's source, move it to its own repository, or leave local? |
| `FILETREE.md`, `SESSION.md` | by design | Kept local (they hold machine-specific notes). The public equivalents are this file, `HISTORY.md` and the README. |
| Flux patches offered upstream | waiting | Both patches reported on 24 December 2026: [franz-net/cosmic-ext-flux#28](https://github.com/franz-net/cosmic-ext-flux/issues/28). Waiting for the author. |

## Desktop

| Item | Status | Detail |
|---|---|---|
| HDR cursor plane cuts the pointer off at the bottom | open | Cause not found. Workaround in use: the pointer is drawn into the frame. Reported: [FisiFla/cosmic-hdr#2](https://github.com/FisiFla/cosmic-hdr/issues/2). |
| Menu and tooltip flicker ("import for wrong devices" in the journal) | open | Not reproduced, not fixed. |
| Compositor crash fix for out-of-bounds SHM buffers | unverified | Installed; no bad client has exercised it since. |
| Shadow under the panel and widgets; Reveal | verified | Seen working on the real desktop by the maintainer, 24 December 2026 (mz15). |
| Window shadows follow the Shadow setting, tiled windows included; a hidden panel leaves no shadow behind (mz16) | unverified | Reported 24 December 2026. Reproduced and fixed in a nested session with the real panel; not yet seen on the real screen. Not tested: stacked windows, the overview, resizing and swapping tiles, 150 % scale. |
| Mesmer Glass applet without its test preview (0.2.2) | unverified | Seen in a nested session; the panel loads it at the next login. |
| Taskbar hover previews, glass pointer, widget tint (mz14, applets mz1) | unverified | Tested nested only: not on the real screen, not with many windows or a side panel, pointer glass not at 150 % scale. |
| Mineral Glass materials in the compositor: the 44 still ones (mz17, applet 0.3.0) | unverified | Requested 24 December 2026. All 44 compile and draw on the RX 9070 XT, differ from each other, keep text readable in both themes, and cost 0.3 to 4.2 ms for a whole 4K screen; picking them in the applet was seen in a nested session. Not yet seen on the real HDR screen. |
| Labradorite's live sweep with a "Play sweep" switch in Mesmer Glass (mz19, applet 0.3.1) | unverified | Requested 24 December 2026; the maintainer wants only the switch, no speed or colour sliders. Nested: it plays by itself on an idle desktop (about 0.3 to 0.55 s CPU and 0.21 s GPU per 10 s at 1280x800), costs nothing when off or with another material, and the switch works both ways. Not yet seen on the real HDR screen with VRR pacing. |
| Jade, patina, marble and labradorite cheaper to draw (mz20) | unverified | Requested 24 December 2026. The pattern was worked out for every pixel of every frame; now it is drawn once into textures. 4K layer on the RX 9070 XT: jade 4.44 to 0.68 ms, patina 3.81 to 0.55, marble 2.84 to 0.58, labradorite 2.27 to 0.60; most other stones 0.1 to 0.7 ms less through a noise table. Baked and direct pictures agree (mean difference under 0.002). Seen nested at 100 and 150 %. Not yet measured on the real HDR screen. |
| The glass pointer shows the material chosen in the picker (mz21) | unverified | Requested 24 December 2026. All 44 materials drawn and cut to the arrow on the GPU; seen nested. Labradorite's pointer flashes at every angle of the sweep (measured at 21 angles). LiquidGL as before; the default arrow only, other pointer shapes keep the theme's picture. Not yet seen on the real screen. |
| The Flux applet's popup uses the desktop's glass (Flux pkgrel 6) | unverified | Requested 24 December 2026 (the only one the maintainer found missing). Its libcosmic was older than frosted popups. Seen nested with labradorite, marble and obsidian. |
| Refraction limited to 0.200 (mz20, applet 0.3.2) | unverified | Requested 24 December 2026: above it the frame is clipped and titles and edges distort. The slider ends there and the compositor clamps a larger stored value. |
| Rebrand: COSMIC names and logos the user sees become Mesmerize and Assle | unverified | Requested 24 December 2026, after reading System76's trademark policy (it does not ask anyone to carry the mark). Accepted when: no app name, menu, About page, Settings text, icon-theme or color-scheme name on the installed desktop says COSMIC; the Assle logo is on the brand spots (App Library button and icon, setup app); licences, authors and source stay. Internal ids (`com.system76.*`, `cosmic-*` commands, config paths, D-Bus and `XDG_CURRENT_DESKTOP`) stay: apps, applets and saved settings depend on them. **Installed 25 December 2026** (applications, Settings, Files, Terminal, applets, icon theme, hdr mz21-2) and seen in a nested session; not yet seen on the real desktop after login. How and why: `packaging/mesmerize-branding/README.md`. Open: package names with `cosmic` in them, the login screen (own item), hidden search words of two applets. |
| Stock COSMIC wallpapers removed; free modern art instead | unverified | Requested 24 December 2026 ("remove those stock cosmic wallpapers and download royalty free modern art"). Accepted when: none of the stock pictures is installed, the new ones are public domain or CC0 with their source recorded, and Settings, theme bundles and the default background use them. **Installed 25 December 2026**: 18 paintings (`packaging/mesmerize-artwork/PAINTINGS.tsv`); seen nested, not yet on the real desktop. |
| Slime, Riptide and Retro (animated materials) | deferred | Held back by the maintainer, 24 December 2026. They need steady redrawing that fits the VRR pacing, and their files are AGPL-3.0. |
| Native Auto HDR (SDR games, video and applications expanded into the display's HDR headroom; mz18) | unverified | Requested 24 December 2026 (brief "Mesmerize — Native Auto HDR", 8 sections). Built and qualified in isolation, then installed on the maintainer's approval (24 December, 11:17); live after the next login, off until switched on. Done and checked: one implementation in the compositor's surface shader (inverse of BT.2446-1 Method A above middle grey) with an f64 reference; HDR content, SDR outputs, captures and glass never expanded; scope, per-application choices, wallpaper switch, live settings; Auto HDR section in Settings > Displays; +0.09 ms per full-screen 4K surface on the RX 9070 XT; pattern through the pipeline compared with plain SDR and ports of Gamescope's and libplacebo's curves (113 checks pass, 1 labelled limit); real compositor and clients nested, 15 of 15. **24 December, 22:20: the maintainer saw it working on the TV after login ("really good on the wallpapers"); an observation by eye, not a measurement. The measured live checks below stay open.** **Open, all needing the build on the real HDR output:** live frame times, GPU/CPU use, memory and power at 4K 120 Hz VRR; game performance; HDR switching, suspend and resume, second monitor, wallpaper cross-fade; glass over expanded video seen by eye; Gamescope and libplacebo as running programs; integrated graphics; luminance at the panel (needs a colorimeter). Evidence: `dist-local/auto-hdr/review.html`; method and limits: `docs/AUTO-HDR.md` in cosmic-hdr. |
| Glass lens on a real frosted surface | unverified | Seen nested only. |
| Automatic VRR (compositor mz6 and later) | unverified | No recorded live check of the three VRR modes on the TV since it was built. |
| Process protection | unverified | Not tested in a virtual machine (every component, only user input disables it). |
| Clipboard history: Super+V, start at login, images | unverified | Copy surviving the source app and the history popup were seen working. |
| Login screen | open | Placeholder SDDM theme; the Mesmerize login screen (same clock, glass pane) is not started. Real login screen unverified. |
| HDR switch revert timer | open | Not built. |
| Recovery page in Settings, safe mode, restart-on-hang, session preservation across a compositor restart | open | Not built. |
| `cosmic-files-applet` panic "Create pixel map" during a scale change | open | The supervisor restarts it; `mesmerize-cosmic-files` mz2 fixed the same fault for desktop icons only. |
| Mesmer Glass store read by the eww widgets and the cursor theme | open | The compositor reads it; the others do not yet. |
| Game-side VRR pacing option | open | Decided as a later, separate option. |
| Desktop basics: Wayland protocols games and browsers expect (`wp_fifo_v1`, `wp_commit_timing_v1`, `wp_tearing_control_v1`, `xdg_toplevel_drag_v1`, toplevel icon, bell, tag) and system services (firewall, firmware and disk-health timers, password store test, GameMode, printing, input method, screen reader) | open | Requested 24 December 2026 after a check of the machine. Not started; written up as a handoff: `~/Documents/to-do tasks/Mesmerize-Handoffs/HANDOFF Desktop Basics.md`. Accepted when each protocol is offered and used by a real client without disturbing VRR pacing, and each service is on through a package, with the maintainer's choices recorded. |
| Video wallpaper inside COSMIC Settings | decision | Probably superseded by Kron Shuffle with Flux. |

## Verified in this reconciliation (24 December 2026)

- The repository is standalone on GitHub (not a fork); local and remote `main` are the same commit; the upstream history is an ancestor of `main`.
- 13 patch series apply to their recorded upstream revisions and reproduce the exact source trees of the maintainer's checkouts (`scripts/verify-patches.sh`).
- The four cosmic-hdr series rebuild from GitHub alone (`scripts/hdr-source.sh`).
- The retired upstream scripts refuse to run; `scripts/release-tag.sh` refuses every unsafe case in a fixture (`scripts/test-maintenance.sh`, 30 checks).
