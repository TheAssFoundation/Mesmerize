# Mesmerize session log

## 2027-01-02 01:45 EST · MMODE: Mesmer Mode, jobs 0 to 4 (built and tested, NOT installed)
- packaging/mesmer-mode 0.1.0 (service, command, GameMode's place), compositor patch wip/games (mz47), Settings > Games (0035, mz12), desktop-basics 0.1.3, tuning 0.3.1.
- Install: `bash dist-local/mesmer-mode-install/install.sh`, then log out and in. Back: undo.sh there. install.sh refuses when somebody has put a newer compositor or Settings into the desktop package in the meantime: then repack on top (repack-hdr.sh) and write SHA256SUMS again.
- Tests: packaging/mesmer-mode/README.md. VM: LOGINS=20 tests/vm/run.sh PACKAGES OUT as a desktop command in a capped scope. Private desktop: windows.sh, signal.sh (desktop commands), settings/run.sh (bash private_net).
- Learned: a scope needs Delegate=true for its game to keep its own groups; libcosmic's dropdowns and switches have no names for a screen reader, buttons do; the CachyOS build of a package in pacman's cache does not install here any more, the undo uses Arch's own.
- Committed here but not pushed: Settings 0035 and wip/games, because they stand on the Backups page (0034) and readable-tabs, which are not pushed either.
- Next: owner installs; then MMODE-DONE with the owner there; then LINEICON.

## 2027-01-01 14:05 EST · FILES37: view and sort buttons, and a limit for the trash (Files mz9, desktop 1.74)
- packaging/mesmerize-cosmic-files/0007: header_menu in src/menu.rs (shared with the dialogs), src/trash/trim.rs, two settings (trash_auto, trash_min_free). Timer mesmerize-trash.timer; what it deleted: journalctl --user -u mesmerize-trash.
- It adds up the sizes of what it deletes and never asks the drive again in the same run: btrfs reports freed room late. Unreadable settings = nothing is deleted.
- Tests: in the package build (trash::, tab::); the real program on a pretend drive: `unshare -rm`, tmpfs mounted with the source name /dev/pretend, private HOME. Pictures with upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh; its windows show the REAL second drive and its trash: click nothing there.
- Next: owner's look.

## 2027-01-01 13:10 EST · UPDWIN1: the update window (mesmerize-updater 0.1.0, mesmerize-update 0.3.0 installed)
- New packaging/mesmerize-updater (own package, not in the desktop package). Steps 1 and 2 of the handoff; nothing installs by itself. The terminal tool prints the same as before.
- Tests: tests/scenarios.py (runs in the package build), tests/desktop/run.sh (private_net; CLIENT=tray.sh for the icon), tests/system/run.sh PK OUT image cut off clean (desktop command in a capped scope, packages in PK). Builds: updater with build-package-sandbox.sh, mesmerize-update with build-package.sh as a desktop command (its test needs nested bwrap, which the sandbox refuses).
- Learned: an empty `files` record is right for meta packages; on btrfs a cut without a sync rolls everything back, so a power cut test must sync first; no program starts while glibc is exchanged, so a test needs one that stays loaded; finishing at boot breaks logins without one more restart.
- Next: 8 Jan `/usr/lib/mesmerize-updater/updaterd decisions` (reminder set), then UPDWIN1-AUTO, -SHUTDOWN, -DEFAULT. Back: dist-local/updater/undo.sh.

## 2026-12-31 08:32 EST · MWID36: Mesmer Widgets is an application of its own (installed, desktop 1.61, pushed)
- Source now in ~/Documents/mesmer-widgets = github.com/TheAssFoundation/mesmer-widgets (was eww-edit-mode), tag v0.8.0. widgets/, packaging/mesmerize-eww and packaging/mesmerize-widgets are gone here; packaging/mesmer-widgets pins a commit of the new repository (_commit). To ship a change: commit and push there, set _commit and pkgrel here, build-package-sandbox.sh, desktop-local.sh.
- Engine by hand: /usr/lib/mesmer-widgets/mesmer-engine -c /usr/share/mesmerize/widgets ping|state (there is no /usr/bin/eww any more).
- Tests: in mesmer-widgets/frontend with MESMERIZE_REPO and MW set, tests/desktop/bench.sh OUT tests/desktop/run.sh (private_net).
- Owner confirmed CRATE36-MENU ("10 of 10"). eww upstream is no longer followed. NOT pushed: 84dc73f3f (BELL31) and records.
- Next: owner's look at the widgets and the AssCode card; CRATE-FRONT (idea); WGT31-WEDGE.

## 2026-12-31 07:56 EST · CRATE36-MENU: boxes from the Super menu (installed, desktop 1.59, pushed 9d7f4fa5f)
- Middle click in the Super menu starts a program in a box and puts it on the crates widget; right click has "Open in a box" and the Internet switch; the widget's settings explain it. crate 0.1.0-12, menu 0.1.0-3, widgets 0.7.0-28.
- Test: dist-local/open32/run.sh NAME PW PH SCALE 70 menu.sh with INSTALLED=1, EIKEYS=dist-local/open32/eikeys-btn (middle, right), private_net; LIST=sizes.steps for the sizes.
- Owner confirmed TEXTOPEN31. NOT pushed: 84dc73f3f (BELL31) and the records after it; owner's click on the AssCode card owed, then git push origin main.
- Next: owner logs out and in once (never-stack list), tries the menu and the AssCode card; then WGT31-WEDGE (lead: a hanging bwrap picture helper).

## 2026-12-31 07:32 EST · TEXTOPEN31, OPENWITH31, STACKLIST31, CRATESHIP31, EWWUP31 (installed, desktop 1.58)
- Files mz8, HDR mz45 (compositor + never-stack), Settings mz10 (patch 0032), crate 0.1.0-11 (now inside the desktop package), eww 0.6.0-4, widgets 0.7.0-27. Pushed as 1e480a594.
- NOT pushed: 84dc73f3f (Notification Bell, BELL31) waits for the owner's click test; so the BACKLOG and SESSION changes after it are local too. After the test: git push origin main.
- Tests: dist-local/open32/run.sh NAME PW PH SCALE SECONDS [client] (private_net): dbl.sh = double click per file type (LIST=types.sh), drop.sh = drops on the widget; dist-local/auto-stack/run.sh with never.scen, yard-focus.scen, never-settings.scen.
- eww offer: https://github.com/elkowar/eww/issues/1469. Back to 1.57: dist-local/desktop-local/build-57-install.sh (not tried).
- Next: owner logs out and in and looks; then CRATE36 (crate in the Super menu).

## 2026-12-31 06:10 EST · CRATENAME31: the crate window is called Crate Yard (crate 0.1.0-10, desktop 1.56 installed)
- Owner confirmed the bigger message text and the copy button (CRATECOPY31).
- Next: crate sign-off by the owner, then CRATE36 (crate in the Super menu).

## 2026-12-31 05:59 EST · CRATECOPY31: crate message line readable and copyable (crate 0.1.0-9 installed)
- packaging/mesmerize-crate/crate-app; pictures dist-local/crate31/copy-*.png.
- Next: owner says whether crate as a whole is signed off (then CRATE36, crate in the Super menu).

## 2026-12-31 05:16 EST · OPEN31: menu packaged, one Settings series, crate and widget checks done (installed, desktop 1.55)
- Settings patches live only in packaging/mesmerize-cosmic-hdr/cosmic-settings (0001-0031, tree eef0d95ab00e, recorded in series.tsv); packaging/mesmerize-settings links to them. Never build Settings from plain diffs: that is how three features got lost on 30 Dec. Local checkout fast-forwarded to 5d2a51e7f; its old loose edits (same content) are in its git stash.
- mesmerize-menu is a part of the one desktop package; desktop-local.sh no longer needs --drop.
- Tests: dist-local/settings31/fresh-run.sh (new user's desktop), dist-local/crate31/run.sh (crate window, widget, Brave's bar). bash with private_net.
- Back to 1.53: dist-local/desktop-local/build-53-install.sh, then put dist-local/settings31/owner-overrides-before/ back.
- Next: owner looks (Super, Settings > Window management, crates widget) and signs crate off or not. The next release needs a full mesmerize-cosmic-hdr build from recipes.list (Settings commit updated; compositor commit and version not).

## 2026-12-31 04:30 EST · ALTTAB32: our own Alt+Tab, a carousel of live cards (installed, desktop 1.53)
- packaging/mesmerize-switcher (new), settings-daemon package mz5-2 points Alt+Tab and Super+Tab at it and depends on it. User unit mesmerize-switcher.service, started by graphical-session.target.
- Tests: dist-local/alttab32/run.sh NAME PW PH SCALE steps-*.txt N (private_net; SWITCHER=binary, MORE_SEED for the shortcut file; eikeys-hold holds keys down). timing.py reads a WAYLAND_DEBUG log.
- Found: cosmic-comp answers a window copy at once and counts changes since the last copy only (age 1), so one buffer per window and our own pace. Build packages with CARGO_TARGET_DIR unset.
- LOGO31-TEXT: Assle pictures and slogans removed, pushed as bf0d4e41c.
- Next: owner tries Alt+Tab; LAUNCH31-PKG (package the menu).

## 2026-12-31 03:57 EST · MENU36: the launcher is resized by dragging its border
- packaging/mesmerize-menu; live from the next Super press (the command is a link to it). Tested nested at five screen sizes, dist-local/menu36/run.sh NAME PW PH SCALE LW LH (private_net). 15 unit tests.
- Next: owner tries it with the real mouse; ALTTAB31; LAUNCH31-PKG (python-cairo is needed by the menu now).

## 2026-12-31 03:14 EST · LOGO31: the green glass is the Mesmerize logo (installed, desktop 1.50)
- Cut out with packaging/mesmerize-branding/make-logo.py; icon swapped in the two built parts, no compile. Seen on the live taskbar. Evidence: dist-local/logo31/review.html. Undo: dist-local/desktop-local/undo.sh.
- Owner confirmed LAUNCH31 (Super key, panel icon).
- Pushed as 0df5201ab, alone; the 10 earlier crate and widgets commits stay local (their mouse checks are owed).
- Next: owner decides on the Assle words in README and CONTRIBUTING (LOGO31-TEXT); AUR applets recipe at the next release.

## 2026-12-31 03:10 EST · LAUNCH31: Super key setting and panel icon open the Mesmerize menu
- User settings only, no package change; details and backup in BACKLOG.md (LAUNCH31). Panel button process checked up; Super and the click not yet tried by the owner.
- Next: owner's check; ALTTAB31 (Alt+Tab has no program since cosmic-launcher was removed); LAUNCH31-PKG (package the menu).

## 2026-12-31 00:25 EST · BTITLE31: browsers use the desktop's title bar by default (installed, desktop 1.35)
- mesmer-gtk 0.1.4: `browsers()` in `mesmer-gtk/system/mesmer-gtk`; removal in the install scripts of mesmer-gtk, `scripts/release-arch.py` and `packaging/release/foreign/pack.py`. Unit tests 6 of 6.
- Tested with real Firefox 162, Chromium 159 and Brave at 1080p and 4K (100 %), plus a user's own choice: `dist-local/browser-title/` (run.sh, driver.sh, review.html).
- Owner, 31 Dec: "tested working, push".
- Next: APPBTN31 (the panel's app library button aborts every minute); build mesmer-gtk from source for the next release.

## 2026-12-30 17:30 UTC · NCLK30: notification left click focuses the sending app; arch-update notice starts the update (nested-tested, not on the live desktop)
- Done: `packaging/mesmerize-cosmic-notifications/0003-notification-left-click-focus.patch` (on top of 0002), PKGBUILD `1.12.0.mz6`. New code in the cosmic-notifications checkout (`src/focus.rs`: focus through COSMIC's toplevel manager by desktop entry or app name; `src/arch_update.rs`: `gio launch arch-update.desktop`, once; `src/app.rs`: raw left press and release, 4 px click limit, activation guard, 30 ms settle so the close button's dismissal wins).
- Found: a left click on the notice's body text did nothing because the selectable text (NOTIF29) captured the press; a click on empty card space worked; window listing needed a short wait (first try listed 0 windows).
- Tests (nested private session, `dist-local/notif-click/run.sh`): text click focuses the sending window (twice); close button dismisses with no activation; drag does not activate; arch notice click starts `mesmerize-update` once. Clean clone of ec04a74 with 0001-0003: fetch --locked ok, unit tests 5 of 5. Evidence: `dist-local/notif-click/review.html`, `evidence/RESULTS.txt`.
- Not verified: the owner's live desktop; the `systemd-run --user --scope` path (desktop only; the test takes the fallback `gio launch`); the drag highlight in a picture.
- Owner's words: push main now (commit ecf7ecdbd and the 22 earlier commits, pushed: `681cab26e..ecf7ecdbd`; GitHub said branch protection was bypassed for it). Install now: `scripts/build-package.sh mesmerize-cosmic-notifications` (desktop, RAM, 2 min 17 s build, package tests 5 of 5), then `scripts/desktop-local.sh --drop=mesmerize-app-library,mesmerize-launcher <package>` (build-7, 1.7), then `pkexec bash dist-local/desktop-local/install.sh`: desktop 2026.12.29-1.6 -> 1.7, login screen unchanged. Installed `/usr/bin/cosmic-notifications` sha256 b27a60e7... = the tested package. Takes effect at the next login; the daemon running now is the old one.
- Release binary from the package passed the text-click focus test and the arch test (dist-local/notif-click/evidence/RESULTS.txt).
- BACKLOG.md still has other sessions' uncommitted rows; its NCLK30 row is in the working tree only.
- Next: owner's live check after the next login (click a notification from an open app; click "1 update available"). Undo of the install: `dist-local/desktop-local/undo.sh`.

## 2026-12-29 20:45 EST · REL29: Fedora 45 package tested and published; Ubuntu compiling; new processor (2 cores stay the owner's)
- Fedora: `mesmerize-desktop-2026.12.29-1.fc45.x86_64.rpm` on the release `mesmerize-2026.12.29` (with `.sha256`). Test 30 of 30 at 1080p, 4K and with SELinux enforcing: `dist-local/release/2026.12.29/test-fedora/run5*`; pictures `dist-local/release/rel29-pics/fedora-*.jpg`.
- Found and fixed on the way: rpm asked for its own library; panel needs `libwayland-server` at run time; `mesmerize-settings` missing from `recipes.list`; `COSMIC_HDR_TOP` override pointed at a commit without `cosmic-tk-defaults`; empty folders after removal; `build.sh` ended the whole run when a failed recipe's log had no error line; my test edit locked the session twice.
- The Fedora test uses SDDM's Wayland greeter (`sddm-wayland-generic`), as Fedora ships it. With the X11 greeter Xorg hung after 2 of 6 logouts (not Mesmerize's login screen; cause not found).
- RAM disk: `/dev/shm` is 31 GiB and shared with other chats' builds; it ran full twice. Rule used since: one system at a time, the build system image (7 GiB) is removed after packing (`podman rmi`, made again in a minute by `build.sh`), the test's image after the test (`foreign-guest.sh ... clean`).
- Owner's processor is a Ryzen 9 9950X3D (16 cores) since 17:20; owner: "save me 2 rest is for work". Compiles and guests here run with `CPUS=2-15,18-31 JOBS=28` and inside `systemd-run --user --scope -p AllowedCPUs=2-15,18-31`.
- These compiles ran as desktop commands because a container of another system cannot start in AssCode's sandbox (podman: cannot clone); everything is in RAM under `/dev/shm/mz-rel-*`, capped at 40 GiB.
- INST29: `scripts/boot-check.sh` after the restart of 17:20: all 14 parts ready, no failed units; core dumps only from Anvil's test drivers. The owner's word on the login is still open.
- Next: Ubuntu: `CPUS=2-15,18-31 JOBS=28 bash packaging/release/foreign/build.sh ubuntu dist-local/release/2026.12.29/ubuntu` (resumable), then `pack.sh ubuntu 2026.12.29 dist-local/release/2026.12.29`, `foreign-guest.sh ubuntu ...`, upload, README. Then REL29-SE (SELinux rule for the login screen's prepare call) if the owner wants it.

## 2026-12-30 01:00 · MENU30: launcher entries audit, KDE removed, Bark & Bake
- Audit and replay: dist-local/menu-audit (audit.tsv, replica.tsv, review.html). KDE apps uninstalled (pkexec pacman -Rs; mpv, vulkan-tools, clinfo, libva-utils kept). One dead user KDE file moved aside. Hunyuan3D-2.1 shape checkpoint downloaded (sha256 ok). Menu entry bark-and-bake.desktop runs open-aur (packaged app). Launch not tested (owner clicks).
- Open: missing apps (owner to name); watcher and search reload fix; Ezame check in a private session.

## 2026-12-30 00:30 · FOCUS29: Focus navigation removed (built, not installed)
- Owner: remove the Focus navigation section completely; compositor keys held off.
- Patches: packaging/mesmerize-cosmic-hdr/wip/no-focus-nav (applied to aa617c3fd / 95c96fe9e, checked). Release-profile builds in RAM (settings thin LTO, comp fat LTO), nested Settings screenshot: section gone.
- Package mz44-1 repacked from mz43 in dist-local/focus29 (sha256 4f44319a...). NOT installable as is: the desktop runs mesmerize-desktop-bin 2026.12.29-1.1 (since 15:50 EST), which owns the same binaries; mesmerize-cosmic-hdr is not installed.
- Owner chose: local rebuild of mesmerize-desktop-bin, not published. Built with scripts/desktop-local.sh: mesmerize-desktop-bin 2026.12.29-1.2 + login-bin 1.2 in dist-local/desktop-local/build-2 (binaries match mz44). scripts/desktop-local.sh now uses /tmp when /dev/shm has under 3 GB free (it was full: other release builds).
- Owed: owner runs `pkexec bash ~/Documents/Mesmerize/dist-local/desktop-local/install.sh`, then logs out and in; compositor behaviour test (not done).

## 2026-12-29 20:45 · NOTIF29: "Copied!" pill and "Right-click to copy" hint
- Popup cards (mz5-1) and the bell's notification centre (applets mz7-3, pkgrel 3) now show a centred "Copied!" pill for 1.2 s after a right-click copy, and a hover hint "Right-click to copy". Nested-session verified only.
- Built in the RAM sandbox; applets package (24.5 MB) copied out via /ram with desktop cp, sha256 05b1abe4... checked. Notifications sha256 e08edc40....
- Install (owner runs it, not done here): `bash dist-local/notif-copy/install-copied.sh`; undo: `undo-copied.sh`. Committed a8e405c65, not pushed.
- Next: owner installs, logs out and in, looks at the pill and hint on the real desktop.

## 2026-12-29 15:55 · INST29: the owner's computer runs the ONE package
- Installed 15:50 (pkexec): `mesmerize-desktop-bin` + `mesmerize-login-bin` 2026.12.29-1.1, made from the parts that were installed (applets mz7-3, newer than the published release). The 37 separate packages are gone. Details in BACKLOG row INST29.
- **For every later session:** a new build of one part is installed with `bash scripts/desktop-local.sh PART.pkg.tar.zst` and then `pkexec bash dist-local/desktop-local/install.sh`. Never `pacman -U` a single part: it conflicts with the one package and pacman would remove the whole desktop. `pacman -Q mesmerize-cosmic-hdr` no longer answers; a part's version is in its file under dist-local/desktop-local/parts/.
- Owed: the owner's logout and login, then boot-check. Next AUR update: the five stock parts inside (REL29-IN) and applets mz7-3.

## 2026-12-29 15:25 · REL29 public release: Arch published, Fedora and Ubuntu compiling
- Arch is out: GitHub prerelease `mesmerize-2026.12.29` (repo TheAssFoundation/Mesmerize; always give `gh` the option `-R TheAssFoundation/Mesmerize`, its default here is pop-os) and AUR `mesmerize-desktop-bin` + `mesmerize-login-bin` 2026.12.29-1. Evidence: dist-local/release/review.html, test output dist-local/release/2026.12.29/test-arch.
- Make a release again: `python3 scripts/release-collect.py dist-local/release/VER` (desktop command: it asks pacman), `python3 scripts/release-arch.py dist-local/release/VER VER`, `bash packaging/release/tests/arch-guest.sh dist-local/release/VER OUT` (desktop: podman + KVM, all in /dev/shm/mz-rel-arch; `... OUT clean` afterwards), then tag `mesmerize-VER`, `gh release create`, push packaging/aur/mesmerize-desktop-bin (4 files with .SRCINFO from the test's OUT) to ssh://aur@aur.archlinux.org/mesmerize-desktop-bin.git.
- Fedora 45 / Ubuntu 26.10: `bash packaging/release/foreign/all.sh dist-local/release/2026.12.29` compiles every part in a podman container of each system (resumable: done/NAME; RAM in /dev/shm/mz-rel-SYSTEM, gone after a restart and rebuilt by the same command). Then `bash packaging/release/foreign/pack.sh fedora|ubuntu 2026.12.29 dist-local/release/2026.12.29` makes the .rpm / .deb (files in /opt/mesmerize, links from /usr). NOT yet run to the end, NOT tested: the virtual-machine test for these two is still to write (as tests/arch-guest.sh: install, login, mesmerize-fsr-setup, lock screen, mesmer-login on, removal), then attach to the same GitHub release and extend README + review.html.
- Uncommitted on purpose (untested): packaging/release/foreign/. Never edit build.sh while it runs.
- The owner's computer: nothing installed. mesmerize-auto-fsr 0.5.0 (AMD's library by `mesmerize-fsr-setup`) is published but the installed one is 0.4.0.

## 2026-12-29 14:55 · REL29: public release of the desktop (Arch by AUR, Fedora and Ubuntu by GitHub) begun
- Row REL29 in BACKLOG.md has the request, the acceptance and the owner's six decisions. Nothing is published yet.
- Done: `auto-fsr/session/mesmerize-fsr-setup` (asks, fetches AMD's library from AMD's FidelityFX-SDK repository at tag v2.4.0, checks SHA-256 4a7e895a..., installs to /var/lib/mesmerize/fsr; test `test-fsr-setup.sh` 14 ok; one real download from AMD done into a temp folder). `mesmerize-auto-fsr` 0.5.0-1 built in the RAM sandbox: 273 KB, no AMD file in it, the desktop's path is a link to /var/lib. NOT installed on the owner's machine (0.4.0 with the library stays until the release install; after 0.5.0 run `mesmerize-fsr-setup` once).
- `packaging/release/desktop.list`: the packages that make the public desktop. `dist-local/release/inventory.json`: file, dependencies, install scripts of each.
- Found: built files of the installed versions are missing for mesmerize-workspaces/-portal/-osk mz3-2, mesmerize-libdisplay-info3, mesmerize-videos 1.1.0 (to find or rebuild); cosmic-ext-applet-clippy-land and gtk-nocsd-git were built before 25 Dec 13:34 (for this CPU: rebuild plain); `eww` (needed by the widgets) is not in Arch's repos: build and include it; `mesmerize-desktop-basics` conflicts with gnome-keyring and pulls nftables/kwallet: it is left out of the public desktop; `mesmerize-cosmic-terminal` depends on `mesmerize-readline`: include or change.
- Plan: (1) collect or rebuild the package files, plain x86-64; (2) `mesmerize-desktop-bin` for the AUR = one package made of those files, SHA-256 checked, from a GitHub release; login screen offered, not switched on; (3) test in a clean Arch guest: install, login, remove; publish; (4) Fedora, (5) Ubuntu: built in containers (podman is installed), .rpm/.deb, guest test each, publish each.

## 2026-12-29 17:00 · Windows of the same program stack by themselves (mz43)
- Row STACK29. Package, install.sh, undo.sh, check.sh, review.html: dist-local/auto-stack/. Made from mz42-1 (kite-glass), so nothing of it is lost; installed 12:48, runs from the next login.
- Source: branches mesmerize/auto-stack and mesmerize/auto-stack-settings; patches in packaging/mesmerize-cosmic-hdr/wip/auto-stack. The checkouts themselves were left alone (TILE29 is uncommitted there and NOT in mz43).
- Whoever builds the next mesmerize-cosmic-hdr (TILE29): start from mz43 or include wip/film-frames, wip/glass-and-pointer and wip/auto-stack.
- Found: BLANK29 (floating windows vanish for a moment, older fault).
- Next: the maintainer's look on the TV. Nothing pushed.

## 2026-12-29 20:40 · Notification CENTER applet: right-click copy and highlight (NOTIF29-A, built, NOT installed)
- Owner report after reboot: the bell (notification center) text could not be highlighted and right-click copied nothing. Cause: the 16:20 change covered only the popup cards (cosmic-notifications). The bell is cosmic-applet-notifications (cosmic-applets package).
- Fix: packaging/mesmerize-cosmic-applets/0006-notification-center-copy-and-select.patch on the pinned commit c0fca14c + 0001..0005; PKGBUILD pkgrel 3 (mz7-3), 0006 applied in prepare.
- Built: dist-local/mesmerize-cosmic-applets-1.12.0.mz7-3 (sha256 a97d1fab…, copied from RAM with desktop cp, verified). Installed now: mz7-2. Install: dist-local/notif-copy/install-applet.sh (pkexec), back: undo-applet.sh.
- Tested in a nested session with the owner's panel layout and launch.py (daemon and panel share the socket pair as the session does): right-click on the card copies 'summary\nbody' (dist-local/notif-copy/applet-clip-after-rightclick.txt); drag highlights text (sel11.png).
- Ctrl+C: in the nested session with Clippy Land in the panel, Ctrl+C copied the highlighted text (applet-clip-after-ctrl-c.txt). Not reproduced: the owner's report that Ctrl+C goes to Clippy Land. Owner's shortcuts (read-only check): Super+V toggles Clippy Land, no Ctrl+C binding. Question to owner: is the Clippy Land window open when Ctrl+C fails?
- Test harness: dist-local/notif-copy/applet-client.sh (needs APPLET_BIN_DIR with cosmic-applet-notifications -> built cosmic-applets, NOTIF_BIN, EIKEYS for drags; the eipointer is tray/eip, not eikeys).

## 2026-12-29 16:20 · Notification cards: right-click copies, text can be highlighted (NOTIF29, built, NOT installed)
- Owner: "right clicking a notification copies the text ... you cant even highlight text so add that as well". Source: cosmic-notifications (local checkout, HEAD 9fedd84), app.rs, uncommitted there; the packaged change is packaging/mesmerize-cosmic-notifications/0002-notification-copy-and-select.patch (PKGBUILD pkgver 1.12.0.mz4, depends on wl-clipboard).
- Built: dist-local/mesmerize-cosmic-notifications-1.12.0.mz4-1 (package and check passed: the one unit test). Installed now: mz3-1.
- Tested in a private nested session (dist-local/notif-copy/client.sh): right-click on the body copies "summary\nbody" (clip-after-rightclick.txt); drag across the body highlights it (run7-selected.png). Not tested: the real session, the TV, the left-click on the text.
- Findings: the toolkit's own clipboard write from this popup is silently dropped, so the copy uses wl-copy. The selectable text takes every press in its box, so the right-press is read by a raw event listener, with the hovered card from on_enter/on_exit.
- Owner decision needed: clicking the text no longer opens the app (the text takes the click); clicks on the icon, app name or empty card space still do.
- Install: dist-local/notif-copy/install.sh (pkexec), back: undo.sh. Not yet run by the owner.
- Cut: an earlier turn was cut by a desktop logout; the RAM build and tests were repeated from the files on disk. The copy-handler debug line was removed.

## 2026-12-29 16:30 · Pointer glass on the HDR pointer plane, glass at every second picture (mz42, runs from the next login)
- Running: mz41-1 and mesmerize-auto-fsr 0.4.0 (frame generation for video, MFG29) since the restart at 09:44; the maintainer's switch is on. Entries below that say "not installed" are older.
- Installed, from the next login: mz42-1 = mz41 + GLASS29 + KITE29, in dist-local/kite-glass (install.sh, undo.sh, switch.sh, review.html). cosmic-comp branch mesmerize/kite-plane 35062474c; patches in wip/glass-and-pointer.
- mz42 does not contain TILE29-1 (branch mesmerize/vrr-glide b38b3eb74, another session): the next compositor build has to join the two.
- Committed, NOT pushed. Open: the maintainer's look on the TV after the login; SCALE29, GLERR29; cosmic-session submodule pointer 7ca89a8.

## 2026-12-29 03:05 · Flux: a real cross-fade of two playing videos, with a switch and a length
- The maintainer rejected -12 (sheared pictures during the fade at 2743 wide). Installed and running now: cosmic-ext-flux-git -14, mesmerize-videos 1.1.0. Evidence dist-local/crossfade/review.html, back: undo.sh beside it.
- Rows XFADE29, XFADE29-S, XFADE29-T, TEST29, FLUXCPU28. Tests: packaging/mesmerize-cosmic-ext-flux/tests (matrix.sh, hard.sh).
- Committed, NOT pushed. The cosmic-session submodule pointer (7ca89a8) is not recorded in this repository yet.
- 03:30: the maintainer likes the 2 s fade (set by hand, not saved). Performance measured on the TV: rows PERF29, GLASS29, GLERR29.
- Next: the word on a cheaper fade (opacity only with a new picture); the slider after a login; after the next restart run boot-check for the lines on the way down; then push on their word.

## 2026-12-28 17:35 · Wallpaper on the graphics card, desktop first in compiles, clean restart, tray click
- Correction, 29 Dec: Flux -12 had broken fades at the real desktop size; replaced by -14 (entry above).
- Installed: cosmic-ext-flux-git -12 and mesmerize-tuning 0.3.0 (both running), mesmerize-cosmic-session mz13 and mesmerize-cosmic-panel mz5 (from the next login). Undo: dist-local/smooth-desktop/undo.sh. Evidence review.html beside it.
- Rows: FLUXCPU28, CORES28, JRN27-A and -B, PANEL26.3, LOGIN28, STEP26-7. Committed, NOT pushed (nor widgets 0.6.0 to 0.6.2).
- Next: the maintainer restarts; after the second restart run boot-check for the lines on the way down; then push on their word.

## 2026-12-28 16:05 · Widgets: programs started from a widget stay open (0.6.2)
- Installed and running: mesmerize-widgets 0.6.2-1; layout file unchanged. Committed, not pushed (0.6.0 and 0.6.1 are not pushed either).
- Cause: `feeds.launch` used systemd-run as a service; it ended with `gio launch` and killed the program. Now `--scope`. The test desktop skips systemd-run, so tests/test_feeds.py has a test with the real systemd (run it on the desktop; it skips in the sandbox).
- An emptied Shortcuts list stays empty (`apps` default null = the usual four, [] = none).
- Next: the maintainer clicks an icon in Shortcuts; then push on their word.

## 2026-12-28 16:10 · Widgets: a list of all programs in Shortcuts (0.6.1)
- The settings of Shortcuts showed an empty search box without a word of what to do. Now every program with its icon, a click or Return adds it, at most 8, and the widget widens at once. Test: tests/desktop/apps.py.
- Maintainer tested by hand: note, pictures, wallpaper, drives, games, controls, music. Not mentioned yet: timer, system monitor, network speed, sun and moon, analog clock, clock for another city, calendar reminder.

## 2026-12-28 15:50 · Widgets: larger hover text (0.6.0); the backlog after the reboot
- Installed and running: mesmerize-widgets 0.6.0-1 (contains the calendar reminders of 0.5.0). Restarted with Stop and Start of net.mesmerize.Recovery1, which looks after the widgets now. Committed, not pushed.
- boot-check of the boot of 15:02: clean. Rows closed by it are in BACKLOG.md; JRN27-A and -B are open again (logout lines).
- Not committed here: power button (PWR28), kernel package (LINUXPKG28) and build-package-sandbox.sh changes of another session.

## 2026-12-28 11:30 · Widgets: a label of one's own per sound output (0.4.0)
- Installed and running: mesmerize-widgets 0.4.0-1; the maintainer's HDMI output is labelled "TV - HDMI" in `~/.config/mesmerize/widgets.json` (the file of before: `~/.local/state/mesmerize/widgets-before-0.4.0.json`).
- Edit widgets, gear of Quick controls, "Names for the sound outputs". Nothing is renamed in PipeWire. Pushed 28 Dec with the public eww-edit-mode copy (cd4ad82); confirmed by the maintainer after a reboot. Process protection seen working in the real login.

## 2026-12-28 11:00 · Widgets: very large text, long names (0.3.0)
- Installed and running: mesmerize-widgets 0.3.0-1. The layout file did not change; the one of before is kept as `~/.local/state/mesmerize/widgets-before-0.3.0.json`.
- When not everything fits: `Layout.make_room` arranges and squeezes, squeezed cards scroll (README of widgets/frontend). The room without panels is measured (`Room` in watch.py).
- Built in the RAM sandbox with the new `scripts/build-package-sandbox.sh`. 0.2.0-1 and session mz12 were built through a desktop command (in RAM, capped), against the rule; not repeated.
- The edit-mode scenario at 3x text (MESMERIZE_WIDGETS_TEXT=42) prints WRONG for places and sizes that it expects at normal text; it is for looking at the pictures.
- Next: the owner's look on the TV; after a login, 13 parts in Process protection.

## 2026-12-28 10:20 · Widgets: readable text, process protection, published for eww
- Installed: mesmerize-widgets 0.2.0-1, mesmerize-cosmic-session mz12 (the widgets are the 13th protected part, from the next login). `dist-local/widget-edit/install.sh` and `undo.sh` know both.
- Rule for text: widgets/frontend/README.md ("Text can always be read"). Late answers of eww: `Eww.run` in `desk.py`.
- New tests: needs.sh, switches, text.sh, protect.sh, session.sh (all in widgets/frontend/tests/desktop, listed in its README).
- `widgets/` stands on its own now (LICENSE, Makefile, README); its public copy is made with `git subtree split --prefix=widgets`.
- Next: after a login, Settings, Process protection shows 13 parts; the owner's look at the text on the TV; answers of eww's author.

## 2026-12-28 09:30 · EDIT28: desktop widgets with an edit mode, installed
- Stage: installed and running (mesmerize-widgets 0.1.0-2, mesmerize-cosmic-files mz7); committed, not pushed. Evidence `dist-local/widget-edit/review.html`, back with `undo.sh` beside it.
- Program `widgets/frontend`, looks `widgets/eww`, package `packaging/mesmerize-widgets` (build with MESMERIZE_REPO set), menu entry = cosmic-files patch 0005. The live widgets no longer come from ~/.config/eww/mesmerize-test (kept, unused).
- Tests with a pointer: widgets/frontend/README.md; they need a sandbox with private_net (or a desktop) and /tmp/.X11-unix.
- `scripts/build-package.sh` now builds in /dev/shm or /tmp, whichever has more room.
- Next: the owner's verdict on the TV; then push on their word.

## 2026-12-28 · the list: power button, kernel package, installs (pkexec)
- Power button: Settings > Power > Power button dropdown (Suspend, Power off, Ask first, Do nothing) and the 60-second dialog now cancels on timeout (cosmic-osd). Installed: mesmerize-cosmic-osd 1:1.12.0.mz4-2, mesmerize-settings 1:1.12.0.mz8-1. Not yet tried on the real button. Install log: dist-local/install-round-28-power-and-kernel.log.
- Kernel package linux-tv-144hz 7.4-1 (kernel 7.4.0-tv-144hz) built in RAM and installed. Its entry is in the boot menu; default still linux-stock-144. Owner reboots to test it.
- Sandbox build script: scripts/build-package-sandbox.sh now copies text-outline.py and sets CARGO_HOME (both were missing, so recipes like mesmerize-cosmic-osd failed in the sandbox). Private-network sandbox is needed for tests that open a D-Bus socket; the package download needs the normal network, so builds were split (prepare with network, then build without).
- Not done by the assistant: Signed-off-by (the owner's own line; the patch file still lacks it); lore search; upstream send.
- Still open: suspend/hotplug/audio are owner-reported OK on this kernel (per the owner); headers package not made.

## 2026-12-28 · FRL28 owner decisions applied (root steps by pkexec)
- Removed 7.4.0-stock-frl-test: `limine-entry-tool --remove-kernel linux-stock-test`, its initramfs, preset and /usr/lib/modules folder. Backup of the boot config: /boot/limine.conf.before-stock-test-removal-20261228. Build output kept in stock-7.4/out.
- Installed the hook dist-local/frl-check/stock-7.4/95-stock-144-entry to /etc/boot/hooks/post.d/ (test run: exit 0, limine.conf unchanged). Backup: /boot/limine.conf.before-stock-144-hook-20261228.
- Kept: LTS (6.18.71-2-lts) and stock-144. Found, not touched: /usr/lib/modules/7.4.0-1-mainline and the leftover folder of 7.4.0-2-mainline-dirty (build and vdso only, no kernel image).
- Default: stock-144 should be entry 2 (default_entry: 2 counts the expanded CachyOS folder). Not yet seen on a real boot: check the highlight on the next restart. BOOT_ORDER in /etc/default/limine still names linux-mainline (gone); left alone because a regeneration could reorder entries.
- Not started: the linux-tv-144hz package (PKGBUILD, install hooks, build, boot test).

## 2026-12-28 · FRL28 upstream draft (nothing sent)
- Installed stock-144 kernel (7.4.0-stock-144, running now) gives 144.00 Hz active, VRR 1, HDR colour 9 (snapshot stock-7.4/results/stock-144-hdr-vrr-now-2.txt). Stock 120-only snapshot: stock-live-now-1.txt (its cosmic-randr 144 line is wrong; use modetest).
- Upstream folder dist-local/frl-check/upstream/: patch (commit message says "TCL, model 38483", not "65T7" as first drafted; code unchanged), checkpatch.txt (only "Missing Signed-off-by"), maintainers.txt (DRM DRIVERS: Airlie, Vetter; DRM DRIVERS AND MISC GPU PATCHES: Lankhorst, Ripard, Zimmermann), repro.md, cover-letter.md (DRAFT, AI disclosure, owner signs), explain.md (line by line), tv-edid-redacted.bin + decode. tv-edid-raw.bin still holds the serial bytes (placeholder 00000100): do not send it.
- Checked in source: the helper's PREFERRED rule is drm_edid.c:7095 (never preferred for type 7, revision >= 2); the patch's block_rev=2 is hard-coded.
- Not done: lore search for an existing patch (archive refused scripted access), owner's Signed-off-by, any send. Owner decides: send, which kernels to delete, default boot.

## 2026-12-28 · FRL28 continued: stock plus the 144 patch
- Owner: on stock only 120 Hz; the patched kernel gives 144 Hz. Owner is back on the patched kernel (144 Hz works there again).
- The owner's patch `drm-edid-tv-144hz.patch` (copied into dist-local/frl-check/stock-7.4/) reads the TV's 144 Hz block that stock Linux skips. It applies cleanly to stock 7.4 (checked; the build script fails loudly if it does not).
- Desktop build stopped by exact process ID (the session ended under it; partial folder removed). Owner: big builds run in RAM now, so the stock-plus-patch build runs in the sandbox RAM scope (`LV=-stock-144 PATCH=... build.sh`, log /ram/frl-stock-144.log). Its output stays in sandbox RAM, not on disk.
- Not done: install, boot, test of stock plus patch. Screenshot fault (Print key) still open.

## 2026-12-28 · guests and builds use the new kernel's processors (MC28)

**Done:** guests get all threads with SMT shown to them (`scripts/guest-cpus.sh`), package builds 12 jobs; committed locally, not pushed. **Next:** the next package build shows whether 12 jobs stay inside the memory limits (JOBS=8 goes back); LOGIN28 (one failing check in plain.py).

## 2026-12-28 · FRL28: patched kernel for HDMI 2.1 FRL, checked before building
- The request (attached spec "144hz-kernel-patch-package": a "linux-amdgpu-frl" kernel) is in BACKLOG.md as FRL28, Pending.
- Finding: the running kernel (Arch linux-mainline 7.4-2) already has native FRL on by default (dcfeaturemask 0x402, which is also the stock default), HF-VSDB VRR, ALLM and the FRL cap-restore fix. Desktop shows HDMI-A-1 at 3840x2160 @ 144 Hz, 1306 MHz pixel clock (FRL, or DSC over FRL).
- Owner: "make sure its not patched and is stock for 144, mine is patched". Built unpatched kernel.org 7.4 with the running config (exit 0, 6,510 modules, not installed; build.sh and logs in dist-local/frl-check/stock-7.4/). Result: the owner's amdgpu.ko matches stock (same symbols, same size, same strings except the version line). The owner's tree differs in one module, corebootdrm (not HDMI).
- Run 1 failed on RAM space (debug info); fixed by compressed debug info, as in packaging/mesmerize-kernel. Build artifacts exist only in sandbox RAM (over the copy-back limit), not on disk.
- Evidence: dist-local/frl-check/evidence.md. BACKLOG FRL28 is Blocked on the owner's action: stock boot test (dist-local/frl-check/stock-7.4/install-stock.sh, dry run OK; owner runs it with sudo and --apply, then reboots).
- Second pass: the owner's claims checked. CachyOS 7.4 patches have no FRL/HDMI change (handheld patch: DP dock quirk, DCN401 subvp; config AMD_PRIVATE_COLOR only). Stock build on the desktop at AgentScratch runs/frl-stock-7.4-20261228 (durable, checksums OK). Nothing installed.

## 2026-12-28 · Steam's last error line (ST25.2)
- mesmerize-tuning 0.2.0-3 INSTALLED 28 Dec; shows at the next login. The boot of 00:32 (hdr mz40-2, session mz11) has no other error line, on the kernel 7.4.0-2-mainline-dirty.
- Next: `scripts/boot-check.sh` after the restart; Steam must start into the tray as before.

## 2026-12-27 09:30 · Round 28: VSync, frame generation, videos, kernel
- Stage: 13 packages built, NOT installed: `bash dist-local/round-28/install.sh`, restart, then `check.sh`, `tv-checklist.html`; `undo.sh` goes back. Contains the boot-errors round (hdr mz40-2 takes the place of mz39, mesmer-gtk 0.1.2 of 0.1.1). Evidence `dist-local/round-28/review.html`. Committed, not pushed.
- Kernel separately and optional: `dist-local/round-28/kernel/install.sh` (linux-mesmerize beside the CachyOS one); test without installing: `packaging/mesmerize-kernel/test-vm.sh VMLINUZ SCX_PROGRAM`.
- Done: all "28" rows but EDIT28 (handoff, high) and DIST28 (handoff, low). Everything visible still needs the TV.
- Found and fixed on the way: FREEZE28 (programs froze at their first picture in tiling). A program that "sometimes prints nothing" in a test was the hint: look at it before calling the machine busy.
- Traps: the kernel build needs FAKEROOTDONTTRYCHOWN=1 for its headers and a RAM disk of its own (packaging/mesmerize-kernel/README.md), symlinked source folders break `../..` in the kernel's makefiles. `SEED` of nested-settings-test.sh is a command line, not a file name. mesmerize-tuning's PKGBUILD has a checksum of its README. Codeberg answers 504 at times: try again.
- Next: the maintainer installs; answers of the TV checklist; then EDIT28. The CachyOS report waits for the maintainer to send it.

## 2026-12-27 05:40 · Boot errors of 27 December (JRN27), login screen without a display
- Stage: seven packages built and tested, NOT installed: `bash dist-local/boot-errors/install.sh`, restart, log out and in once, then `check.sh`; `undo.sh` goes back. Evidence `dist-local/boot-errors/review.html`. Committed, not pushed.
- Packages: hdr mz39, session mz11, desktop-parts mz3-2 (portal, keyboard, overview), mesmer-gtk 0.1.1-1, mesmer-login-sddm-theme 0.1.0-5.
- A power cut at 04:26 took the first hdr mz39 build with it and showed JRN27-H.
- Traps: `/dev/shm` has a limit per user (about 26 GB): two big builds at once end in "Disk quota exceeded", and build-in-ram.sh then reports its tests as failed. `gtk-launch` calls a program over D-Bus after starting it; test with `gio launch`. On a busy computer the login form comes later than the greeter: `Guest.login()` in `mesmer-login/tests/drive.py`. `guest.py` of mesmer-gtk adds a second display, so its pictures lack the windows.
- Next: the maintainer installs. Another session works on the "28" rows of BACKLOG.md; its next compositor is mz40 and must build on cosmic-comp 9b33681bd, smithay bccf6301c, top 5a57672d3 or newer.

## 2026-12-27 00:20 · Round 27: login pane, GTK title bars, rest of Finish Mesmerize
- Stage: six packages built and tested offscreen and in a guest, NOT installed: `bash dist-local/round-27/install.sh`, restart. Then `check.sh`, `tv-checklist.html`; `undo.sh` goes back. Evidence `dist-local/round-27/review.html`. Committed, not pushed.
- Packages: hdr mz38, session mz10, settings-daemon mz5, mesmer-gtk 0.1.0-1, mesmer-login-sddm-theme 0.1.0-3, mesmerize-update 0.2.1-1.
- Done: WIPE26, CSD26, FIN26 A to G, USER26, UPD26.2, JRN26.2 (all but E, F and G need the TV). KERN26.2 waits for the maintainer's choice. MOUSE26.2 cause still unknown.
- Traps: export HDR patches WITHOUT `--zero-commit` and update the commit ids in `upstream/cosmic-hdr/packaging/arch-mesmerize/PKGBUILD`, or the build silently uses the old commits. Start anything that needs the desktop from start-mesmerize with `systemd-run --user`. One bench at a time. Headless Brave hangs here: `dist-local/app-theme/pageshot.py` inside `bench.sh` takes a picture of a page.
- Next: the maintainer installs and restarts; then the checks above and `dist-local/wrong-devices/check.sh` (0 expected, then offer smithay patch 0006 to Smithay).

## 2026-12-26 21:20 · Login confirmed on the TV
- LOGIN26 verified by the maintainer after the 21:13 restart; boot check clean, "wrong devices" 0 so far. Handoff "Finish Mesmerize" updated.
- Next: the maintainer picks from the list of open handoffs; USER26 first is suggested.

## 2026-12-26 21:15 · Boot check, LOGIN26 installed
- Boot of 21:06: clean (no failed units, no core dumps, all desktop parts ready, `wrong-devices/check.sh` 0 after 2 minutes on mz36).
- LOGIN26 INSTALLED 21:10 and switched on: hdr mz37, session mz9, Flux -10, mesmer-login-sddm-theme 0.1.0-2. Nothing of it has run on the real display yet.
- Dead mouse between about 20:10 and 21:05 on mz35: recorded as MOUSE26.2, cause unknown, not LOGIN26 (it was not installed).
- Next: the maintainer restarts, then `dist-local/login-scene/check.sh`, `dist-local/wrong-devices/check.sh`, `scripts/boot-check.sh`. Then the paused USER26, KERN26.2, UPD26.2, JRN26.2 and MOUSE26.2.

## 2026-12-26 20:45 · Glass clock, login screen that turns into the desktop (LOGIN26)
- Stage: four packages built, tested in a guest with the real SDDM, NOT installed: `bash dist-local/login-scene/install.sh`, restart. Undo beside it. Evidence `dist-local/login-scene/review.html`. Source `mesmer-login/`, compositor patch 0044, smithay 0007, Flux 0006.
- How: the greeter runs our compositor with Flux and the clock; at login it writes the video position and stays alive (last picture on the display) until the new compositor draws; that one shows nothing of its own until wallpaper and clock are there, then wipes in panel and windows.
- Traps: any early commit of the new compositor is black (three places, see patch 0044 and `leave_alone`). virtiofs caches names. Test the form on a bright video: the refusal message was unreadable. `MESMERIZE_REPO` must be set for the login package.
- Next: the owner restarts; then `dist-local/login-scene/check.sh`, `dist-local/wrong-devices/check.sh` (should show 0), `scripts/boot-check.sh`. TH26-G (outline on login) can now be done in `mesmer-login/theme`.

## 2026-12-26 18:45 · "Wrong devices" warning explained and fixed (hdr mz36), error list settled (JRN26)
- Stage: mz36 built and display-tested in a guest, NOT installed: `bash dist-local/wrong-devices/install.sh`, then restart (also starts round 26b). Pushed. Evidence `dist-local/wrong-devices/review.html`.
- Read the log line fully before guessing: `textures: {}` together with `format: Some` ruled out an import on another device.
- Test panels and AssCode's collision test write to the same journal as the real desktop: check the unit or process before calling something a fault of the desktop.
- Guest test needs `WAYLAND_PROTOCOLS` (crate copy) and lavapipe from the repo's vulkan-swrast package (the flatpak one does not load).
- Next: after the restart `dist-local/wrong-devices/check.sh`; then offer smithay patch 0006 to Smithay. BlueZ and limine-snapper-sync reports wait for the maintainer to send them.

## 2026-12-26 18:05 · Desktop cards come back after the TV was off (WID26.2)
- Stage: live in ~/.config/eww/mesmerize-test and in `widgets/eww/controls.py`, pushed. Evidence `dist-local/widgets-tv/review.html`.
- Test recipe for unplugging a screen: `dist-local/widgets-tv/run.sh` (sway headless, `output NAME unplug` and `create_output`; sway and grim are unpacked in RAM, not installed). cosmic-comp refuses to switch off its only output, so it cannot be used for this.
- The running compositor, panel and session are still those from 13:47 (hdr mz33); mz35 needs the restart.
- Next: the maintainer switches the TV off and on once; restart for round 26b.

## 2026-12-26 17:30 · Printer: open driver instead of Canon's (PRN26.2), web search check (WEB26)
- Stage: `mesmerize-lbp6030` 0.1.0-1 and AssCode 1.0.37-1 INSTALLED, web pages print, Canon's driver removed, web search works in a chat. All pushed, component branches too. Evidence `dist-local/lbp6030-open/review.html`.
- Proven on paper: one page sent straight to /dev/usb/lp0 ("Perfect"). Then web pages through the queue.
- Traps: `cupsfilter` ignores `*cupsFilter2` and needs `-e` to use a PPD's filter; `media=` must win over the PPD's default size. The printer drops a page without a word if one band is 32 KB or more (upstream's PROTOCOL.md).
- Next: one page sent while the printer sleeps (PRN26.3). Restart for round 26b still owed.

## 2026-12-26 evening · Owner answers to the journal triage
- Done: removed the two dead autostart entries (bazaar, claude-desktop) and the dangling ~/.steampath link, all to the Trash (checked: nothing refers to them).
- Done: the printer item is closed by the owner (printer working, USB reset no longer wanted).
- Done: wrote the investigation report for the "import for wrong devices" warning in to-do tasks/Mesmerize-Handoffs/high/ (cause not proven; next step needs owner go-ahead for a compositor build).
- Done: upstream report drafts for BlueZ and limine-snapper-sync in dist-local/journal-26dec/upstream-drafts.md. Not filed; upstream rules not yet read.
- Open: the owner said yes to upstream reports for the Bluetooth and snapshot-tool messages; file after reading their rules.

## 2026-12-26 17:20 · Journal triage, duplicates removed (JRN26)
- Stage: analysis and records only. No package, config or service changed; no sudo used. BACKLOG JRN26 rows A to K.
- Done: grouped the journal since boot by message (3,052 warning-or-worse lines → about 25 distinct messages). Checked each against the BACKLOG and SESSION of this project and of asscode.
- Fixed by the 16:48 upgrades, not yet proven: the panel restart and applet broken-pipe storm (JRN26-A). Nothing since, but no screen off and on has been seen since.
- Still open: cosmic-comp "import for wrong devices" on renderD128 (JRN26-B, 16 since 16:48); asscode overlay "in-use" warnings still appear with 1.0.36 (JRN26-C, AC-24 not accepted); bluetoothd adv_monitor (none since 14:22, upstream candidate); limine-snapper-sync flock (upstream candidate).
- Owner decisions needed: autostart entries for bazaar and claude-desktop (JRN26-F: remove or install?); dangling ~/.steampath (JRN26-G); upstream reports for BlueZ and limine-snapper-sync (JRN26-D/E); whether to take on JRN26-B (compositor work, needs a build and install).
- Not ours, not touched: Anvil's test binaries (JRN26-I), still running at 17:18.
- Next: one real screen off and on, then check the journal (JRN26-A). Compare the renderD128 warning count after the VRR setting (JRN26-B).

## 2026-12-26 16:00 · VRR flicker, heavy panel, keyboard watchdog, scale crashes (round 26b)
- Stage: packages built, install with `dist-local/round-26b/install.sh`, then restart. Mesmer Glass 0.5.1 already in ~/.local/bin (next login). Committed locally, not pushed. Evidence `dist-local/round-26b/review.html`.
- Panel mz4: the open tray no longer keeps a core busy (measure again: `dist-local/tray/busy.sh NAME [PANEL]`). Session mz8: memory and hang watch for the on-screen keyboard. hdr mz35: only games get VRR in Automatic; what is drawn over a game waits for its next frame.
- Lesson: VRR was off because the maintainer had switched it off; the log (`F_REASON` of "VRR pacing changed") shows what really happened. Ask before drawing conclusions from a setting.
- mz34 was built and replaced by mz35 before anyone installed it.
- Next: handoff "Check After The 26 Dec Update" in to-do tasks/Mesmerize-Handoffs/high; printer paper test; "Small Faults 26 Dec".

## 2026-12-26 · After the 13:47 restart: Bluetooth button, pointer theme, audit

- Outline font systemwide, Flux at login, tray updater, card clicks: confirmed by the maintainer. Kernel 7.4.0-6 runs, no failed units, no core dumps.
- BT26: `widgets/eww/controls.py` kept no reference to its D-Bus connection, so state changes were never heard. Fixed, live.
- MOUSE26: COSMIC cursor theme was None, set to MineralKiteMesh (old values in dist-local/outline-font/cursor-before/).
- Next: maintainer looks at pointer and card; then PANEL26.1, TH26-G, OSK26, the uncommitted pointer-grab change in cosmic-comp.

## 2026-12-26 13:20 · Outline everywhere (TH26-F part 2), Flux at login (FLUX26), clickable card (WID26), Mesmerize Update tray (UPD27)
- Stage: all packages built (list: `dist-local/outline-font/install.sh --list`), NOT installed. Maintainer installs, then restarts (also starts kernel 7.4.0-6).
- How: `packaging/mesmerize-iced/text-outline.py` runs after `cargo fetch` in each recipe; `scripts/build-package.sh` copies it next to the PKGBUILD. New package `mesmerize-desktop-parts` (workspaces, portal, osk) replaces three stock ones.
- Compositor mz33: window titles use the chosen font (`crate::theme::font()`; never `cosmic::font` in cosmic-comp); `BACKDROP_NAMESPACES` in utils/quirks.rs keeps wallpaper and desktop icons beneath their layer.
- mesmerize-update 0.2.0: environment.d, entries in /usr/local/share/applications, tests/tray.py.
- Traps: the HDR recipe must stay on packaging commit 019200a65 (`_top`): the checkout's newest holds an unfinished rename start-cosmic-hdr to start-mesmerize and does not pack. cosmic-osk loops when its compositor dies (OSK26); test clients are capped at two minutes and 2 MB of log now. The desktop reads dconf with DCONF_PROFILE=/usr/share/dconf/profile/cosmic.
- Next: after the restart check Flux at login, clicks on the card, the tray icon, outline on the real desktop, `uname -r`, VRR/HDR, boot check; then TH26-G (login and lock screen).

## 2026-12-26 · Panel freeze fixed (PANEL26), rescue drive made (BOOT-9)
- Stage: panel mz3 and boot safety 0.1.3 installed, committed locally, not pushed. Reset a stuck panel: `pkill -x cosmic-panel`, the session starts it again.
- Next: PANEL26.1 (panel redraws without a pause while the tray is open); start Rescue once on the real screen.

## 2026-12-26 11:00 · Boot safety 0.1.1 installed, USB fault fixed (BOOT-8)
- Stage: 0.1.1 installed on the real computer; status all yes; previous kernel 7.4.0-1 kept beside 7.4.0-6; bup plan 5-boot ran. Committed locally, not pushed.
- Next: restart into 7.4.0-6; rescue stick (`sudo mesmerize-boot usb` ERASES: the 447 GB SABRENT drive is the maintainer's Ventoy drive, never use it); start Rescue once for real.

## 2026-12-26 10:05 · Always bootable (BOOT): mesmerize-boot-safety 0.1.0-1
- Stage: built and tested in a virtual computer (33 of 33 checks), NOT installed on the real one. Committed locally, not pushed.
- Install: `bash dist-local/boot-safety/install.sh` (maintainer's password): package, first copy, rescue image, snapshot check, bup plan 5-boot. Then `python3 dist-local/boot-safety/page.py` and check real-status.txt.
- Tests: `packaging/mesmerize-boot-safety/tests/all.sh` (test computer in ~/.cache/mesmerize-boot-vm; `make-vm.sh` first if that is gone; `all.sh keep` reuses it).
- Facts: snap-pac was an orphan and got swept, so 03:06 to 06:37 has no snapshots; the package now depends on it. limine-snapper-sync drops comment lines after its block. Files no package owns under /usr/lib/modules stop pacman from installing that kernel again.
- Next: after installing, a rescue USB stick; the first real kernel update is the last thing to watch.

## 2026-12-26 09:40 · Outlined system fonts (TH26-F part 1), CPU boost on
- Stage: `mesmerize-outline-fonts` 0.1.0-2 built and in /srv/mesmerize, NOT installed. Recipe packaging/mesmerize-outline-fonts, evidence dist-local/outline-font/review.html, tests run-tests.sh there.
- Findings: COLR v0 turns COSMIC programs' text grey (fixed foreground in cosmic-text), v1 is ignored there; Qt sizes a colour glyph by the plain letter (fixed with two corner points); GTK 4 GPU renderers lose the text colour (white).
- CPU boost is on since the 09:31 boot (boost=1, one core 4.85 GHz, before 4.19).
- Next: maintainer installs and chooses the fonts in Settings; part 2 (Mesmerize programs) on their word, it means rebuilding every Mesmerize package.

## 2026-12-26 09:15 · First reboot after the boot check round: clean; text outline switched on
- Stage: PK26 Verified by the maintainer (password window after a polkit restart). Boot check clean, log in AgentScratch/logs/boot-check-20261226-reboot.log.
- Done: `~/.config/environment.d/92-mesmerize-text-halo.conf` = `MESMERIZE_TEXT_HALO=1.5` (terminal mz7). Live in every terminal from the next login; one test window opened with it.
- Next: maintainer judges the outline and chooses TH26-F (system-wide version); prints one page; switches the television off and on; runs the boot check again after a day.

## 2026-12-26 08:05 · No silent steps (STEP26): mesmerize-update, mesmerize-step
- Stage: 0.1.1 installed and in /srv/mesmerize. Full HDR build recorded with 0 gaps. Committed locally, NOT pushed.
- Done: one wrapper `packaging/mesmerize-update/mesmerize-step` (= `scripts/step`), `mesmerize-update` = arch-update unchanged with `ARCH_UPDATE_LIBDIR`; all own scripts converted; HDR series patch 0046.
- For new scripts: `scripts/step "Label" -- command`, or the self-wrap line as in verify-patches.sh; long scripts print `mesmerize-step: Label` under `--stages build`. Measure gaps with `packaging/mesmerize-update/tests/record.py -- COMMAND`.
- Traps: the desktop service environment has TERM=dumb (plain lines, no spinner, by design); replace a running bash script by rename, never edit it in place; snapper snapshots block disk writes for up to 13 s.
- Evidence dist-local/no-silent-steps/review.html. Next: a real update by the maintainer, menu and tray after the next login.

## 2026-12-26 13:15 · Custom keyboard shortcuts: edit and Save (SC26)
- Stage: INSTALLED mesmerize-settings mz7 and mesmerize-cosmic-hdr mz32-2 (mz32-1 repacked with that Settings). cosmic-settings 2b90d6015, patch 0018, Mesmerize ac44c0a86, pushed (main and `source/hdr-cosmic-settings`).
- Done: a saved custom shortcut opens with name and command fields and Save; the Add drawer has Save; typing in name or command is not taken as keys. Tested offscreen on the packaged programs: `dist-local/shortcut-edit/` (run.sh, run-pkg.sh, steps-edit, steps-add, review.html).
- hdr mz33 (outline round) repacked as mz33-2 with Settings mz7, tested (`pkg33-edit`, `pkg33-add`), in /srv/mesmerize; `dist-local/outline-font/install.sh` names settings mz7 and hdr mz33-2. Never install mz33-1. The hdr and settings PKGBUILDs carry pkgrel 2, _settings 2b90d6015 and mz7 uncommitted, next to the outline round's own uncommitted lines: whoever commits them, commit them as they are.
- Same day on this machine, outside the repo: scx_lavd stopped (stock scheduler), maintainer replaced power-profiles-daemon with tuned + tuned-ppd. Turbo boost is off at boot (no `cpb`, one core tops at 4.19 GHz): BIOS "Core Performance Boost" not looked at yet.

## 2026-12-26 07:20 · Everything on GitHub, offer to FisiFla (GH26, FISI26)
- Every component's real commits are branches `source/*`; push both the patch and the branch when a component changes. `offer/cosmic-hdr/*` = the HDR work without glass, sent as FisiFla/cosmic-hdr issue 3.
- Checked: his series builds, 377 + 86 tests, Auto FSR and Auto HDR offscreen. Not checked: real HDR screen with his build, NVIDIA.
- iced-glass-tester deleted on the maintainer's word. Next: wait for his answer.

## 2026-12-26 (later): Auto FSR for Intel and NVIDIA, handoffs
Stage: hdr mz31, settings mz5, auto-fsr 0.2.0 built and tested offscreen; installed are still mz30, mz4, 0.1.0.
Done: FSR 4's INT8 network on GPUs AMD's library does not know (packaging/mesmerize-auto-fsr/other-gpus.patch, common/fsr_gpu.hpp), 25 ms limit, plain-driver fallbacks. Packaging handoff rewritten to today's methods with driver table and Calamares plan. Desktop Basics brief closed.
Next: owner runs dist-local/auto-fsr/install.sh in a terminal, reboots; then dist-local/auto-fsr/page.py again. Real Intel and NVIDIA cards untested. Next hdr number mz32.

## 2026-12-26 05:50 · Everything pushed to GitHub (PUSH26)
- main pushed (33 commits, incl. mesmerize-tuning, mesmerize-steam-launch, local-repo.sh). Left uncommitted on purpose: packaging/mesmerize-update (STEP26, another session), iced-glass-tester (maintainer's choice open), component folders.
- Rule: commit tested work at once; AUR only on the maintainer's yes, asked each time.

## 2026-12-26 06:55 · Text halo: white outline around black text (TH26-W), terminal mz7

- Stage: built, tested offscreen, committed locally, in /srv/mesmerize; NOT installed (no password window, PK26). Not pushed.
- Done: cosmic-term e782f6b (halo_is_black: strongest channel below 52 of 255 gets a white outline), recipe patch 0005, PKGBUILD mz7; `scripts/build-package.sh` now builds with 8 jobs (owner: 4 cores / 8 threads). Pictures dark and light theme in dist-local/text-halo (w-halo15, w-halo15-light), review.html rewritten.
- Trap: a bare `cargo fmt` in cosmic-term reformats files upstream never formatted; format only your own lines. bsdtar with a `*.pkg.tar.zst` glob also matches the -debug package.
- Next: maintainer installs (`bash dist-local/text-halo/install.sh`) and tries `MESMERIZE_TEXT_HALO=1.5 cosmic-term`; TH26-F still their choice.

## 2026-12-26 05:30 · Text halo tester in the terminal (TH26), build lock (BL26)

- Stage: terminal mz6 BUILT and tested, NOT installed (no password window since polkitd restarted 05:01, PK26). Installed is mz5.
- Done: maintainer's patch applied unchanged (cosmic-term edc0e65 on branch mesmerize/desktop-clipboard; recipe patch 0004, series recorded); `scripts/build-package.sh` now takes a build lock; offscreen pictures off / 1.5 / 1.5 at half strength / 3 px in dist-local/text-halo (run.sh TERMINAL NAME, env HALO HALO_ALPHA; needs desktop: true, the sandbox cannot open the sockets).
- Findings: 1.5 px reads well; 3 px clogs; dark text on a light cell is smeared by the dark outline.
- Next: maintainer runs `bash dist-local/text-halo/install.sh`, tries `MESMERIZE_TEXT_HALO=1.5 cosmic-term`; then their choice for the system-wide version (TH26-F). PK26: read why cosmic-osd does not register again with a restarted polkitd.

## 2026-12-26 02:45 · Boot check round finished after the interrupted session (BC26)
- The OpenAI session stopped mid-way (its provider flagged every turn). Its work was sound and is kept: hdr mz29 (popup check removed with the popup), applets mz5 (no automatic Bluetooth connects), desktop-basics 0.1.2 (Steam ports only while a listener exists), all installed 02:00.
- Added and INSTALLED 02:27 (snapshots 762/763): mesmerize-canon-lbp 5.10-3 (free-guard: Canon's program frees one option value twice at exit; wrapper in /usr/bin, Canon's file unchanged in /usr/lib/Canon/CUPS_SFPR), mesmerize-cosmic-panel 1:1.12.0.mz2-1 (replaces cosmic-panel; a stop the panel asked for is not an error; includes the System tray of mz1), mesmerize-settings mz3. All in /srv/mesmerize. Transient unit mesmerize-tray-on writes center_popout=true at logout.
- Findings: the Steam line is Steam's own starter (not ours, explained in boot-errors.py EXPLAINED); the panel stops all applets when the television goes off, which is what set off the Bluetooth errors on the real desktop; all five stored Canon crashes have the guest's call site.
- Tests: `scripts/guest-run.sh packaging/mesmerize-canon-lbp/guest-test.sh OUT` (PASS on the installed files); dist-local/boot26/panel/run.sh PANEL NAME, then count by `journalctl _EXE=PANEL` (the panel logs to the journal, not to its output); packaging/mesmerize-canon-lbp/test.sh in check().
- Mistakes of this round, kept: first panel build failed on a missing checksum (dist-local/boot26/panel-mz2-first-attempt-sums); I started Canon's program by hand without arguments, it crashes that way with or without the guard, one core dump at 02:27:36 is mine.
- Not verified: everything on a fresh login (running session is from 25 Dec 08:24), a real print, Remote Play from another device, the tray on the real panel. Rollback: cosmic-panel 1:1.12.0-1 in /var/cache/pacman/pkg, dist-local/mesmerize-canon-lbp-5.10-2, mesmerize-settings-1.12.0.mz2-1, hdr mz28 in upstream/cosmic-hdr/dist-local/mz28-refraction-20261225, applets mz3, desktop-basics 0.1.1 in /srv/mesmerize.
- Next: owner logs out and in, runs `bash ~/Documents/Mesmerize/scripts/boot-check.sh`, prints one page, switches the television off and on. Open decision: offer the popup fix to Smithay (issue with a link to the patch, AI help stated)?

## 2026-12-26 02:05 · Auto FSR research (AFSR): phase A done, C-E measured
- Lab in auto-fsr/lab, findings auto-fsr/docs/FINDINGS.md, evidence dist-local/auto-fsr/review.html. Handoff "compositor upscaling" claimed by asscode:Auto FSR.
- Rebuild: bridge needs CXXFLAGS -isystem ~/.local/share/spirv-headers-1.4.363.0/usr/include; AMD's library takes about 4 contexts per process at 4K.
- Nothing in the compositor changed, nothing installed. Next: AFSR-B (separate process, DMA-BUF), then the owner's chosen route.

## 2026-12-25 23:19 · BOOT-25B
- Mesmerize 64eb225 local. Installed mesmerize-cosmic-notifications 1:1.12.0.mz1-2, added to /srv/mesmerize, snapshots 754/755. pacman -Qkk clean, cmp matched tested binary. Rollback ~/.cache/leave-cachy/pkg/cosmic-notifications-1:1.12.0-1-x86_64.pkg.tar.zst. No compositor change. The 08:24 session still has the old daemon (1,114 broken pipes), panel and session manager. Next login after migration reboot, check bash ~/Downloads/boot-check.sh and new PID after applet list change. Do not restart the live panel into an incompatible compositor.
- Source cosmic-notifications 9fedd84. First pkgrel failed E0599 in test (zbus 6 serve_at returns builder), corrected in pkgrel 2, test passed 10 disconnects with live signal receipt. dist-local/boot25b/{oldnotify,newnotify} real panel with private daemon and two config edits, 3 applet connections, 6 IDs each, broken pipes 6 to 0. Recheck exit 0, recheck.txt. Initial piped preview hit SIGPIPE 141, full consumption succeeded. Sandbox chmod did not carry through to new client.sh, corrected mode on desktop. No changes to AssCode.
- HDR test harness 586588489 only. Offscreen baseline stock portal spam 351 broken pipes and headless wait 143 skipped scratch cleanup. Ordered shutdown plus private settings daemon. First missing system bus test hung on shutdown, verified private PID and terminated after TERM, switched to isolated bus. traycheck saw six watchers lost on exit, fixed by waiting for client children. final1 and final2 each two popup cycles, portal stopped before compositor, zero priority 3 events. Private daemon logs expected missing greeter, PipeWire and system services. Debug tracing itself caused test-only journal entries. Both patch series verified. No UI change.
- Live popup errors (28) from PID 3258288, smithay xdg/mod.rs:2067. Handler resets role on destroy but persistent precommit hook runs. Late commit plausible, no client proven. Real panel used zwlr_layer_surface_v1.get_popup, no reproduction. Trace next affected client offscreen. Do not suppress errors globally.
- Two obsolete mz27 build failures and duplicate Arch Update failure flags cleared after checking timing and tray registration. Remaining failed units are missing CachyOS timer/regdomain service and agent-rules-check. Other errors include Bluetooth device down/busy, Steam absent, authorization, overlayfs contention, ktelnetservice6, busctl, Canon, Anvil and development dumps. Portal, term, panel applet and compositor dumps observed in AssCode scopes. No ordering cycle. Real logout, HDR and tray checks remain pending.


## 2026-12-25 23:10 · Pacman set up for plain Arch
- Ran `dist-local/leave-cachy/pacman-ready.sh`: Arch keyring init + populate, `IgnorePkg = vulkan-radeon` restored (leave-cachy had dropped it),
  %INSTALLED_DB% removed from 1252 package records (CachyOS-only field, one warning per package), old databases moved out,
  reflector.timer weekly (US,CA) instead of CachyOS's mirror rater, hdr mz28-1 installed. Backup /var/backups/pacman-ready-20261225-230606, snapper 752/753.
- The patched RADV for Unreal is NOT a pacman package: ~/.local/bin/ue-project pins ~/.local/bin/ue-radv/5a0b3ab0078f144e by hash. R64 sampled fetch test passes
  3/3 on it on Arch; stock 26.3.3 lacks the feature. It needs libdisplay-info.so.3 = package mesmerize-libdisplay-info3: never remove that.
- Later the same evening the owner had the IgnorePkg entry removed again: ue-project's private driver makes it unnecessary.
- Next: owner runs a normal update (22 packages waiting) and reboots.

## 2026-12-25 14:32 · Refraction and Magnify work again, pointers with a light rim: hdr mz28-1 INSTALLED 23:06 (live after the next login)
- mz28 = mz26 (bright rim on dark, owner's choice) + mz27 (System tray session: panel padding crash, Settings page) + refraction/Magnify fix.
  cosmic-comp 76c3c669e, top 21992bd61, Mesmerize c93c7de. 643 tests passed. Nothing pushed.
- Install state: `dist-local/cursor-glass/install-check.txt` (written after the password; "installed = tested" is good) and `pacman -Q mesmerize-cosmic-hdr`.
  By hand: sudo pacman -U upstream/cosmic-hdr/dist-local/mz28-refraction-20261225/mesmerize-cosmic-hdr-1.12.0+hdr1.mz28-1-x86_64.pkg.tar.zst
  Rollback: upstream/cosmic-hdr/dist-local/mz25-pointers-20261225. mz25-1 (every pointer shape is glass) was installed 10:41, snapper 732.
- Mesmer Glass 0.5.0 (Magnify slider) IS installed; its slider needs mz28. Old applet: dist-local/rollback/mesmer-glass-applet-0.4.1.
- OWNER RULE: tests run offscreen (NESTED_HOST=headless is the default, docs/DEBUGGING.md); ask before any test that needs the real screen.
- Traps: optional settings are written `Some(32)`; the nested harness gives no DISPLAY, xdisplay.sh finds the private Xwayland. Solid stones show neither slider.
- Evidence dist-local/cursor-glass/review.html (page.py writes it). Not proven: real HDR screen, 4K frame times of mz28.
- Next: password, one reboot (also for the move to plain Arch), owner looks at sliders and pointers. mz28 is already in /srv/mesmerize, so a normal update offers it too.

## 2026-12-25 10:00 · Leaving the CachyOS repositories: DONE, reboot pending
- Owner asked to move to plain Arch repos, keep Limine, use stock arch-update, own packages in a local repo. They want to talk before it runs.
- `dist-local/leave-cachy/leave-cachy.sh` (root), `pacman.conf`, `packages/`, `rehearsal.log`; downloads in `~/.cache/leave-cachy/pkg` (3.2 GB).
- New: `packaging/mesmerize-tuning` (replaces cachyos-settings), `scripts/local-repo.sh` ([mesmerize] in /srv/mesmerize). Uncommitted.
- Kernel stays linux-cachyos-deckify until Arch has 7.4: 7.3 has HDMI FRL off by default and no HDMI VRR (vtem) in amdgpu_dm.
- DONE 25 December 13:34: all script checks OK (log /var/log/leave-cachy.log, backup /var/backups/leave-cachy-20261225-133415, snapshot 736 and later).
  User part done 23:10: arch-update tray, xdg-terminal-exec, dead shell lines (copies in ~/.config/leave-cachy-backup). NOT rebooted yet:
  reboot, HDR, VRR, NTSYNC and zram after boot are unverified. Next: owner reboots, then scripts/boot-check.sh; Arch linux 7.4 when it lands.
- TRAP: cachyos-snapper-support's removal script deletes the snapper config and all snapshots; remove it only with --noscriptlet.
- TRAP: Limine's tools find the menu entry by os-release name; pin TARGET_OS_NAME="CachyOS" first.
- Owner said go at 10:00; the password window went unanswered, so it is still NOT run. Start: `dist-local/leave-cachy/run.sh` (pauses Anvil, asks sudo, runs as system unit leave-cachy, log /var/log/leave-cachy.log). Then: user part (delete ~/.local/share/applications/arch-update.desktop, set
  ~/.config/xdg-terminals.list to com.system76.CosmicTerm.desktop, autostart arch-update tray, drop the dead cachyos lines in ~/.zshrc and
  fish config), anvil resume, reboot, check.

## 2026-12-25 10:00 · Boot check errors fixed, INSTALLED (live after the next login, no reboot)
- session mz7, applets mz3, terminal mz5, hdr mz24-2 (only the HDR applet changed), Flux pkgrel 8, Clippy Land 2.0.0-3, Mesmer Glass 0.4.1.
  Snapper 729/730; old packages in dist-local/ and upstream/cosmic-hdr/dist-local/. Causes, numbers: BACKLOG.md.
- Nested tests (nested-run.sh, nested-settings-test.sh) give their private bus the display: portal panics per run 5 -> 0.
- Test: dist-local/boot-check-fixes/logout.py SESSION OUTDIR [PROGRAM_FOLDER] (DAEMON_DELAY=0.2), term-exit.sh TERMINAL ROUNDS.
  Trap: applet links and desktop entries are absolute; without redirecting them the INSTALLED programs are tested (final-* in misdirected/).
- Next: owner logs out and in twice (the first logout still runs the old programs), then scripts/boot-check.sh. Nothing pushed.

## 2026-12-25 09:30 · Packaging repo and updates: handoff written, DEFERRED until after the beta
- `~/Documents/to-do tasks/Mesmerize-Handoffs/HANDOFF Packaging Repo and Updates.md`. Nothing built or changed in packaging.
- Traps found: makepkg uses -march=native; Canon driver not redistributable; settings-daemon mz4 not buildable from the repo.
- Cachy-Update tray fixed on this machine only: `~/.local/share/applications/arch-update.desktop` runs `cosmic-term -e arch-update`.
- Next: nothing until the owner asks for it.
- Also written: "HANDOFF Finish Mesmerize.md" (what is left before it is an OS, with the owner's real-screen checklist), for later.

## 2026-12-25 04:15 · Desktop basics and the rest of the stones: mz23 INSTALLED (live after the next login, no reboot)
- Brief "HANDOFF Desktop Basics" (submitted for the owner's review). Owner's choices: firewall only Steam from the home network;
  GameMode and printing (Canon LBP6030w); snapshots as they are; tearing switch, default off; no scanning, input method, screen reader.
- mesmerize-cosmic-hdr mz23-1 (cosmic-comp 57083af21, smithay 4178bc905, settings f6c6eb556), mesmerize-settings mz2-1,
  mesmerize-desktop-basics 0.1.1-1, mesmerize-canon-lbp 5.10-2. mz22 was never installed; mz23 contains it. Snapper 702-704, 707/708.
- Tests: cpu 611, mesa 41, gpu 44, auto-hdr 113, e2e 0 failed; upstream/cosmic-hdr/tools/kms-guest-test.sh = compositor on vkms in a guest
  (needs qemu, virtiofsd, busybox; unpacked packages do, QEMU_ROOT=). The package build's own cpu/mesa suites ended early on a full
  /dev/shm while build-in-ram.sh said status 0: rerun by hand on the same commits, script now fails (top 0032).
- Not verified: real TV with VRR and a game, a torn frame on hardware, password store right after a login, Steam streaming from another device.
- The uncommitted "implicit pointer grab" in cosmic-comp (src/input/mod.rs, src/shell/focus/mod.rs, another session) keeps a drag in the
  window it began in and would break drag and drop between windows: do not build it in as it is.
- Next: owner logs out and in, runs scripts/boot-check.sh, drags a tab, plays a game; printer: thin lines faint, owner compares the pages.
- Evidence dist-local/desktop-basics/review.html, dist-local/glass-perf2/review.html. Nothing pushed.

## 2026-12-25 00:50 · COSMIC name and logo replaced by Mesmerize and Assle; modern-art wallpapers (INSTALLED)
- Owner asked whether the trademark must be carried (no; licences and credit stay), then to replace names/logo, then
  "remove those stock cosmic wallpapers and download royalty free modern art". The question where the logo goes was
  not answered separately: chosen App Library, its panel button, first-start setup; app icons unchanged.
- New: packaging/mesmerize-branding (rebrand.py, icons, repack-hdr.sh, README), mesmerize-apps (10 packages),
  mesmerize-settings, mesmerize-artwork (wallpapers, icon theme, looks); bumped files mz4, terminal mz4, applets mz2,
  clippy-land -2; hdr mz21-2 = the other session's mz21-1 repacked with the new Settings (pin 81afbf6dc for full builds).
- Owner's settings migrated (43 files); backup dist-local/rollback/rebrand-20261225. A user menu entry that started a
  23 December test build of Settings is in the trash. nasm installed as a build dependency.
- Next: owner logs out and in, looks. Not pushed. Evidence dist-local/rebrand/review.html; nested runner dist-local/rebrand/nested/run.sh.

## 2026-12-24 · Title bars and glass for all apps: investigated, handoff written
- `gtk-nocsd` works on this COSMIC build (Calculator, nested and live). Windows get glass only if the app asks; GTK4 can through CSS, the COSMIC-written `gtk.css` is solid. Nothing built or installed.
- Next: `~/Documents/to-do tasks/Mesmerize-Handoffs/HANDOFF App Theming and Title Bars.md`. Pictures in `dist-local/gtk-csd/`.

## 2026-12-24 08:45 · Window shadows, panel ghost, applet preview (mz16) INSTALLED

- Owner on mz15: shadow good on widgets and panel, Reveal fine; main windows had none; a hidden panel left a shadow ghost;
  wants the preview pane out of the Mesmer Glass applet.
- Cause of the ghost: cosmic-panel hides by sliding contents + blur region, the surface stays. Shadow now follows the region.
- Windows: Shadow setting moves COSMIC's window shadow; tiled windows get one, kept in the gaps. cosmic-comp 2cdc007c7,
  packaging a7dec25b2, package upstream/cosmic-hdr/dist-local/mz16-window-shadows-20261224 (snapper 668). 587 tests, 0 failed.
- mesmer-glass 0.2.2 (6b0374a) installed. scripts/boot-check.sh now also works when copied elsewhere.
- Nothing pushed. The cosmic-files mz3 "Copy path" work seen uncommitted during this round was finished by its own session (8b85f8f, installed 08:14).
- Running until the next login: mz15. Next: owner relogs and looks. Evidence: dist-local/glass-round5/review.html.
  Scene runner: dist-local/glass-round5/run.sh COMPOSITOR NAME (env SHADOW TILE WINDOWS AUTOHIDE SLOW STEPS).

## 2026-12-24 08:20 · Files: "Copy path" always in the right-click menu (INSTALLED mz3-1)

- Owner could not find it: stock shows "Copy path" only while Shift is held. Now always listed under Copy; on empty space it
  copies the open folder's path; Ctrl+Shift+C does the same. cosmic-files mesmerize/kron-menu, patch 0003.
- Tested nested with the packaged binary: menu pictures and the clipboard text for both cases (dist-local/copy-path/run1, run2).
- Not tested: search results, network folders. Needs a new Files window; the desktop icons' menu needs the next login.

## 2026-12-24 · Flux patches offered upstream

- Owner asked to send the cross-fade fix: https://github.com/franz-net/cosmic-ext-flux/issues/28 (both patches, linked at 88ef029).
- Checked first on a fresh clone of upstream main (cc9897d): 16/16 daemon tests; 4K blend 18.2 ms stock, 1.9 ms patched.
- Not tested: several monitors. Next: watch the issue for the author's answer.

## 2026-12-24 05:20 · Check before the owner's reboot

- INSTALLED mesmerize-cosmic-terminal 1:1.12.0.mz3-2 (owner's word; snapper 659/660; rollback = the mz2-1 package in dist-local).
  Owner rule: a build that passes its tests is always installed without asking.
- Source committed locally: cosmic-term mesmerize/desktop-clipboard, series.tsv + PKGBUILD + README + BACKLOG here. NOT pushed.
- Session of 23 Dec 23:35 still runs the mz13 compositor and the old applets; mz15 and applets mz1 start at the next login.
- Next: after the reboot run scripts/boot-check.sh; look at hover previews, glass pointer, shadows, terminal numbers.

## 2026-12-24 · Terminal output numbering: shell marks + gutter (asscode:mesmerize-chat), INSTALLED 05:20 (see above)

- Now: package mesmerize-cosmic-terminal 1:1.12.0.mz3-2 built in dist-local (sha256 f3d5e08e...549). Not installed.
  Install: pkexec pacman -U <abs path>; then open a new terminal window (no logout or reboot needed).
- Done: vte + alacritty_terminal OSC 133 patches (packaging/mesmerize-cosmic-terminal/*-osc133.patch, tests 3/3);
  cosmic-term gutter (terminal_box.rs draw_line_numbers, left-aligned, drawn only); bash/zsh shell integration
  (res/shell-integration, src/shell_integration.rs, applied only to the default shell); unit tests 25/25;
  scripts/test-shell-integration.py PASS (bash and zsh, pty).
- Fixed this round: deadlock (gutter re-locked the terminal mutex inside draw, blank window); first digit clipped.
- Verified: nested cosmic-comp (isolated private session) with packaged binary: numbers 1..58 on env output.
- NOT verified: live desktop, scrolling with numbers, copy/paste with numbers, performance, scrollback trimming.
- Evidence: dist-local/gutter-test/review.html (dark, screenshots embedded).
- Owner rule (2026-12-24): finish, don't list; ask via ask_owner only for real unknowns.

## 2026-12-22 (early) · Terminal clipboard: readline change moved into Mesmerize readline (asscode:mesmerize-chat)

- Owner: "repo is in documents folder like all the rest" (~/Documents/readline, savannah clone) and chose "Ship Mesmerize
  readline" instead of the profile.d/INPUTRC package; then chose to let the hand-edited /etc/inputrc go to .pacsave.
- ~/Documents/readline branch mesmerize/desktop-clipboard 878c42b on readline-8.3 p6 f95e814: readline.c
  bind_desktop_paste_key() (Ctrl+V = empty macro in emacs and vi-insert, after built-in bindings, before init files;
  macros survive the tty special-char rebinding, bind -r does not).
- packaging/mesmerize-readline (new): PKGBUILD 8.3.6.mz1 (provides readline=8.3.6 + libs, conflicts readline, backup
  etc/inputrc, check() runs ctrl-v-default.c on the built lib). Tests moved here from mesmerize-cosmic-terminal.
  packaging/mesmerize-cosmic-terminal: single package 1.12.0.mz2, depends mesmerize-readline; readline-defaults dropped.
- Built (dist-local/readline-desktop/build-packages.sh): readline 13 s, check 4/4; terminal 391 s, 5/5 tests.
  Same 47 files, soname, NEEDED and 892 exported symbols as CachyOS readline 8.3.6-1.1.
- Tests (isolated): C test candidate 4/4, control fails both Ctrl+V checks. Throwaway pacman root: stock (garbage) ->
  Mesmerize (fixed, edited /etc/inputrc -> .pacsave, stock inputrc installed) -> edit + pkgrel2 (fixed, edit kept) ->
  rollback to stock (garbage back). First run had wrong package dirs (kept as upgrade-test-try1-wrong-args).
  Nested packaged mz2 terminal: identical with system readline and mesmerize-readline (the terminal never sends ^V);
  the readline layer matters for terminals that pass ^V, shown by the PTY login test.
- Review: dist-local/term-clipboard/review.html (make.py). Not installed. Readline fixes from Arch now need a Mesmerize
  rebuild. Mesmerize working tree also shows TRADEMARK.md deleted (not by this session; left alone).

## 2026-12-21 (late night) · Terminal desktop clipboard defaults (asscode:mesmerize-chat)

- Owner asked: permanent Mesmerize terminal clipboard defaults (Ctrl+V paste by the terminal, Ctrl+C copy else
  SIGINT, bracketed paste kept, no readline Ctrl+V quoted-insert, custom shortcuts must not silently override,
  readline config packaged, no immutable files/enforcement scripts). Owner chose: reserve Ctrl+C/Ctrl+V; ship their
  own COSMIC Terminal shortcut set as defaults ("no emacs": Ctrl+A/F/T/W go to the terminal); inputrc only drops
  Ctrl+V (no editing-mode lines).
- Found: owner's shortcuts_custom had Ctrl+C=Copy + stock Ctrl+c disabled -> no SIGINT; upstream capture saves "C"
  while defaults use "c" (both bound, hash order decides) -> fixed with Binding::canonical. Owner's /etc/inputrc
  (readline-owned) was hand-edited 22:14 with "\C-v": "" (left alone; now redundant).
- cosmic-term branch mesmerize/desktop-clipboard 0f5d9bc: shortcuts.rs (defaults, reserved_bindings, canonical,
  effective_custom, 5 new tests incl. testdata/owner-shortcuts-2026-12-21.ron), main.rs (capture refusal, lock rows).
  cargo test 17/17, 0 warnings.
- packaging/mesmerize-cosmic-terminal (Mesmerize 87fa0e7): split PKGBUILD -> mesmerize-cosmic-terminal (replaces
  cosmic-terminal) + mesmerize-readline-defaults (/etc/profile.d/mesmerize-readline.sh -> INPUTRC=
  /usr/share/mesmerize/readline/inputrc: $include /etc/inputrc, "\C-v": "", $include ~/.inputrc). Packages in
  dist-local/mesmerize-cosmic-terminal-1.12.0.mz1-1/ (makepkg 388 s, check 5/5). Not installed.
- Tests (all isolated): nested cosmic-term with EI keys (cosmic-hdr cfddbdb82 eikeys.c): 4 runs + packaged binary,
  candidate copies selection, bracketed 2-line paste, ^C when nothing selected, SIGINT, bash runs pasted lines; stock
  shows ^V/quoted-insert (^M), stock+owner file shows no SIGINT. Readline PTY fresh-login tests (tests/readline-pty.py,
  readline-test.sh) control vs candidate. Throwaway pacman root (tests/pkg-upgrade-test.sh): stock -> mesmerize ->
  pkgrel2 -> readline reinstall over edited /etc/inputrc -> removal, all as expected.
- Review: dist-local/term-clipboard/review.html (make.py). Next: owner installs both packages + relog; check
  cross-app clipboard and real login.

## 2026-12-21 (night) · Desktop right-click "Live wallpaper" flyout for Kron Shuffle + Flux (asscode:mesmerize-chat)

- Owner asked: wire the Kron Shuffle README controls into a new flyout in the desktop's blank-area right-click menu.
- cosmic-files branch `mesmerize/kron-menu` c0827db on epoch-1.12.0: `src/kron.rs` (state via systemctl --user /
  busctl Flux Playing+Source, folder from ~/.config/kron-shuffle/config.json; controls Next=SIGUSR1, Pause/Play=Flux
  D-Bus, Shuffle=start/stop, Start at login=enable/disable, Restart, Open video folder), `menu.rs` live_wallpaper_menu
  (menu::Item::Folder), `app.rs` Kron* actions/messages (spawn_blocking; refresh on desktop right-click), en ftl strings.
  Hidden when kron-shuffle is not installed (then pixel-identical to stock).
- Tests: cargo test --lib 48/48 (3 kron). Nested private session with stub systemctl/busctl/cosmic-files (SIMULATED,
  real service untouched; only read-only is-active/is-enabled/get-property run on the host to check formats): all 9
  controls sent the right command, states shown correctly, 0 panics. Control = stock applet from the same tag.
- Package: packaging/mesmerize-cosmic-files (PKGBUILD + patch) -> dist-local/mesmerize-cosmic-files-1.12.0.mz1-1/
  mesmerize-cosmic-files-1:1.12.0.mz1-1-x86_64.pkg.tar.zst sha256 8cd5a35c...5097, check() 3/3, makepkg 550 s.
  Packaged applet tested nested too. Not installed. Nothing pushed.
- Test tools cosmic-hdr d5b284e62: eipointer MZ_CLICK=right; nested-settings-test.sh rclick/move/PAGE=-.
- Review: dist-local/kron-menu/review.html (make.py). Next: owner installs (sudo pacman -U ...) + relog, checks with
  the real Flux (Pause, Next while paused, Restart).

## 2026-12-21 (late) · Mesmerize Desk removed; its theme settings in COSMIC Settings > Appearance (asscode:mesmerize-chat)

Owner: Desk and its wallpaper/display parts go, nothing retained; theme settings into Appearance, existing sections,
duplicates removed, libcosmic design language. Owner switched to a Rust wallpaper player (not this repo).
Done:
- Removed: installed ~/.local/share/net.byteswarm.MesmerizeDesk (via its --uninstall, then rm), 3 menu entries,
  mesmerize-wallpaper.service unit, ~/.config/net.byteswarm.MesmerizeDesk (prefs, theme backups). Repo: 777f0ee.
  Left: ~/.local/share/icons/default/index.theme (active X11 pointer, "Set by Mesmerize Desk").
- cosmic-settings mesmerize/settings 4e4f595ec: appearance/look.rs + Saved themes "Keep icons when switching themes";
  Toolkit theming "GTK app style", "KDE and Qt apps follow the theme", "Themes in each toolkit" + Match COSMIC.
  Config net.mesmerize.Theme v1 keep_icon_theme / kde_follow. cargo test 79/79, 0 warnings.
- cosmic-settings-daemon ab982eb (submodule) + packaging mesmerize-cosmic-settings-daemon 1.12.0.mz3 (a6ff937): KDE
  colour scheme twin + COSMIC icons follow on mode change when kde_follow is on. cargo test 11/11.
- cosmic-hdr mesmerize/main abcab22e7: nested-settings-test.sh (private UI test; outer kwin private too), xresize.c,
  eipointer MZ_CLICK/MZ_SCROLL. c21e99180: PKGBUILD mz7 (owner chose mz6 compositor + new settings).
- Nested evidence dist-local/look-check/ (control = installed stock settings, same commit): Match COSMIC, KDE follow
  (BreezeLight->BreezeDark), GTK pair applies Mineral-Glass-Dark, Keep icons (control/off -> Cosmic icons, on -> kept).
  Review dist-local/review-appearance/review.html (make.py).
Not verified: real desktop (needs mz7 + daemon mz3 installed, relog); daemon mode-switch path live.
Note: Mesmerize/Documents/MesmerPaper and MesmerWidget appeared 21:20/21:33, not created by this session; untouched.

## 2026-12-21 · Automatic VRR: kernel-tested support, refusals with a reason (mz6, asscode:mesmerize-chat)

Cause (both, as asked): Automatic was rejected incorrectly AND had no path for a display needing a modeset.
- Smithay `vrr_supported` returned RequiresModeset for every HDMI connector without testing (amd issue 2200).
  cosmic-comp then refused Automatic on a config change ("Requested VRR mode unsupported", journal) and, at
  output init, quietly turned it into Disabled and wrote that into the config.
- Owner chose "Real test + live toggle"; TV is a TCL T7 (late 2025).
Done (pacing code untouched; vrr_glide/timings unchanged):
- smithay `mesmerize/smithay-vrr-test` 6b2579966: TEST_ONLY commit of the current state with VRR_ENABLED
  flipped, no ALLOW_MODESET. Untestable (inactive/modeset pending) keeps HDMI conservative. Test added.
- cosmic-comp `mesmerize/vrr-glide` f0d8a489a: `kms/vrr_policy.rs` (mode acceptance apart from pacing; owner
  override MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET=connector-or-model,... for displays that blank on toggles);
  init warns instead of silently disabling; Automatic requested during the pending modeset is retested after
  the first frame (surface thread RetestAutomatic); config change re-asks the kernel and bails with mode,
  output and reason. 4 tests. Logs under cosmic_comp::vrr.
- RAM checks: smithay lib 85/85, cosmic-comp lib 74/74, 0 warnings (dist-local/vrr-auto-check/).
- cosmic-hdr `mesmerize/main` f88c2c0c2: packaging/ci/vrr-modes-live.py (`test-hdr.sh vrr-live`): live check
  of true/automatic/false (CLI exit, KDL state, journal, CRTC VRR_ENABLED via modetest, owner TV answers),
  restores the mode, JSON receipts in dist-local/vrr-modes/. Offline tests tools/distro/tests/test_vrr_modes.py
  (in the cpu suite). Read-only probes verified on the live system (CRTC 123, VRR_ENABLED 1, KDL parsed).
- 9ab3ad88a: PKGBUILD mz6 (_top f88c2c0c2, _comp f0d8a489a, _smithay 6b2579966).
Known limits: a client bound before the post-first-frame retest keeps the old availability until the next
output update. A display that blanks on a toggle is invisible to the kernel test: owner's eyes + override.
Next: owner installs mz6, relogs, runs `sh packaging/ci/test-hdr.sh vrr-live` from upstream/cosmic-hdr.

## 2026-12-21 · Desktop VRR glide (owner's VRR_Glide_Handoff.md, asscode:mesmerize-chat)

Stage: code committed and unit-tested, mz4 package built in RAM; live test on the TV is the owner's.

Owner: flicker any time VRR is on (typing, mouse; also in games); output `vrr: force`. Chose desktop pacing
first, game-side pacing later as its own option; activity = any input + steady moving content.

Done:
- Checked the brief against Linux v7.3.10 `freesync.c` / `amdgpu_dm_connector.c` (not 7.3.8): same
  thresholds, max capped at the mode rate, floor rounding. TV (TCL, HDMI-A-1, 3840x2160@120.000) EDID:
  range limits 50-75 Hz, AMD FreeSync block 48-240 Hz (amdgpu uses the latter for HDMI).
- vrr-glide 0.1.0 archive (owner's ~/Downloads, sha256 d8e03232...) re-run: 37 tests, 38/38 mutants caught,
  clippy clean.
- cosmic-comp `mesmerize/vrr-glide` 99edb76ce + eb2678bd6 (release builds log target `cosmic_comp::vrr` at
  info) on mesmerize/comp 99a100869: `vrr_glide.rs` as delivered,
  pacer in `Timings`, 1 px damage element in both render paths (HDR goes through postprocess), input and
  sustained-damage activity, AMD FreeSync block parser; strictest minimum wins (TV: 50 Hz -> idle 65.6 Hz,
  slowest 15.25 ms vs driver insertion above 19.583 ms). Env tuning `MESMERIZE_VRR_GLIDE*`, `=0` turns it off.
  `cargo test --lib`: 69/69 (8 new). Smithay check: the damage element can't go on cursor/overlay planes.
- cosmic-hdr main 7fd6cc17b: PKGBUILD mz4 pins comp eb2678bd6. Owner installed meson for the build. A first
  mz4 build was stopped after 21 min to add the release logging (RAM cleaned, nothing kept).
- mz4 package `dist-local/mesmerize-cosmic-hdr-1.12.0+hdr1.mz4-1-20261221-1655/` (sha256 1c811f8d...78bf):
  makepkg 1155 s, CPU suite 527/527, Mesa 24/24. Review `dist-local/review-vrr-glide/review.html`
  (`python3 -I make.py` rebuilds it).

- Owner test of mz4 (relogged 18:08): pacing limits logged correctly (min 50, slowest 15.25 ms); idle sat
  steady at ~63 Hz, but the repro, a static dark grey FULLSCREEN window, still jumped 120<->48: mz4 left every
  fullscreen window unpaced. The video wallpaper is the owner's FFmpeg Desk player (no GStreamer anywhere;
  brief 03 never started). Owner chose "steady rate, latest frame wins" and wants 120 Hz when nothing moves.
- mz5: cosmic-comp 08d773c63 (static/slow fullscreen windows paced; a fullscreen client rendering >= 30 fps
  drives VRR and keeps it until it leaves fullscreen; every pacing change logged with its reason) and
  b984ba913 (default holds the top rate; MESMERIZE_VRR_GLIDE_IDLE=1 restores the idle glide). cargo test 70/70,
  0 warnings. cosmic-hdr main 270801b50 pins it.
- mz5 package `dist-local/mesmerize-cosmic-hdr-1.12.0+hdr1.mz5-1-20261221-1823/` (sha256 ad1c6637...d2e6):
  makepkg 1023 s, CPU 528/528, Mesa 24/24, embeds b984ba913. Waiting for the owner's install + relog.

Next (older): owner installs mz4 and tests on the TV (refresh readout, MESMERIZE_VRR_GLIDE_LOG=1); then game-side
pacing as a separate option. Not verified: anything on a display.

## 2026-12-21 · Mesmerize 02: Mineral Glass Dark/Light themes (asscode:mesmerize-chat)

Stage: built and tested in isolation; waiting for the owner's review. Nothing installed or published.

Done:
- `mesmerize-theme bake SPEC OUT` (b229a2d): builds COSMIC theme bundles with ThemeBuilder; used for the
  Mineral Glass Dark/Light bundles in `~/Documents/mineral-glass/themes/cosmic/bundles`.
- `cosmic-settings-daemon` branch `mesmerize/gtk-twin` 584be79 (on epoch-1.12.0): a COSMIC theme sets the GTK
  theme of the same name ("Mineral Glass Dark" -> Mineral-Glass-Dark), remembered in
  `$XDG_STATE_HOME/cosmic-settings-daemon/gtk-theme-followed` and reverted to adw-gtk3 when leaving it; a
  -Dark/-Light pair follows the mode. 7 unit tests.
- `packaging/mesmerize-cosmic-settings-daemon` (867aa76): package 1:1.12.0.mz2-1 in
  `dist-local/mesmerize-cosmic-settings-daemon-1.12.0.mz2-1/` (sha256 5105906a...5774). Arch's thin-LTO patch
  is left out: with lld it drops libspa's C shim (undefined spa_pod_*_libspa_rs at link).
- Isolated COSMIC test (mineral-glass `validation/cosmic/theme-test.sh`): real clicks in Settings picked
  Mineral Glass Dark, then Light, then stock COSMIC Dark; GTK followed each time.
- Found: an earlier run's D-Bus-activated dconf used the real HOME (icon-theme and button-layout written);
  both restored from the owner's own config. The harness now exports the private folders before starting buses.
  `packaging/arch-mesmerize/nested-cursor-test.sh` in upstream/cosmic-hdr still starts its outer KWin with
  the real HOME (it writes ~/.config/kwinoutputconfig.json Virtual-0 and ~/.cache/kwinsession.kcache): fix
  before its next use.

Next: owner review of `~/Documents/mineral-glass/build/mg02/review.html`; install of the daemon package is the
owner's (`sudo pacman -U ...mz2-1-x86_64.pkg.tar.zst`).

## 2026-12-21 · Mesmerize 01: mesmerize-cosmic-hdr base package (asscode:Mesmerize-01)

Stage: package built and tested; waiting for the owner's install (sudo) and live check.

Done:
- `upstream/cosmic-hdr` local branch `mesmerize/main`: `packaging/arch-mesmerize/` (PKGBUILD derived
  from upstream's, `build-in-ram.sh`, `nested-cursor-test.sh`, `eipointer.c`). It builds libdisplay-info
  0.3.0 for headers only, adds `-L native` so it links `.so.3`, and `package()` refuses `.so.4` or an RPATH.
- Found and fixed a cursor fault in upstream cosmic-comp (scalable cursor support `01b79c3ea`): an SVG
  cursor anywhere in the theme's inheritance (via `default` -> MineralKiteMesh -> breeze_cursors)
  replaced the picked Xcursor theme. Fix `mesmerize/comp` f41065b12, with a unit test.
- Package `mesmerize-cosmic-hdr 1.12.0+hdr1.mz2-1` (sha256 70a58adf...e6fa): CPU tests 519 passed,
  0 failed; Mesa 24 passed. mz1 (without the fix) is kept for comparison.
- Private nested test (kwin --virtual, Xwayland, cosmic-comp X11, EI pointer): the installed build never
  reloads the cursor; mz1 fails with an SVG-inheriting user default; mz2 passes 5/5, clean, and with
  MineralKiteMesh.
- Rollback package copied to `dist-local/rollback/` (binaries identical to the installed ones).

Next:
- Owner: `sudo pacman -U` the mz2 package, log into COSMIC (HDR), pick cursor and icon themes, check HDR/VRR.
- Possibly: retire Mesmerize Desk's `~/.local/share/icons/default` (brief 06); upstream the cursor fix
  (needs the owner's go).

Review: `dist-local/review-mesmerize-01/review.html`

## 2026-12-21 (later) · mz3 with the owner's KMS VRR fix

- Repo now lives in ~/Documents/Mesmerize; ran `git worktree repair` after the move.
- Owner commit `mesmerize/comp` 99a100869 "Fix KMS VRR state notification ordering" (on top of f41065b12).
- `mesmerize/main` 54f989cd4: pkgver 1.12.0+hdr1.mz3, _comp = 99a100869.
- Package mesmerize-cosmic-hdr-1.12.0+hdr1.mz3-1 (sha256 c24923a2...0997): CPU 519 passed / 0 failed,
  Mesa 24 passed, links libdisplay-info.so.3, embeds 99a100869. Nested cursor test still passes, no panics.
- Not verified: VRR itself (needs the real display after install and reboot).

## 2026-12-23 — README rewritten
- README.md replaced with the owner's Mesmerize text (old Rustoleum-era README dropped). Added a version line under the title (no Mesmerize release version exists; base is the epoch-1.12.0 tag) and one line of links in Building. Committed README only (desktop git); nothing pushed (no origin remote).

## 2026-12-23 — Process Recovery Policy adopted
- Owner's policy added verbatim as `docs/architecture/process-recovery.md`, with a scope note and a table of
  where the epoch-1.12.0 code stands against it (read from source, nothing tested). Linked from README.
- Documentation only: no code, package or installed service changed.
- Next: decide on the proposed additions (health checks, failure budget + quarantine, user-visible report,
  compositor crash survival), then implement in cosmic-session first.

## 2026-12-23 (later) — Process recovery: approved architecture, audit, supervisor, isolated qualification

Stage: built and tested in isolation; package built; **not installed, never run with the real components**.

Done:
- `docs/architecture/process-recovery.md` now carries the owner's approved refinements;
  `docs/architecture/process-ownership.md` is the audit (cosmic-session, launch-pad 3349902d read in full, systemd user
  units of this machine) plus what was built and what is open.
- `cosmic-session` branch `mesmerize/recovery` (3e6d081, 2695045): `src/recovery/` (engine, services, runtime, ledger),
  bus interface `net.mesmerize.Recovery1`, a11y through desired state, launch-pad left with the compositor only
  (no own restart), compositor restart backoff, upstream's 2 s sleep at session end removed.
- Tests: 27 deterministic engine tests; 14 scenarios on the real binary in a private world
  (`cargo test --no-default-features --features fault-injection -- --test-threads=4`); OOM evidence against the real
  systemd user manager (`-- --ignored oom`). All pass.
- Control against unmodified upstream: `dist-local/recovery/control.json` and `candidate.json`.
- Package `mesmerize-cosmic-session 1:1.12.0.mz1-1` in `dist-local/mesmerize-cosmic-session-1.12.0.mz1-1/`
  (sha256 5796d011...37d1). First build failed check() on a socket path longer than 107 bytes under makepkg's TMPDIR
  (test harness fault, fixed; logs in `dist-local/recovery/package-try1-failed-check/`).

Lessons:
- Never build the session tests with the systemd feature: the binary would start and stop the real
  cosmic-session.target. The test file refuses to compile that way.
- The test session's PATH must hold only the stand-ins; with /usr/bin on it the real cosmic-greeter was started once
  in the private world (it exited at once; nothing else happened).
- A Rust program swallows the first SIGSEGV sent from outside (its stack-overflow handler); send it twice.
- zbus answers Peer.Ping only when the object server runs.
- systemd keeps an OOM-killed scope as failed with Result=oom-kill until reset-failed: that is the evidence used.

Open (in this order):
1. Qualify with the real components: nested first, then the HDR session, with the stock package as the way back
   (`/var/cache/pacman/pkg/cosmic-session-1:1.12.0-1.1-x86_64_v4.pkg.tar.zst`).
2. Settings page for the ledger (cosmic-settings).
3. Decide restart-on-hang per component after live observation.
4. Review the systemd user services (Flux, Kron Shuffle, Ass Reconnect, widgets) against the policy.
5. Diagnostic safe mode; session-preserving compositor recovery (investigation).

Review: `dist-local/recovery/review.html`

## 2026-12-23 — process recovery: mz2 installed

- Nested run with the real components (dist-local/recovery/nested-real.py, runs nested-real-1 and -2). Run 1 exposed a
  fault: without logind cosmic-greeter exits 0 after unlock and was restarted (lock screen came back). Fixed in
  cosmic-session mesmerize/recovery 3e204a8 (`clean_exit_finishes`, phase `finished`). Run 2 passed every step.
- Package mesmerize-cosmic-session 1:1.12.0.mz2-1 (check: 28 engine + 15 real-binary tests passed), sha256 c47c7e09…54c7,
  in dist-local/mesmerize-cosmic-session-1.12.0.mz2-1/. Mesmerize 9a77592 pushed to GitHub main.
- INSTALLED on the owner's word with pkexec pacman -U (replaced cosmic-session 1:1.12.0-1.1). Snapper root 619/620.
  Running session keeps the old binary until logout. Rollback: stock package in /var/cache/pacman/pkg/ or snapshot 619.
- Not verified: a real login/logout with the packaged build, the HDR session, scopes per component, screen reader.
  Open finding: cosmic-osd did not answer Peer.Ping in the nested session (it does on the live one).
- Next: owner logs out and in (Mesmerize first, then MesmerizeHDR); then read
  ~/.local/state/mesmerize/recovery/ledger.json and `journalctl --user -b -t cosmic-session`. Later: Settings page for
  the ledger, restart-on-hang per component, systemd user services review, safe mode, compositor session preservation.

## 2026-12-23 — first real login on the recovery supervisor; mz3 installed

- Owner rebooted into MesmerizeHDR on mz2. Checked with the owner's method `journalctl -b -p 3` (now in
  docs/DEBUGGING.md and scripts/boot-check.sh): 12/12 ready, 0 failures, no core dumps, scopes per component.
- Fault found: wrong "cosmic-osd is not responding" notice (CosmicOsd name sits on a connection that answers nothing).
  Fixed in cosmic-session mesmerize/recovery d98ee91 + 8ea6d15 (probe on com.system76.CosmicOnScreenDisplay; stand-in
  mirrors the real one). Package 1:1.12.0.mz3-1, sha256 49ebacc8…6dfd, INSTALLED; takes effect at next login, unverified.
- Outside the repo: ~/.config/systemd/user/kron-shuffle.service After= line now also names graphical-session.target
  (systemd dropped the unit at every login since 22 Dec, ordering cycle). Started by hand; login start unverified.
- Pre-existing error lines, not touched: fstab entry for absent disk a3bb802a… (90 s wait), agent-rules-check DRIFT
  (owner's files), Bluetooth host down, "Failed to sync with greeter", cosmic-comp session socket read error.
- Next: owner logs out/in; run scripts/boot-check.sh; expect no cosmic-osd notice and kron-shuffle active.
- 2026-12-23 later: scripts/boot-errors.py added (owner asked for a record of errors checked for recurrence); called by
  boot-check.sh; backfilled from the 3 boots in the journal. Owner still has to log out/in for mz3.
- 2026-12-23 06:36 owner logged out/in: mz3 running. Verified live: 12/12 ready, cosmic-osd healthy with no false
  notice, kron-shuffle started by itself with no ordering cycle. Earlier (05:41, mz2) one real recovery:
  cosmic-files-applet panic "Create pixel map" (iced tiny_skia compositor.rs:207) during scale change, back in 3.1 s;
  defect itself open.

## 2026-12-23 — login screen (SDDM)
- Cause of the huge on-screen keyboard: cachyos-kde-settings sets Current=breeze (gone with KDE) + InputMethod=qtvirtualkeyboard
  -> embedded fallback theme with permanent keyboard; also CompositorCommand=kwin_wayland (gone) -> failed start, X11 fallback.
- Installed sddm-astronaut-theme (Keyitdev, GPL-3.0+, abb3163) to /usr/share/sddm/themes; /etc/sddm.conf.d/10-mesmerize-greeter.conf
  (Current=sddm-astronaut-theme, DisplayServer=x11-user). Test mode only; real login screen unverified until a logout.
  Placeholder until the owner's own theme. Evidence dist-local/sddm-theme/review.html.

## 2026-12-23 — repo brought up to date with what is installed
- packaging/mesmerize-cosmic-hdr/: all 26 local cosmic-hdr commits as patch series + PKGBUILD mz8 (they existed only on disk).
- packaging/mesmerize-cosmic-settings-daemon/mz4-local/: sources of installed mz4 (needs local libcosmic fork; PKGBUILD to do).
- README: milestone 23 Dec 2026. Removed leftover package mesmerize-readline-defaults (superseded by mesmerize-readline).
- Verified: COSMIC PR template (cosmic-epoch, cosmic-comp, cosmic-settings) requires "no LLM generated content" -> nothing
  of ours is offered to pop-os; cosmic-hdr (FisiFla) is itself AI-assisted and can take the patches.
- Still uncommitted in upstream/cosmic-hdr: staged two-login-entry rename (superseded by the owner's wish for ONE login
  entry), PKGBUILD mz8 pins, cosmic-comp implicit pointer grab (src/input/mod.rs, shell/focus) - not in the installed build.

## 2026-12-23 07:24 — one login entry; patches offered to cosmic-hdr
- Owner: block only System76/COSMIC (no-AI rule); offer to FisiFla -> issue https://github.com/FisiFla/cosmic-hdr/issues/1
  links packaging/mesmerize-cosmic-hdr (no fork). Licences/credits in that folder's README; root LICENSE now tracked.
- One login entry "Mesmerize": mesmerize-cosmic-session 1:1.12.0.mz4-1 (start-mesmerize; cosmic.desktop renamed) and
  mesmerize-cosmic-hdr 1.12.0+hdr1.mz8-2 (repack of mz8-1 without cosmic-hdr.desktop) INSTALLED. Snapshots 627/628.
  Running session still mz3 supervisor. Unverified: real login through the entry, real SDDM theme.
- Open: HDR switch revert timer; implicit pointer grab edits (uncommitted, unbuilt); staged two-entry rename in
  upstream/cosmic-hdr is superseded (left staged).
- 07:55 owner relogged through the single entry: start-mesmerize -> HDR compositor, supervisor mz4, 12/12 ready; SDDM theme loaded on the real greeter. DisplayServer=x11-user only applies after sddm restarts (next reboot).

## 2026-12-23 08:06 — clipboard with memory
- Installed Clippy Land 2.0.0 (AUR recipe, built in RAM, 202 tests) + wl-clip-persist 0.5.0 + wl-clipboard (repos).
  User service wl-clip-persist.service enabled; applet added to panel right wing; Super+V -> --toggle.
- Verified live: copy survives source exit; history popup shows entries. Unverified: Super+V key, autostart at next login, images.
- Recorded in packaging/mesmerize-clipboard/ (not yet a Mesmerize package). Evidence dist-local/clipboard/review.html.
- 08:10 panel applet-list edit made cosmic-panel restart all applets (exit 137 lines) and broke the notifications->applet socket (Broken pipe on each notification; upstream fragility). Fixed live with Recovery1 Stop/Start cosmic-panel (pair restarted with new sockets). Idea: supervisor could offer 'reconnect panel' or detect this.

## 2026-12-23 08:30-10:05 — owner's first-task list (items 1-4)
- fstab: removed the entry for absent drive a3bb802a…, 4 TB line now nofail + 10 s device timeout; findmnt --verify clean;
  backup /etc/fstab.before-20261223.
- mesmerize-cosmic-files 1:1.12.0.mz2-1 INSTALLED: patch 0002 (libcosmic iced tiny_skia: no panic when buffer and view
  differ in size during a scale change; Outdated -> redraw). Not reproduced or seen fixed live.
- mesmerize-cosmic-session mz5 then 1:1.12.0.mz6-1 INSTALLED (cosmic-session mesmerize/recovery 83268ad): panel/notifications
  pair relinked by itself on "Failed to notify applet"; Process protection switch (SetProtection, ledger `protection`,
  default on); Status bus call. 29 engine + 17 real-binary tests. Failed tries: mz5 try1 (test), try2 (half-finished code
  committed by a running job), mz6 first build (`scripts/build-package.sh` takes the folder NAME, not packaging/NAME).
- mesmerize-cosmic-hdr 1.12.0+hdr1.mz9-1 INSTALLED (cosmic-settings mesmerize/settings 592d3f98d): System & accounts ->
  Process protection page (switch, short description, three counts). Same compositor/smithay commits as mz8.
  cosmic-hdr top commit for PKGBUILD mz9 + nested-settings-test NESTED_HOST=winit (KWin is gone from this machine).
- agent-rules check traced (report only, nothing changed there): DRIFT comes from `git status` not being clean
  (PROGRESS.md, check.sh, two .bak files); CORE_RULES.md unchanged. Proposed to the owner: root-owned immutable mirror in
  /etc/agent-rules + cmp.
- Running session is still supervisor mz4 until the owner logs out and in. Unverified live: page against the real
  supervisor, icon crash fix, notifications relink.
- Next: item 5 (Mineral Glass theme chooser in the applet, all glass surfaces, eww widgets, cursor) needs the owner's
  decisions first. Still open: HDR switch revert timer, safe mode, settings-daemon mz4 PKGBUILD, implicit pointer grab edits.
- Evidence: dist-local/protection-page/review.html.

## 2026-12-23 10:10-11:00 — glass lens in the compositor, scale dropdown, Flux fix
- Owner tested scale limits (down to 56%): cosmic-files-applet "Create pixel map" panic again at 09:44 on the still
  running mz1 (recovered in 3.1 s), Flux daemon panicked 11 times (index out of bounds), compositor logged
  "Failed to draw to offscreen render target" at 56%. Scale set back to 150% with cosmic-randr on the owner's request.
- mesmerize-cosmic-hdr 1.12.0+hdr1.mz10: cosmic-comp f1d99b625 (src/backend/render/glass.rs: lens stage on every blurred
  surface, values from net.mesmerize.Glass; refraction 0 = plain blur as before) + cosmic-settings b15d39c9b (scale
  dropdown 50-200% in 10% steps; the applied scale is always listed). Nested: compositor starts, no shader errors,
  dropdown opens. NOT seen: the lens on a real frosted surface (the nested session has none over a detailed backdrop).
- Flux: upstream/cosmic-ext-flux branch mesmerize/frame-gates fa4890b on cc9897d; packaging/mesmerize-cosmic-ext-flux
  (pkgrel 3). Cause of the crash: cross-fade stretched an old-size frame with the new decode size. 15 tests.
  Not yet offered upstream (check their contribution rules first, then an issue linking the patch).
- Found: eww widgets and the themed cursor never request blur, so they get no glass yet (needs a compositor rule).
- Open from the owner's new list: VM test of process protection (every part, only user input disables),
  eww + cursor glass, lens look to be judged live.

## 2026-12-23 11:05-12:30 — glass behind widgets, one frost, applet system sliders, Flux fade, cursor switch
- Owner on mz10 (live): lens on almost every surface; not on eww widgets and the mouse; applet Frost / Reveal / Shadow
  did nothing; colour fringe too wide; slowdowns that turned out to be the wallpaper cross-fade; cursor cut off at the
  bottom in every theme. Owner then asked: tie the applet's Frost to COSMIC's own frost and add COSMIC's glass opacity
  to the applet, tied the same way ("one moves the other").
- INSTALLED mesmerize-cosmic-hdr 1.12.0+hdr1.mz12-1 (cosmic-comp 4253a494e; snapper 642). New: glass behind layer
  surfaces with namespace gtk-layer-shell / eww / mesmer-glass (corner radius 24, store key widget_radius); Reveal
  (uniform lens3); Colour fringe from the store (aberration, default 0.2); frost is the theme's only; live switch
  `cursor_plane` (false = pointer drawn into the frame instead of the HDR cursor plane). mz11 was built but never
  installed (it had a private frost key). Nested (winit) with a test eww widget: glass behind it, reveal 0.45 shows
  the backdrop through; no shader errors. NOT seen on the real desktop yet.
- mesmer-glass 0.2.1 (2d0a6d8 + docs) installed to ~/.local/bin: Frost and Glass opacity read/write the COSMIC theme
  (frosted, alpha_map; dark + light + builders; themes rebuilt 180 ms after the slider rests; follows changes made in
  Settings); Colour fringe slider. 7 tests (one writes and reads back in a private config folder). Slider movement was
  not driven in the nested run (wheel injection did nothing there).
- INSTALLED cosmic-ext-flux-git ...cc9897d-5: fade 0.5 s (upstream's), drawn per video frame / every 16 ms instead of
  per display refresh, threaded blend (1.5 ms for 4K). upstream/cosmic-ext-flux mesmerize/frame-gates d728bde. 16 tests.
- Cursor cut off at the bottom: NOT fixed. Read the whole path (cursor.rs, kms/surface stage 1 texture, hdr_cursor
  encode, smithay cursor plane copy) without finding a wrong size. MineralKiteMesh's image is tall (rows 1-45 of 48),
  so any loss of a few bottom rows shows. Next step is the live switch after the owner's login:
  `echo false > ~/.config/cosmic/net.mesmerize.Glass/v1/cursor_plane` (back: `rm` the file). Whole cursor then = the
  fault is in the HDR cursor-plane path (encode or hardware plane); still cut = stage 1 / theme scaling.
- Not started: glass for the MineralKiteMesh cursor (needs the cursor drawn in the frame + a mask by its alpha);
  shadows on glass (the applet's Shadow slider only changes its preview); VM test of process protection.
- Evidence: dist-local/glass-widgets/review.html.

## 2026-12-23 15:10-16:00 — pointer cut off at the bottom: fixed by drawing it into the frame (mz13)
- Owner tried the live switch on mz12: cursor_plane=false -> pointer whole; removed -> cut off again; set again -> whole.
  So the fault is in the HDR cursor-plane path (hdr_cursor encode or the hardware plane), not in the scaling before it.
- INSTALLED mesmerize-cosmic-hdr 1.12.0+hdr1.mz13-1 (cosmic-comp 9b2004802; snapper 649/650): the pointer is drawn into
  the frame by default; `cursor_plane` = true in net.mesmerize.Glass puts it back on the plane. Active after next login;
  until then the owner's switch file does the same.
- Root cause in the plane path NOT found. Reported to upstream: https://github.com/FisiFla/cosmic-hdr/issues/2 (a bug report; our default switch is a workaround, not a patch for them).
- Journal lines "Failed to render texture ... import for wrong devices" (90 this boot, tooltip/menu sizes): stock smithay
  warning for a draw of a window whose buffer has no texture; one skipped draw. Not the pointer. Possible cause of menu
  flicker; not reproduced, not fixed.

## 2026-12-23 23:30 - 2026-12-24 01:10 — taskbar hover previews, glass pointer, widget opacity + shadow (mz14, applets mz1)
- INSTALLED mesmerize-cosmic-hdr 1.12.0+hdr1.mz14-1 (cosmic-comp bef69098e) and mesmerize-cosmic-applets 1:1.12.0.mz1-1
  (replaces cosmic-applets; snapper 652). Live after the owner's next login (running: mz13 since 23:35, old taskbar).
  Mesmerize main 70b5407 pushed. First install call timed out on an unanswered password prompt (nothing changed); second went through.
- cosmic-applets (submodule branch mesmerize/hover-preview 27aba87c, patch in packaging/mesmerize-cosmic-applets): window
  previews on hover in the app list (open 450 ms, switch 120 ms, close 350 ms; no grab; whole-surface leave handled).
  Nested with the real cosmic-panel: 6 pointer sequences pass (dist-local/glass-round4/hover-a..f.png).
- cosmic-comp: widgets get the theme's glass tint (Glass opacity applies); shadow under glass widgets (ShadowShader::widget_element,
  store key shadow); glass body for the MineralKiteMesh default arrow (cursor_glass, default on; only when drawn in the frame).
- Harness: NESTED_HOST=xwayland (pointer drawn in the frame, exact output size), COSMIC_X11_DRAW_POINTER=1; a client script can
  start cosmic-panel, and SEED can symlink a test applet binary into $S/bin (e.g. cosmic-app-list).
- HDR cursor plane cut-off: cause NOT found. The encoded pointer alone takes smithay's copy_element_to_cursor_bo fast path
  (scale exactly 1); measured on this GPU: gbm map stride == bo stride for 64/128/256, fresh buffers zeroed, so not that.
- Not started: menu/tooltip flicker ("import for wrong devices"); VM test of process protection; Flux patches upstream.
- Not tested: anything on the real screen; previews with many windows / side panel; pointer glass at 150 %.
- Evidence: dist-local/glass-round4/review.html.

## 2026-12-24 — repository independence (no desktop change, no reboot or logout)
- Found: GitHub already lists TheAssFoundation/Mesmerize as a standalone repository (API `fork: false`, no parent). Locally the
  `origin` remote was missing (only stale `origin/main` refs); `upstream` = pop-os/cosmic-epoch, push disabled.
- Done: `origin` = https://github.com/TheAssFoundation/Mesmerize.git, `main` tracks `origin/main`; tag `epoch-1.12.0` pushed
  (GitHub had no tags); `HISTORY.md` and a README "History" section (upstream authors with commit counts, Mesmerize timeline).
  Full Git history kept: nothing rewritten.
- Open (owner's decisions, nothing done): (1) no CONTRIBUTING.md / contribution standards text yet; upstream's issue and PR
  templates sit unused in `docs/upstream-github/`. (2) `.gitmodules` points at pop-os component repos, by design (no forks);
  Mesmerize changes are patches under `packaging/`. (3) `scripts/tag.sh`, `policy-update.sh`, `version-update.sh` are upstream
  maintenance scripts that force-push to `origin`: with `origin` now ours, do not run them unadapted. (4) `upstream/cosmic-hdr`
  work still exists only on this disk (origin there is FisiFla). (5) GitHub repo description/topics not reviewed. (6) No
  releases or issues exist on GitHub yet, so none needed preserving.

## 2026-12-24 01:30-02:40 — shadows under all glass, Reveal (mz15)
- Owner (still on the 23:35 login = mz13, which had no shadows): "no shadows seem to work and reveal doesnt work at all".
- Found in a nested run with the real cosmic-panel + cosmic-bg: Reveal did act, but only on blur + lens, so 0 looked like
  Frost off; mz14's shadow was under eww widgets only. Owner chose (ask_owner): Reveal = "Fade all glass".
- cosmic-comp 2db2013a3: GlassShadow element in SurfaceRenderElement; push_render_elements_from_surface_tree adds a shadow
  under the main surface of layer surfaces and xdg popups that have blur (deeper: softness 36, offset 12, alpha 0.75);
  shadow strength = shadow x reveal. First try hung the compositor (compositor::get_role inside the surface-tree callback
  locks the surface again): role is now read before the traversal.
- Pictures: dist-local/glass-round4/shadow-compare.png (before/after), reveal-steps.png (1, 0.5, 0).
- INSTALLED mesmerize-cosmic-hdr 1.12.0+hdr1.mz15-1 at 03:00 (snapper 654), Mesmerize main pushed. Live after the owner's next login (running: mz13 since 23:35).

## 2026-12-24 — independence follow-up: safe maintenance, source preservation (no desktop change)
- Pushed 7c01593 and 9adac79 (after bf8b3a6). New: CONTRIBUTING.md (owner's text), BACKLOG.md (public backlog; reconcile here from
  now on), docs/UPSTREAM-UPDATES.md, packaging/series.tsv + scripts/verify-patches.sh (--fetch, --apply, --record),
  scripts/release-tag.sh, hdr-source.sh, build-hdr-from-patches.sh, test-maintenance.sh. Retired with a guard:
  docs/upstream-github/scripts/{tag,policy-update,version-update}.sh.
- Found and fixed: five component gitlinks pointed at local-only commits (now the Epoch pins; checkouts untouched; they show
  as modified in git status, by design). Exported work that existed only on this disk: packaging/mesmerize-cosmic-comp (2),
  packaging/mesmerize-iced (1), packaging/mesmerize-cosmic-hdr/wip (uncommitted pointer grab + packaging edits; not built).
- Verified: 13/13 series give the exact trees of the local checkouts, also with --fetch from a fresh GitHub clone;
  test-maintenance 30/30; real HDR build from GitHub + patches: mz15-1, 1233 s, check() 259 passed, same file list as the local
  build (dist-local/hdr-from-patches-20261224b, not installed).
- GitHub: description + 12 topics; rule sets 30403284 (main: no force-push, no deletion) and 30403286 (tags permanent).
  Lift in repository Settings > Rules when a deliberate rewrite is wanted.
- Rule for every session from now on: after adding or changing a patch, run `scripts/verify-patches.sh --record NAME`, commit
  series.tsv with the patch; never `git add` a component folder (it would re-record a local-only commit).
- Another session was working in parallel (mz15, cosmic-terminal shell integration); its uncommitted files were left alone.
- Evidence: dist-local/repo-independence/review.html. Open items: BACKLOG.md.

## 2026-12-24 — repo hygiene handoff (owner approved all three pushes, MIT for fsr4, identity TheAssFoundation)
- Global git identity now TheAssFoundation + the account's GitHub noreply address (was the Apple relay address). Past commits
  get credited once the owner adds the relay address under GitHub > Settings > Emails (owner's step, not done by an agent).
- Mesmerize 6209cea: `simple-wrapper` removed from .gitmodules; a38a82f: prepare-rustoleum.sh accepts exactly that difference
  from Epoch's .gitmodules (the removal would otherwise have stopped it). Fresh clone: prepare 30/30 components, verify-patches
  --fetch 13/13; a changed component URL is still refused.
- assified-desktop-big-picture fe02a6c: LICENSE copyright line names the project. fsr4-unreal-linux e4d5186: top-level MIT
  LICENSE + README line; GitHub now reports MIT.

## 2026-12-24 09:25- — Native Auto HDR (brief of 8 sections; NOT installed, awaiting the owner's approval)
- Backlog first: recorded in BACKLOG.md ("Native Auto HDR", in progress). Other open items there are unchanged; another session
  is building mz17 (44 Mineral Glass materials) from cosmic-comp 224878565 at the same time: its files are left alone.
- Audit (upstream/cosmic-hdr): on an HDR output every surface is drawn into one half-float frame (gamma 2.2, 1.0 = SDR white,
  primaries BT.709 stretched by the wide-gamut setting) and the output shader (offscreen.frag) encodes PQ/HLG in BT.2020. Surfaces
  with an image description go through the colour stage of clipped_surface.frag (cosmic-comp-color is its f64 reference). There
  is no direct scanout of client buffers on an HDR output at all (the frame is the only plane), so Auto HDR takes none away.
- Design: Auto HDR is one more step of that per-surface colour stage (cosmic-comp-color/src/expand.rs, uniforms color_expand,
  color_expand_ref). Curve = BT.2446-1 Method A inverse used for what it adds above signal 0.5: black to middle grey untouched,
  white to the target peak, same gain on R, G, B. Settings store net.mesmerize.AutoHdr (polled like the glass store); policy in
  cosmic-comp/src/backend/render/auto_hdr.rs (scope, known games/players, fullscreen, wp_content_type_v1, per-app overrides,
  wallpaper); HDR content (PQ, HLG, linear, declared headroom) is never given the stage. Settings > Displays has an "Auto HDR"
  section (cosmic-settings pages/display/auto_hdr.rs).
- Found: Gamescope's 100->1000 fast path has c2 = 1.2328 where BT.2446-1 Table 4 (and libplacebo) have 1.2528: a step from 15.1
  to 12.3 cd/m² at code 70/255 and white at 766 instead of 1000. Numbers: dist-local/auto-hdr/numerics/curves.py.
- Measured on the RX 9070 XT (render node, 3840x2160 into RGBA16F, 200 draws x 7): plain copy 0.133 ms, surface shader with
  Auto HDR 0.223 ms: +0.09 ms per full-screen surface. dist-local/auto-hdr/perf/.
- No passwordless sudo here, so tools/vt-test.sh (real display on a spare VT) cannot be run by an agent.

## 2026-12-24 — 44 still Mineral Glass materials (mz17, applet 0.3.0)
- Owner: port and install the easy ones, hold the animated ones. INSTALLED mesmerize-cosmic-hdr 1.12.0+hdr1.mz17-1 (cosmic-comp
  224878565, snapper 674) and ~/.local/bin/mesmer-glass-applet 0.3.0. Live after the owner's next login (running: mz15 since 07:28).
- cosmic-comp src/backend/render/materials.rs + shaders/materials/ (import.py regenerates the GLSL from mineral-glass; `--check`).
  One program per material, compiled at first draw. No second backdrop texture was needed. AGPL files (gem cut, animated) not taken.
- GPU test: cosmic-comp-color/tests/material_shaders.rs (MATERIAL_PICTURES=DIR, MATERIAL_TIMES=1). It is in test-hdr.sh, but the
  package build runs the older test-hdr.sh of `_top`, so run it by hand.
- Dev build of cosmic-comp needs libdisplay-info 0.3: a .pc in a folder on PKG_CONFIG_PATH plus a libdisplay-info.so link to
  /usr/lib/libdisplay-info.so.3 is enough (the old prefix is gone).
- Not seen on the real screen. Next: owner's check; then Slime/Riptide/Retro only when asked. Not pushed.
- Evidence: dist-local/glass-materials/review.html (run.sh, ap.sh, sheet.py there).

## 2026-12-24 11:10 — Native Auto HDR: built and qualified in isolation, NOT installed
- Commits (local, nothing pushed): cosmic-comp 78746e071, cosmic-settings b8f19139e, cosmic-hdr top e3b04afed (mz18).
  Patches cosmic-comp/0018, cosmic-settings/0006, top/0024; series.tsv recorded (verify-patches --record, 3 series, 0 failed).
- Package: dist-local/auto-hdr/package-mz18/mesmerize-cosmic-hdr-1.12.0+hdr1.mz18-1-x86_64.pkg.tar.zst
  (sha256 70619e37…a069; build suites cpu 600/0, mesa 24/0). Contains mz17's materials too. Not installed.
- Checks: GPU shader tests 7/7 (RX 9070 XT); `test-hdr.sh auto-hdr` 113 passed, 0 failed, 1 labelled limit (x10 headroom at
  100 %: 4.6 % luminance per 8-bit code near white); `test-hdr.sh auto-hdr-e2e` 15/15 with the debug build and with the packaged
  binary; Settings section screenshots in a nested session with a simulated HDR state; 4K cost +0.090 ms per full-screen surface.
- Installed is mz17-1 (other session, 09:56); the running compositor is still mz16 (07:28).
- The other session's uncommitted work in cosmic-comp (glass sweep: glass.rs, blur_effect.rs, x11.rs, kms/surface/mod.rs hunks,
  material_shaders.rs, shade.glsl, input, focus) was left alone; only the watch_hdr_content hunk of kms/surface/mod.rs is mine.
- Open (needs the build on the real HDR output, i.e. the owner's approval to install): live 4K120 VRR frame times, GPU/CPU,
  VRAM, PSS, power, game performance; HDR toggling, suspend/resume, second monitor, wallpaper cross-fade; glass over expanded
  video by eye; Gamescope/libplacebo as running programs; integrated graphics; panel luminance (colorimeter).
- Not offered upstream yet: the Auto HDR patches (FisiFla/cosmic-hdr takes AI-assisted work) and the Gamescope constant
  (1.2328 for 1.2528 in the 100->1000 fast path). Both wait for the owner's word.
- Next step: owner decides on installing mz18; then the live checks above, with Auto HDR switched on in Settings > Displays.
- Evidence: dist-local/auto-hdr/review.html. Method and limits: upstream/cosmic-hdr/docs/AUTO-HDR.md.
- 11:17 owner approved (ask_owner: "Install mz18 now"): pkexec pacman -U, mesmerize-cosmic-hdr 1.12.0+hdr1.mz18-1 installed, snapshot 676.
  Running compositor still mz16 until the owner logs in again. Auto HDR store absent = off. Rollback: mz17 package in
  upstream/cosmic-hdr/dist-local/mz17-materials-20261224/. Next: owner logs in, switches Auto HDR on, then the live checks.

## 2026-12-24 — labradorite's live sweep (mz19, applet 0.3.1)
- Owner needs the sweep; only a toggle in Mesmer Glass, no speed/colour sliders. INSTALLED mesmerize-cosmic-hdr 1.12.0+hdr1.mz19-1
  (cosmic-comp 13eb85d86 on top of Auto HDR 78746e071; settings b8f19139e as in mz18) and applet 0.3.1 (mesmer-glass ca2939e).
  Live after the owner's next login (running: mz15 since 07:28). Not pushed.
- glass.rs: view_angle (9 s, 33 ms steps, one clock), note_sweep/take_sweep (the surface thread or x11.rs asks for the next frame only
  after a frame with sweeping glass; not while a fullscreen client drives), watch() (store change = redraw; before, an idle desktop did
  not notice changes). Store key sweep, default on. shade.glsl takes the angle from lens3.z.
- Tests: dist-local/glass-sweep/ (run.sh with cost per 10 s, ap.sh for the switch); GPU test labradorite_flashes_with_the_view_angle.
- Next: owner looks at it on the HDR screen (smoothness with VRR pacing, 150 %, together with Auto HDR). Evidence:
  dist-local/glass-sweep/review.html. Rollback: dist-local/auto-hdr/package-mz18/.

## 2026-12-24 22:20 — Auto HDR seen working by the owner
- Owner relogged 21:25 (installed package is now mz19-1, from another session; Auto HDR still in it: store read, windows list written).
  Owner's settings: enabled, scope media, intensity 100, COSMIC Settings set to Always. Owner: "the autohdr is tits", good on wallpapers.
- By eye only. Still open: measured frame times/GPU/VRAM/power at 4K120 VRR, games, suspend, multi-monitor, colorimeter.

## 2026-12-24 22:40 — Desktop basics: handoff written, not started
- Owner asked what basic things the OS lacks, then for a handoff. Checked the machine (wayland-info, pacman, systemctl).
- Brief: ~/Documents/to-do tasks/Mesmerize-Handoffs/HANDOFF Desktop Basics.md. BACKLOG row "Desktop basics" (open).
- Facts: smithay here has fifo, commit_timing, toplevel icon/bell/tag modules (not registered by cosmic-comp); no tearing_control,
  no toplevel_drag. nftables disabled, fwupd-refresh/smartd/snapper-timeline off, only kwallet, no CUPS/fcitx5/orca/gamemode.
- Next: owner hands the brief to a session, or names inbound services for the firewall.

## 2026-12-25 — cheaper stones, pointer in the chosen material, Flux popup glass, refraction cap (mz21, applet 0.3.2, Flux pkgrel 6)
- Owner's request of 24 December, five parts. cosmic-comp 627572ec2 + pointer fix after it, on 13eb85d86. Not pushed.
- Stones: jade/patina/marble/labradorite are drawn once into textures (blur_effect.rs MaterialCache, shaders bake.glsl; texel n = surface
  pixel n; one entry per output scale, grows in 1024 px steps, at most one bake per 250 ms, otherwise Pattern::Direct). Noise table for the
  others (noise.glsl, unit 1). 4K: 4.44/3.81/2.84/2.27 -> 0.68/0.55/0.58/0.60 ms. Next dearest: opals 1.6, granite/moldavite 1.1.
- Pointer: glass.rs for_look keeps the material, grain() 4 (labradorite 9), shader kite_shape in shaders/glass_uniforms.glsl.
- Refraction: MAX_REFRACTION 0.2 in glass.rs and in mesmer-glass src/materials.rs.
- Flux: applet on libcosmic 3479b2f (patch 0003), popup is frosted by itself.
- Settings pin stays b8f19139e: the rebrand session has cosmic-settings 81afbf6dc committed; the next package can take it.
- Tests: dist-local/glass-perf/{run.sh,client.sh,run2.sh,client2.sh}; GPU tests material_shaders (10). COSMIC_X11_DRAW_POINTER=1 shows the
  arrow in nested pictures; bake messages need COMP_RUST_LOG=warn,cosmic_comp::backend::render::wayland::blur_effect=info.
- Next: owner relogs and looks: pointer, stones, Flux popup on the real screen. Evidence: dist-local/glass-perf/review.html.
  Rollback: upstream/cosmic-hdr/dist-local/mz19-sweep-20261224/.

## 2026-12-25 (morning) — window-shaped lens (hdr mz24), Flux pause behind one tile (pkgrel 7), Mesmer Glass 0.4.0
- INSTALLED (snapshot 720): mesmerize-cosmic-hdr 1.12.0+hdr1.mz24-1 (cosmic-comp 752834f71), cosmic-ext-flux-git ...cc9897d-7 (7e137bb tree),
  mesmer-glass-applet 0.4.0 (04c5a5a). Flux player restarted and live; compositor and both applets from the next login. Not pushed.
- Tests: cpu 611/0, mesa 42/0 (rerun, first run hit a full RAM disk), GPU materials 11/11, Flux 23/23 + 21 nested cases, applet 10/10.
- On the real desktop: player paused behind Brave filling the screen; plays with the switches off.
- Rollback: dist-local/rollback/lens-20261225. Evidence: dist-local/lens-shape/review.html; one-line demo dist-local/lens-shape/try.sh.
- Next: owner logs out and in, looks at the lens at 0.300, the Frost wheel, one tile / two tiles. Flux patches 0003 and 0004 not offered
  upstream (owner's word). Flux with several monitors untested.

## 2026-12-25 (afternoon) — System tray, desktop controls widget, widget opacity
- Commit 03ee1a4 (local, not pushed): mesmerize-cosmic-panel mz1 (new; cosmic-panel 03bee35, key center_popout), applets mz4 (tray icons announced
  with their path), settings mz3, hdr mz27 (cosmic-comp e50350096: starting panel with padding > width ended the session). mz28 (other
  session, c93c7de) contains mz27 and is what install.sh installs.
- NOT INSTALLED: the owner was away from the password prompt twice. Run dist-local/tray/install.sh (one prompt; sets center_popout=true at
  logout through the transient user unit mesmerize-tray-on, because the running mz25 compositor has the crash). Then ./page.sh yes.
- LIVE: ~/.config/eww/mesmerize-test: window mesmer-controls (controls.py, event driven), weather without jq, no own background; service
  drop-in opens both windows. Backups *.before-controls there.
- Tests: dist-local/tray/run.sh COMPOSITOR NAME (offscreen; env NEW_APPLETS, EWW, LATER, STEPS). Do not use APPLET_BIN for applets: seed.sh
  takes it as Mesmer Glass's path. The tray watcher is D-Bus activated from /usr/bin: client.sh starts the one under test.
- Next: owner installs, logs out and in, looks. Not checked: Bluetooth button, Wallpaper button on the real Flux, Notifications inside the tray.
- Rollback: cosmic-panel 1:1.12.0-1.1 (pacman cache), dist-local/mesmerize-cosmic-applets-1.12.0.mz3-1, mesmerize-settings-1.12.0.mz2-1, hdr mz25.

## 2026-12-26 — Auto FSR (hdr mz30, mesmerize-auto-fsr 0.1.0, settings mz4)
- Built, all suites pass (636 + 24), offscreen tests on the packaged build pass. Install: dist-local/auto-fsr/install.sh (one prompt). Local commits, not pushed.
- cosmic-comp 0a8ade9f6, smithay 9773b5c76, cosmic-settings 4cdccb4b7 (fast-forwarded into the usual branches; the uncommitted edits in cosmic-comp src/input and src/shell/focus are another session's and are not built in).
- Owner's decisions: two switches (Games, Video); Games also starts Proton on Wayland. mesmerize-steam reads the switch at every start of Steam.
- Next: owner reboots, switches it on, tries mpv --vo=dmabuf-wayland and a GE-Proton game below 4K; then look at VRR, 120 Hz, delay and power on the TV. Open: AFSR-C (game data through a layer), HLG, several GPUs.
- Tests: dist-local/auto-fsr/pkg.sh NAME auto-fsr/tests/SCRIPT.sh. Rollback: hdr mz29 in upstream/cosmic-hdr/dist-local/mz29-popup-rust101-20261225.

## 2026-12-26 (AssCode chat): password window after a polkit restart (PK26)
- cosmic-osd ff24dd3: the polkit agent registers again whenever org.freedesktop.PolicyKit1 gets a new owner; test with a private bus passes.
- New recipe packaging/mesmerize-cosmic-osd (mz1, one patch, series recorded); built in RAM, in the local repo, NOT installed. Commit ee2f9e547, not pushed.
- Next (owner): `bash dist-local/polkit-agent/install.sh`, log out and in, then `sudo systemctl restart polkit && pkexec true` must show the window. Evidence dist-local/polkit-agent/review.html.

## 2026-12-26 17:15 (AssCode chat): terminal outline off on highlighted text (TH26-S)
- Maintainer's fix applied as written: a cell with its own background (selection, inverse, cursor, coloured) gets no outline. cosmic-term 9ccb269, patch 0006, series recorded, terminal mz9 built (27 tests), in the local repo, INSTALLED 17:11.
- Offscreen test with a mouse selection: dist-local/halo-select/run.sh TERMINAL NAME (env LIGHT=1). Evidence dist-local/halo-select/review.html.
- Note: cosmic-term does not build from its checkout alone (needs the OSC 133 crate copies the recipe makes); test through scripts/build-package.sh.
- Next: maintainer looks at a selection in a new terminal window.

## 2026-12-29 (AssCode chat): accessibility screen reader switch (ACC29)
- Cause: the Accessibility page's screen reader switch used org.a11y.Bus (AT-SPI flag), which never starts Orca. Now it uses the same per-part supervisor calls as Settings > Process protection (net.mesmerize.Recovery1 Retry/Start on, Stop off), state from the ledger every 2 s. Shared helpers in pages/system/protection.rs (part, set_part, set_wanted, SCREEN_READER).
- Patch packaging/mesmerize-cosmic-hdr/cosmic-settings/0024-…patch (on top of 05e4627c2). Built in RAM (0 warnings), repacked into mesmerize-cosmic-hdr 1.12.0+hdr1.mz40-6 with packaging/mesmerize-branding/repack-hdr.sh (run on the desktop: makepkg needs /etc/makepkg.conf), installed by pkexec pacman -U. Package and SHA256SUMS in dist-local/mesmerize-cosmic-hdr-mz40-6/.
- Tested in a private nested session (dist-local/accessibility29/, review.html): screen reader on/off/on, outside change, no supervisor (simulated supervisor, ledger-stub.py). Other switches checked by their stored values; magnifier zoom seen; invert colours and colour filters accepted by the compositor but not seen in the captured picture.
- Next: owner's check on the real screen (screen reader on = Running and Orca runs; invert and colour filters on the TV; on-screen keyboard switch). Source in the submodule worktree upstream/cosmic-hdr/cosmic-settings is uncommitted; the patch file carries it.

## 2026-12-29 (AssCode chat): frame generation for video (MFG29), cost of the glass (GLASSPERF29)
- Built, NOT installed: mesmerize-cosmic-hdr 1.12.0+hdr1.mz41-1 (= mz40-6 + film frames) and mesmerize-auto-fsr 0.4.0-1, in dist-local/mfg (install.sh, undo.sh, check.sh, review.html). Local commits, not pushed.
- Source: cosmic-comp branch mesmerize/film-frames (095990b31), cosmic-settings branch mesmerize/film-frames-settings (7a287aba3) in upstream/cosmic-hdr; patches in packaging/mesmerize-cosmic-hdr/wip/film-frames. A newer compositor build must contain them, and mesmerize-auto-fsr 0.4.0 needs a compositor from mz41 on.
- Last change: the compositor measures how long a step takes until it is finished; Brave's steps finished too late fell from 27/41 % to 17/10 %.
- Next: install and log in (maintainer), look on the TV with HDR and VRR. Then number the patches into the series. Open: SCALE29 (fullscreen window keeps its size when the scale changes), GLASS29 (glass at every second picture, maintainer's choice).

## 2026-12-30 MENU31: own launcher (packaging/mesmerize-menu), replaces Fuzzel on Super
- Built: GTK4 + gtk4-layer-shell launcher (owner chose GTK4 over iced). Icon grid auto-fits, Settings first, search, hamburger (upper left) for icon size and window size, centred on screen, theme colours from the selected COSMIC theme, system font.
- Tests: unit tests (12 pass: python3 -m unittest discover -s packaging/mesmerize-menu/tests). Nested cosmic-comp test (sandbox, private_net): window opens, layer surface works with LD_PRELOAD re-exec, centred at 1080p 100 % and 4K 200 %, hamburger popover, Super toggle (second start closes the first, pid file cleaned). Evidence: dist-local/menu31/shots/*.png, toggle-result.txt.
- Glass: seen only when the private home is seeded with the owner's Glass and theme settings (shots/menu-1080-glass-seeded.png). Without the seed, no glass.
- Live: ~/.local/bin/mesmerize-menu is now a symlink to this program; the Fuzzel wrapper is kept as mesmerize-menu.fuzzel-backup-20261230. Owner's Super press is the live check. Not packaged yet (runs from the workspace).
- Open: search typing verified only in the nested run with EIKEYS; positive match ("set" -> Settings) not shown. Icon-size slider change not shot. Light theme font/colours follow theme_colours() only partly.

## 2026-12-29 23:59 EST (AssCode chat): REL29 Ubuntu 26.10 published; logout hang found and fixed (REL29-VT)
- Published on release mesmerize-2026.12.29: `mesmerize-desktop_2026.12.29-1.ubuntu26.10_amd64.deb` + `.sha256` (GitHub writes the `~` as a dot). Tested: 31/31 at 1080p and 4K, 12/12 logouts (dist-local/release/2026.12.29/test-ubuntu/run7, logout-final). README has the Ubuntu section. Evidence: dist-local/release/review.html.
- Ubuntu specifics: Khronos Vulkan headers 1.4.370 fetched for Auto FSR (in-container.sh), `pacman-package-manager`, Qt modules of the login screen in pack.py, `/opt` put back in postrm, `RECIPE_FROM=` in build.sh for a recipe as released.
- REL29-VT: start-mesmerize now ends only when the compositor is gone and the terminal is free (cause: Xorg in VT_WAITACTIVE, logind race). In the Ubuntu .deb only. packaging/mesmerize-cosmic-session is mz14-2 (not built for Arch).
- Working practice: /dev/shm is shared; after packing remove the build image (`podman --root /dev/shm/mz-rel-SYS/store --runroot /dev/shm/mz-rel-SYS/run rmi mz-SYS-build`), after testing `foreign-guest.sh SYS REL OUT clean`. Guests and compiles in `systemd-run --user --scope -p AllowedCPUs=2-15,18-31`.
- Next: owner's word on pushing main (other sessions' commits sit on it); next AUR update = REL29-IN (stock COSMIC parts inside) + REL29-VT for Arch; Fedora .rpm rebuild with the fix; owner's word on the login after the processor swap (INST29).

## 2026-12-30 (AssCode chat): screen reader switch does not toggle (ACC30)
- Cause (source, supervisor D-Bus Retry, packaging/mesmerize-cosmic-session 0001): Retry answers true for any known part, even a stopped one, and acts only on quarantined ones. Settings called Retry first and Start only when Retry answered false, so the stopped screen reader (autostart off) never started. Owner: both switches (Accessibility and Recovery) stuck off, Orca installed.
- Fix: packaging/mesmerize-cosmic-hdr/cosmic-settings/0025-…patch (Start first, then Retry). Worktree has it. Built 3 m 32 s in RAM (0 errors).
- Test: private nested session, real Settings binary, simulated supervisor. The stub dist-local/accessibility29/ledger-stub.py answered false for Retry, which hid this in ACC29; corrected to answer true. Old build: click leaves "Switched off" (dist-local/acc30/old-after-click.png). New build: on, off, on = Start, Stop, Start, "Running" (new-after-on-again.png).
- Installed 30 Dec 10:27: mesmerize-desktop-bin 2026.12.29-1.5 (pkexec dist-local/desktop-local/install.sh; cosmic-settings sha 0d0d4f9358bb19…). The parts mesmerize-app-library and mesmerize-launcher (not on the machine since 30 Dec) were dropped from the build (moved to parts-dropped/, not deleted); the two partial build folders are build-5-partial-first-try and build-5-partial-second-try.
- Committed locally aadf8168a, not pushed. Owed: owner's click on the real screen (Accessibility and Recovery, on then off; Orca runs when on).

## 2026-12-30 (evening): notification focus diagnosis, daemon with info logging installed
- Cleared the stale build lock (its PID was gone) and moved the partial build folder aside: dist-local/mesmerize-cosmic-notifications-1.12.0.mz7-1-partial-aside-20261230.
- Built cosmic-notifications mz7-1 (patches 0001-0004) in the RAM sandbox: 5 unit tests pass; the binary holds the focus and "no window of" log lines.
- Repacked as desktop release 1.9 (dist-local/desktop-local/build-9), installed with pkexec (record /var/lib/mesmerize-install-20261230-175623). Old daemon PID 2284 stopped by SIGTERM; new PID 2678492 runs the new binary.
- Not verified yet: a click on a minimized AssCode notification and the logged reason. Next: read the journal line after the owner's click. Then notification core items (c)-(e), see BACKLOG NOTIF30.
- Partial build folders moved aside (not deleted): dist-local/desktop-local/build-9-partial-try1 and build-9-partial-try2 (the second was my manual collector run).
- 2026-12-30 18:05: owner confirmed the focus click works on a minimized AssCode. Owner asked for the click to work anywhere on a card: patch 0005 (mz8), desktop 1.10 installed, nested padding click shows the focus line. Owner's live click on the padding is owed. Notification core still open: NOTIF30 (card length/expand, per-notification silence, Settings page).
- 2026-12-30 18:38: card text limit 150 characters: patch 0006 (mz9), desktop 1.11 installed; a 30-sentence test notification was sent for the owner to look at.
- 2026-12-30 23:43 UTC: total card limit 150 (summary plus body together), patch 0007 (mz10), desktop 1.12 installed, daemon PID 3714414; the owner has not yet seen this build.
- 2026-12-30 23:50 UTC: click-to-focus race fix, patch 0008 (mz11), desktop 1.13 installed (daemon PID 3902780). Not reproduced in the nested test; the owner's repeat test is owed.
- 00:02 UTC: owner's choice: keep anywhere-click and log each click. Patch 0009 (mz12), desktop 1.14 installed (daemon PID 4123217). Log: ~/.local/state/mesmerize/notif-click.log. Owner's test owed.
- 00:10 UTC: owner: not a race, an invisible box over the card blocks clicks. Patch 0010 (mz13): empty popup placeholders 300 px -> 1 px, card popup minimum 100 px -> 1 px. Desktop 1.15 installed (daemon PID 128632). Owner's click-through test owed.
- 00:15 UTC: owner: remove the card overlay entirely. Patch 0011 (mz14), desktop 1.16 installed (daemon PID 161126). Proposal written: Mesmerize-Handoffs/high/HANDOFF AssCode Queued Owner Messages.md.
- 00:28 UTC: overlay also in the bell's centre (cosmic-applet-notifications): applets patch 0007 (mz8-3), desktop 1.17 installed; applet restarted (PID 350845).
- 00:42 UTC: owner's history clicks: built mz9-3 (patch 0008: focus on history click, no dismiss without action), NOT installed; test cards Alpha/Beta/Gamma sent.
- 00:49 UTC: bell clicks: raw click reading + once-guard (applets patch 0009, mz10-3), desktop 1.18 installed, applet PID 687610. Test cards: Gamma one, Gamma two (same app), Delta one.
- 00:57 UTC: copy buttons (daemon mz15, applets mz11-3), bell group-clear logging and 0.5 s guard, desktop 1.19 installed; daemon and bell applet restarted.
- 02:18 UTC: plain text on cards, '...' expand for long cards with copy in the expansion (daemon mz16, applets mz12-3), desktop 1.20 installed.
- 02:45 UTC: release 1.21 repacked on the desktop (35 of 35, daemon mz17 + applets mz13-3: focus fallback by name, clicks keep the card in history), installed by pkexec, daemon PID 3276042 and bell PID 3276390 restarted 21:45 local. Partial build-21 moved aside to build-21-partial-20261231T024421Z. SHA256SUMS check fails only for the removed pkgs/ folder (expected). Owner retest owed: T01-T10 (expected each works, card stays in history).
- 31 Dec UTC: owner: arch-update notice OK; clicked cards focus AssCode and stay in history; group clear to be tested by owner. Bell group bug (top card expands the group, no shrink): applets patch 0013 (mz14), built in RAM to /scratch; not installed yet. Decision by owner: expanded groups stay as left until the shrink arrow.
- 31 Dec UTC (22:29 EST): desktop 1.24 installed (build-24, applets mz14-1 + notifications mz17-1); bell restarted, PID 1026147. Note: another session repacked at the same time (build-23 to build-24); my first try was moved aside (build-24-partial-try1, not deleted). Owed: owner's check of the bell group (top card click-through, Show N more, shrink arrow).
- 31 Dec UTC (01:19 EST): widget "half refresh" after a reset FIXED. Cause: feeds.py Server.heard gave a new listener no line when its feed had listeners but feed.line None, so eww kept the widget empty. Fix: that listener makes the feed say() its line. Commit 69e512150 (local, not pushed), test tests/test_server.py (fails on old code, 3 pass now); all frontend suites pass. Package mesmerize-widgets 0.7.0-16 (pkgrel 16 bump in PKGBUILD), desktop 1.38 installed by pkexec, widgets reset: 11 feeds all printed, screenshot checked and deleted. Recipe widget-feeds-check (read-only). Next: commit the pkgrel bump locally; crates drag-and-drop and hamburger placement still for the owner to check live.
- 31 Dec UTC (06:58 UTC, 01:58 EST): crates grid and Mesmer Glass. Commits b2b3c0bce (every app shown, columns from width, applets not offered), 261f2fac5 (watchdog for a silent eww, nested scroll dropped). Desktop 1.43 installed (pkgrel 19). Mesmer Glass applet removed from the panel (backup in dist-local/panel-backup-20261231). Verified live: crates shows its two boxed apps with names and Internet switches; system, CPU, music, calendar, weather, games filled after the watchdog restart. Open: eww GUI wedge after restarts (stopgap only, cause unknown), scope clash after the watchdog restart, the floating Mesmer Glass surface as an edit-mode widget (owner asked, not built). Owed: the crates grid with many apps on the owner's machine. Backlog rows WGT31-* in BACKLOG.md. Not pushed; the owner's edit mode was closed before these restarts.
- 31 Dec UTC (07:58 UTC, 02:58 EST): slow adds and blank widgets. Commit 9a33ad1be: drops run in a thread (eww's drop timed out while crate-app ran in the service loop, holding everything up); crate folder change refreshes crates at once (0.27 s measured); missing icon names draw the Cosmic generic icon (the owner's GTK theme Mineral-Glass lacks utilities-terminal and application-x-executable); watchdog restarts eww in place (ending the watch counted as failures, and the supervisor paused restarts after six: fixed with Recovery1 Retry). Desktop 1.48 installed (widgets 22), mesmerize-crate 0.1.0-7 installed. OPEN: a fresh eww wedges (GUI thread parked, `eww state` silent, ping answers) on each restart since about 02:39; the 1.43 code wedges too, so the widget code is not the trigger; the cause is not found. Experiment: GTK_A11Y=none for eww, 3 restarts, all still silent (so not the accessibility bridge alone). Owed: find what changed about 02:20-02:40, or a log out and back in (not tried yet).
- 31 Dec UTC: owner confirmed group expand/shrink and focus. Owner ran the bell group clear (no complaint). Long popup card: reproduced by owner, stays on screen after expanding; not the bell fix; cause open (STUCK31). Owner wants per-notification silence and settings (NOTIF30) built: desired.
- 31 Dec UTC (07:18 EST): desktop 1.57 installed (applets mz15-1: Notification Bell name and bell icon, long-card click gate; daemon mz18-1: long-card click gate). Daemon PID 2737989, bell PID 2738081. Two test cards sent: AssCode (session target) and Long test (no session), 758 characters each. Owner: click-through only after expanding. History cap confirmed FIFO (200).
- 31 Dec UTC: Notifications settings page built (mesmerize-settings patch 0033 on cosmic-settings; daemon patch 0016 config/timeouts/popups off/known apps; bell patch 0016 bell off). All three compile-checked. Packages building in RAM: daemon mz19, applets mz16, settings mz11 (background job b1798722293656173554). Next: repack, install, restart, set the owner's popup maximum to 10 s.
- 31 Dec UTC (08:14 EST): desktop 1.60 installed: settings mz11-1 (Notifications page above Desktop, Accessibility first), daemon mz19-1 (popup maximum default 10 s, switched-off apps, known apps), bell mz16-1 (bell switch). Owner's saved popup maximum set to 10 s. Known apps recorded: Mesmerize Files, AssCode, Orca. Owner check owed.

- 31 Dec (09:13 EST, desktop clock): the Settings window the owner used was /usr/lib/cosmic-hdr/cosmic-settings (the HDR package's copy), which was built from the HDR series 0001-0032 and lacked patch 0033 (no Notifications page, old sidebar order). /usr/bin/cosmic-settings had 0033. Fix: repacked mesmerize-cosmic-hdr 1.12.0+hdr1.mz45-2 with the mz11 settings binary (packaging/mesmerize-branding/repack-hdr.sh; output dist-local/hdr-settings-33/, only the settings binary and MESMERIZE-COMMITS changed). Desktop 1.62 (build-62) installed via pkexec; both copies now sha fa940f82... (same as the mz11 package). Next: owner closes and reopens Settings, then checks the sidebar (Accessibility first, Notifications above Desktop) and the Notifications page. Not yet seen on screen.

- 31 Dec (owner test): every notification behaves as intended, long ones too: no click-through on a truncated card until "…" is pressed, then clicking the message focuses the app for every one. Owner asked for a focus test from all Mesmerize apps: nine test notifications sent via notify-send with desktop-entry hints (CosmicEdit, CosmicFiles, CosmicPlayer, CosmicScreenshot, CosmicSettings, CosmicStore, CosmicTerm, CosmicViewer, CosmicMonitor). Only Mesmerize Settings had a window open at the time, so focus can only be seen for open apps. Owner to report which ones came to front. Commits still local, not pushed.

- 31 Dec (after the owner's focus tests): focus test sent three times with the same nine notifications (09:34, 09:36, and a third send). Bell icon: patch 0017 (ringing bell for waiting messages), applets mz17-1 built in the RAM sandbox, repacked as desktop build-63, NOT installed (waiting for the owner). Clear-all report (CLR17): code read, cause not found yet; see BACKLOG.

- 31 Dec 09:53 EST: desktop 1.64 installed by pkexec: applets mz18-1 = bell ringing icon (patch 0017) + card widget ids unique (patch 0018, the candidate fix for the X crash, not reproduced before, not yet seen working). Running bell is the old process until the panel restarts it. Owner test owed: X on one AssCode card; check the journal for "Downcast on stateless state".

- 31 Dec 09:58 EST: the owner's "failed" test ran on the OLD bell (PID 98340, started 09:45:54, before the install). Restarted the bell by exact PID (TERM); the panel started the installed build as PID 130285 (09:57:37, exe /usr/bin/cosmic-applets, not deleted). Sent three AssCode test cards (09:57:45-50) for an X test: click the X on card 1 only. No "Downcast" panic in the journal since 09:57:30. Owner to check the ringing bell icon and the X result.

- 31 Dec 10:03 EST: focus test sent again (nine apps, one each). Commit eae1eb0a4 (icon 0017, card ids 0018, BACKLOG, SESSION) pushed: origin main = eae1eb0a4 (fast-forward, no force). The owner reports the X test and the ringing icon now pass after the bell restart; the cause is not proven. Logs not cleared (owner is doing that). Left uncommitted, not mine: the other modified and untracked paths (scripts, series.tsv, dist-local, cosmic-* submodule dirs).

- 31 Dec 10:08 EST: daemon mz20-1 (patch 0017: focus starts the app from its desktop entry when no window is open) built in the RAM sandbox, repacked as desktop build-65 and installed by pkexec. The running daemon is still the 08:14 process (it holds the bell history): restart needed to test. Not tested live; the launch path was not run in a nested session.

- 31 Dec 10:34 EST: daemon mz21-1 (patch 0017 corrected: an earlier intermediate patch lacked the app.rs change; never installed) with launch logging, desktop 1.66, daemon restarted by exact PID 155376 -> 791713 (the earlier pgrep -x attempt matched nothing: the name is longer than 15 chars). Nine focus notifications sent 10:34:30. Owner's clicks at 10:26 all ended focus Ok(false) with no launch line.
