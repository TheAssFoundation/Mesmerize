# Mesmerize file tree (top level; nested repos keep their own)

- `README.md`, `README.upstream.md`: project and upstream notes
- `HISTORY.md`: where the repository comes from, upstream contributor credit, Mesmerize timeline, independence record
- `cosmic-files/` (branch `mesmerize/kron-menu`): `src/kron.rs` Kron Shuffle + Flux controls for the desktop menu's Live wallpaper flyout
- `cosmic-term/` (branch `mesmerize/desktop-clipboard`): `src/shortcuts.rs` Mesmerize shortcut defaults, reserved Ctrl+C/Ctrl+V, canonical bindings; `src/testdata/owner-shortcuts-2026-12-21.ron` test fixture
- `packaging/mesmerize-cosmic-terminal/`: PKGBUILD (1.12.0.mz2, depends on mesmerize-readline) and the cosmic-term patch
- `packaging/mesmerize-readline/`: PKGBUILD (GNU readline 8.3 p6 + Ctrl+V empty-macro default, replaces readline), `0001-ctrl-v-desktop-paste.patch` (from ~/Documents/readline branch mesmerize/desktop-clipboard), Arch's stock `inputrc`, `ctrl-v-default.c` (library default check, run by check()), `tests/` (readline-pty.py PTY login driver, readline-test.sh private-root login test, pkg-upgrade-test.sh throwaway pacman root install/upgrade/rollback)
- `packaging/mesmerize-cosmic-files/`: PKGBUILD + patch for the cosmic-files package with that flyout
- `cosmic-*/`, `pop-launcher/`, `xdg-desktop-portal-cosmic/`: COSMIC component checkouts
- `mesmerize-theme/`: list and switch COSMIC theme bundles from scripts (theme bundle switcher)
- `scripts/boot-errors.py`: record of error lines across boots (new or recurring, grouped by the unit that ran them); record kept in ~/.local/state/mesmerize/boot-check/errors.json
- `scripts/boot-check.sh`: health check after a boot or login: `journalctl -b -p 3` (the owner's method), recovery ledger, failed units, ordering-cycle drops, core dumps
- `docs/DEBUGGING.md`: upstream debugging notes, plus the Mesmerize check to run after every installed build
- `docs/architecture/process-recovery.md`: Process Recovery Policy with the owner's approved refinements
- `docs/architecture/process-ownership.md`: audit of who supervises what today (cosmic-session, launch-pad, systemd user units), and what the recovery work built, tested and left open
- `cosmic-session/` (branch `mesmerize/recovery`): the recovery supervisor
  - `src/recovery/engine.rs`: recovery decisions as a state machine without I/O or clock (intent, budget, backoff, quarantine, classes, health)
  - `src/recovery/services.rs`: the supervised session services with their declared readiness and health criteria
  - `src/recovery/runtime.rs`: spawning, stopping, readiness and health probes, notifications, package and core dump lookups
  - `src/recovery/ledger.rs`: the recovery ledger (atomic write, bounded history)
  - `src/recovery/tests.rs`: deterministic fault injection on the engine (28 tests)
  - `src/service.rs`: bus interfaces, including `net.mesmerize.Recovery1` (Ledger, Retry, Stop, Start)
  - `tests/recovery_session.rs`: fault injection on the real binary in a private world (15 scenarios)
  - `tests/support/fake.rs`: stand-in compositor and components for those tests (binary `recovery-fake`, feature `fault-injection`, never installed)
  - `tests/support/control.py`: same-conditions comparison of an upstream and a Mesmerize session binary
- `packaging/mesmerize-cosmic-hdr/`: our commits on top of cosmic-hdr as patch series (top, cosmic-comp, cosmic-settings, smithay), the PKGBUILD of the installed mz8, README with bases
- `packaging/mesmerize-cosmic-settings-daemon/mz4-local/`: sources of the installed mz4 (settings-daemon diff and the libcosmic KDE colours patch); not yet buildable from the repo alone
- `packaging/mesmerize-cosmic-session/start-mesmerize`: start script of the one login entry (HDR-capable compositor when installed, else stock)
- `packaging/mesmerize-clipboard/`: clipboard history (Clippy Land recipe) and persistence (wl-clip-persist user unit), README with credits
- `packaging/mesmerize-cosmic-session/`: PKGBUILD (1.12.0.mz4, replaces cosmic-session, runs the whole recovery suite in check()) and `0001-process-recovery.patch` (cosmic-session mesmerize/recovery over epoch-1.12.0)
- `docs/`, `extras/`, `scripts/`, `templates/`, `justfile`: project docs, extras, helper scripts
- `upstream/` (untracked)
  - `cosmic-hdr/`: clone of FisiFla/cosmic-hdr; worktrees `cosmic-comp/`, `smithay/`, `cosmic-settings/` on `mesmerize/*`
    - `cosmic-comp/src/backend/kms/surface/vrr_glide.rs` (branch `mesmerize/vrr-glide`): desktop VRR pacing module (vrr-glide 0.1.0), driven from `timings.rs`
    - `cosmic-comp/src/backend/kms/vrr_policy.rs`: which VRR modes an output accepts (Automatic needs a toggle without modeset), owner override
    - `packaging/ci/vrr-modes-live.py`: live check of VRR true/automatic/false (`test-hdr.sh vrr-live`), JSON receipts
    - `tools/distro/tests/test_vrr_modes.py`: offline tests of that script's parsers and verdicts (cpu suite)
    - `cosmic-settings/cosmic-settings/src/pages/desktop/appearance/look.rs`: Appearance additions (GTK style, KDE/Qt follow, keep icons, toolkit check)
    - `packaging/arch-mesmerize/nested-settings-test.sh`: private nested UI test of a cosmic-settings build (steps: shot/click/scroll/state)
    - `packaging/arch-mesmerize/xresize.c`: resizes the nested cosmic-comp X11 window for those tests
    - `packaging/arch-mesmerize/PKGBUILD`: the mesmerize-cosmic-hdr Arch package
    - `packaging/arch-mesmerize/mesmerize-cosmic-hdr.install`: install messages (copy of upstream's)
    - `packaging/arch-mesmerize/build-in-ram.sh`: makepkg --cleanbuild plus CPU/Mesa tests in RAM, capped scope, receipt
    - `packaging/arch-mesmerize/nested-cursor-test.sh`: private nested live cursor-theme test
    - `packaging/arch-mesmerize/eikeys.c`: EI keyboard + pointer (drag) helper for the nested tests (`ei` step)
    - `packaging/arch-mesmerize/eipointer.c`: EI pointer helper for the nested tests (move, optional left/right click, scroll)
  - `libdisplay-info/`, `libdisplay-info-0.3-prefix/`: libdisplay-info 0.3.0 source and local build
  - `liquidGL/`: liquid glass reference
- `dist-local/` (untracked)
  - `sddm-theme/`: login screen theme round: install.sh (what was run as root), test-mode capture, review.html
  - `recovery/`: process recovery work: build-package.sh (makepkg in RAM, capped), control.json and candidate.json (upstream against Mesmerize), test logs, package-try1-failed-check/ (first build, failed its tests on a long socket path), nested-real.py with nested-real-1/ (lock-screen fault) and nested-real-2/ (after the fix): real components in a nested window, review.html
  - `mesmerize-cosmic-session-1.12.0.mz1-1/`: the package, makepkg logs
  - `mesmerize-cosmic-hdr-1.12.0+hdr1.mz{1..6}-1-*/`: packages, build/test logs, receipt.txt (mz4/5: desktop VRR glide, mz6: Automatic VRR)
  - `term-clipboard/`: terminal clipboard work: build-term.sh, build-package.sh, driver.py, steps/seeds, nested runs, readline/ and upgrade-test/ receipts, make.py, review.html
  - `mesmerize-cosmic-terminal-1.12.0.mz1-1/`: superseded mz1 split packages (INPUTRC approach), not for install
  - `mesmerize-cosmic-terminal-1.12.0.mz2-1/`, `mesmerize-readline-8.3.6.mz1-1/`: current packages, makepkg logs, file lists
  - `readline-desktop/`: build-lib.sh (working-tree build + C test + layers), build-packages.sh (both packages + pkgrel2), c-test and login receipts, pkg2-owner/pkg2-syslib nested runs, upgrade-test/ (and failed upgrade-test-try1-wrong-args/), upgrade-pkgrel2/
  - `kron-menu/`: Live wallpaper flyout: build-files.sh, seed.sh (stub Kron/Flux), steps-*.txt, nested captures, make.py, review.html
  - `mesmerize-cosmic-files-1.12.0.mz1-1/`: cosmic-files package with the flyout, makepkg logs
  - `look-check/`: Appearance change: test logs, candidate binary, seed/steps, nested captures (control/candidate)
  - `review-appearance/`: make.py and review.html for the Appearance change
  - `mesmerize-cosmic-settings-daemon-1.12.0.mz3-1/`: daemon package with KDE/Qt follow
  - `vrr-auto-check/`: smithay and cosmic-comp test logs of the Automatic VRR change
  - `vrr-modes/`: receipts of live VRR mode checks
  - `vrr-glide-check/`: cargo test log of the glide change, simulated TV glide (sim-tv.csv)
  - `review-vrr-glide/review.html`: review page of the VRR glide
  - `rollback/`: cosmic-hdr-1.12.0+hdr1-1 package (copy of ~/Downloads)
  - `bin/mz1`, `bin/mz2`: compositor binaries extracted for the nested tests
  - `tools/`: shot, eipointer binaries; make-review.py and review-template.html
  - `nested-cursor/`: captures and run.txt of each nested run
  - `review-mesmerize-01/review.html`: the review page
- `packaging/mesmerize-cosmic-settings-daemon/`: Arch package of cosmic-settings-daemon with the GTK-follow patch
    - `PKGBUILD`: derived from Arch's; cargo build without the thin-LTO patch; runs the gtk_ tests in check()
    - `0001-mesmerize-theme-follow.patch`: format-patch series of `cosmic-settings-daemon` mesmerize/gtk-twin over epoch-1.12.0 (GTK twin, GTK by name, KDE/Qt follow)
- `scripts/build-package.sh`: makepkg for one folder under packaging/ (argument: the folder name) in RAM inside a capped systemd scope; output in dist-local/<name>-<pkgver>-<pkgrel>/
- `dist-local/protection-page/`: Process protection page round: review.html, recovery-stub.py (SIMULATED supervisor for UI tests), steps-*.txt, run-*/ nested screenshots and logs, build logs
- `dist-local/acc30/`: ACC30 evidence (old-/new- nested pictures of the screen reader switch, 30 Dec 2026); the patch is `packaging/mesmerize-cosmic-hdr/cosmic-settings/0028-…patch`
- `dist-local/accessibility29/`: ACC29 evidence: review.html (the page to read), ledger-stub.py (SIMULATED supervisor for the Accessibility tests), snapshot.sh (copies the private config each second), steps-*.txt (nested UI steps), final/, layout/, all/ (pictures)
- `dist-local/mesmerize-cosmic-hdr-mz40-6/`: the repacked HDR package with the ACC29 Settings (SHA256SUMS, repack.log); mz40-5 stays in dist-local/mesmerize-cosmic-hdr-mz40-5/ for undo
- `packaging/mesmerize-cosmic-hdr/cosmic-settings/0024-0031`: Recovery switches, video frame generation, screen reader switch (0026, 0028), stacking switch, Focus navigation removed, power button dropdown, one Mesmerize menu choice
- `packaging/mesmerize-cosmic-files/0002-iced-tiny-skia-no-panic-on-resize.patch`: desktop icons survive a display scale change
- `packaging/mesmerize-cosmic-hdr/cosmic-settings/0004-…patch`: the Process protection page in Settings

- dist-local/glass-widgets/: evidence of 23 Dec round 3 (review.html, widget-*.png nested pictures, build logs of mz11/mz12 and Flux pkgrel 4/5)
- packaging/mesmerize-cosmic-ext-flux/0002-…patch: Flux cross-fade drawn per video frame, threaded blend
- packaging/mesmerize-cosmic-hdr/cosmic-comp/0009, 0010: glass behind widgets, reveal, colour fringe; one frost, cursor-plane switch
- packaging/mesmerize-cosmic-applets/: PKGBUILD (1:1.12.0.mz1, replaces cosmic-applets), README.md and `0001-app-list-window-previews-on-hover.patch` (window previews on hover in the app list; cosmic-applets submodule branch mesmerize/hover-preview)
- packaging/mesmerize-cosmic-hdr/cosmic-comp/0012-0014, top/0020: kite pointer glass, widget tint, widget shadow, mz14 packaging
- dist-local/glass-round4/: evidence of 24 Dec (review.html, hover-*.png, n*-*.png nested pictures, mz14 build log)
- packaging/mesmerize-cosmic-hdr/cosmic-comp/0015, top/0021: shadows under all glass surfaces, Reveal fades them, mz15 packaging

## Added 2026-12-24 (repository independence and maintenance)
- `CONTRIBUTING.md`: contribution policy (humans and AI-assisted work welcome)
- `BACKLOG.md`: everything open or unverified, with status
- `docs/UPSTREAM-UPDATES.md`: pins, patch series, checks, importing upstream versions, release rules
- `docs/upstream-github/scripts/`: retired cosmic-epoch scripts (guarded, not executable)
- `packaging/series.tsv`: manifest of patch series (upstream URL, base revision, folder, checkout, resulting tree)
- `packaging/mesmerize-outline-fonts/`: outlined system fonts; `build.py` (one font), `build-all.sh` (all 24), PKGBUILD, COPYRIGHT
- `packaging/mesmerize-cosmic-comp/`, `packaging/mesmerize-iced/`: patches without a package yet
- `packaging/mesmerize-cosmic-hdr/wip/`: unfinished work, saved only
- `packaging/mesmerize-update/`: `mesmerize-step` (one command as one visible line), `mesmerize-update` (arch-update with those lines), `update-lib/` (what arch-update reads instead of its own two files, and the root part), `tests/` (test.py, update.sh, record.py = list silent gaps of any command)
- `packaging/mesmerize-updater/`: the update window (UPDWIN1). `core/src/`: `pacman.rs` (asks pacman, reads its answers), `judge.rs` (routine, restart, needs you), `news.rs` (Arch News), `state.rs` (records, locks, power cuts), `words.rs` (every sentence), `bin/updaterd.rs` (root: check, install, finish, decisions), `bin/updater-request.rs` (the only door for a user); `window/src/`: window, tray icon, Flatpak and AUR
- `packaging/mesmerize-updater/data/`: units, polkit actions, menu and autostart entries, the owner's icons, the start mark (`mesmerize-updater.conf`)
- `packaging/mesmerize-updater/tests/`: `scenarios.py` (real pacman in a folder), `desktop/` (pictures; `tray.sh` the icon), `system/` (virtual machine, power cuts)
- `scripts/step`: link to `mesmerize-step`; used by every script that can stay silent
- `scripts/verify-patches.sh`: check every series (offline, `--fetch`, `--apply`, `--record`)
- `scripts/hdr-source.sh`, `scripts/build-hdr-from-patches.sh`: HDR source and package from the repository alone
- `scripts/release-tag.sh`: safe release tag (preflight by default)
- `scripts/test-maintenance.sh`: fixture tests of the above

- Auto HDR (24 December 2026, mz18, not installed):
  - packaging/mesmerize-cosmic-hdr/cosmic-comp/0018, cosmic-settings/0006, top/0024: the patches
  - upstream/cosmic-hdr/docs/AUTO-HDR.md: audit, method, checks, limits
  - upstream/cosmic-hdr/cosmic-comp/cosmic-comp-color/src/expand.rs: the curve in f64 (reference) and the shader's uniforms
  - upstream/cosmic-hdr/cosmic-comp/src/backend/render/auto_hdr.rs: settings store, which surfaces are expanded, list of open applications
  - upstream/cosmic-hdr/cosmic-comp/cosmic-comp-color/tests/auto_hdr_shader.rs, auto_hdr_pipeline.rs: GPU tests, 4K cost, pattern through the pipeline
  - upstream/cosmic-hdr/cosmic-settings/cosmic-settings/src/pages/display/auto_hdr.rs: the Settings side of the store
  - upstream/cosmic-hdr/packaging/ci/auto-hdr-patterns.py: makes the test pattern and checks the pipeline's output (test-hdr.sh auto-hdr)
  - upstream/cosmic-hdr/tools/e2e-auto-hdr.sh, auto-hdr-inner.sh, auto-hdr-e2e.py: nested end-to-end test with mpv (test-hdr.sh auto-hdr-e2e)
  - dist-local/auto-hdr/review.html: evidence page
  - dist-local/auto-hdr/ref/: the Gamescope and libplacebo files that were read, with licences
  - dist-local/auto-hdr/numerics/: curve comparison scripts
  - dist-local/auto-hdr/patterns/: pattern results (checks.txt, patches.tsv, curves, luminance maps, HDR10 PNGs)
  - dist-local/auto-hdr/perf/: 4K shader cost, raw
  - dist-local/auto-hdr/e2e/, settings/: nested captures
  - dist-local/auto-hdr/package-mz18/: the built package, logs, receipt
- dist-local/glass-sweep/: labradorite sweep evidence (review.html, sweep.webm, desktop.webm, toggle.png) and its nested tests (run.sh, client.sh, ap.sh, seed.sh)
- dist-local/glass-perf/: cheaper stones, pointer materials, Flux popup: evidence (review.html, *.webm, *.png), nested tests (run.sh, client.sh, run2.sh, client2.sh, seed.sh), compare.py and sheet.py for pictures
- `packaging/mesmerize-branding/`: rebrand.py (Mesmerize's name in a COSMIC source tree), make-logo.py + source/ + icons/mesmerize-logo.* (the logo), repack-hdr.sh (new Settings into a built HDR package), README (what is renamed, kept, credited)
- `packaging/mesmerize-apps/`: one recipe, ten packages: the stock applications under Mesmerize's name
- `packaging/mesmerize-settings/`: Settings package (cosmic-hdr settings + our patches, linked from mesmerize-cosmic-hdr/cosmic-settings)
- `packaging/mesmerize-artwork/`: wallpapers (PAINTINGS.tsv, crop.py), icon theme, theme bundles

## Added 2027-01-02 (Mesmer Mode)
- `packaging/mesmer-mode/`: the service and command (Rust), README with the numbers, man page
  - `src/`: cores.rs (which cores have the big cache), family.rs (which processes belong to a game), mode.rs (the rules), systemd.rs (groups and limits), service.rs (bus, windows), gamemode.rs (GameMode's calls), comfort.rs (screen on, full speed), settings.rs (choices, games played)
  - `data/`: units, bus names, gamemoderun, 32-bit build file
  - `bench/`: run.sh (the table), loading.sh, game.sh, build-load.sh, table.py
  - `tests/`: vm/run.sh (throwaway computer), windows.sh, signal.sh (real game), real.sh (real build, kill -9), settings/run.sh (the Games page)
- `packaging/mesmerize-cosmic-hdr/wip/games/`: the compositor's signal; `cosmic-settings/0035`: the Games page
- `dist-local/mesmer-mode-install/`: install.sh, undo.sh, root.sh, repack-hdr.sh, review.html (packages in new/ and before/, not in git)

## Added 2026-12-25 (desktop basics, mz23)
- `packaging/mesmerize-desktop-basics/`: firewall ruleset and services, disk and firmware notices, password store at login, test.sh (17 firewall cases)
- `packaging/mesmerize-canon-lbp/PKGBUILD`: Canon LBP printer driver, fetched from Canon; `free-guard.c` ignores the driver's double free at the end of a job, `cnrsdrvsfp.wrapper` starts Canon's program with it, `test.sh` build check, `guest-test.sh` the installed driver in a guest
- `packaging/mesmerize-lbp6030/`: open LBP6030 driver; `pdftolbp6030` CUPS filter, `.ppd` printer description, `.usb-quirks` reset after a job, `test.py` compares jobs with their documents (prints nothing)
- `dist-local/lbp6030-open/`: `install.sh` (queue, two sheets, removes Canon's driver on a yes), `review.html`
- `scripts/guest-run.sh`: run a script in a throwaway KVM guest on this computer's /usr (read-only)
- `packaging/mesmerize-cosmic-panel/0002-applet-stopped-by-the-panel-is-not-an-error.patch`: panel mz2
- `packaging/mesmerize-cosmic-applets/0004-bluetooth-explicit-connect.patch`: applets mz5, no automatic Bluetooth connects
- `packaging/mesmerize-cosmic-hdr/smithay/0004-xdg-popup-hook-lifetime.patch`, `top/0043-mz29-popup-lifetime.patch`: hdr mz29
- dist-local/boot26/: boot check of 26 Dec (review.html, check-*.txt, canon/ guest runs, panel/ before and after, root.log)
- dist-local/text-halo/: text halo tester in the terminal (review.html, owner.patch as given, run.sh/client.sh/sample.sh offscreen pictures, off/ halo15/ halo15a50/ halo3/ runs, crop-*.png, install.sh, first-attempt-sums/ failed build log)
- packaging/mesmerize-cosmic-terminal/0004-text-halo-tester.patch: the maintainer's halo tester (MESMERIZE_TEXT_HALO), terminal mz6
- packaging/mesmerize-cosmic-hdr/cosmic-comp/0022: 19 more stones in textures; 0023: fifo and commit timing; 0024: icons, tags, bell; 0025: dragged tabs; 0026: tearing
- packaging/mesmerize-cosmic-hdr/smithay/0003: tearing page flips; cosmic-settings/0008: the switch; top/0029-0032: tools and packaging
- upstream/cosmic-hdr/tools/kms-guest-test.sh: the compositor on a virtual display driver in a guest, no root needed
- upstream/cosmic-hdr/tools/frame-pacing-client.c, build-frame-pacing-client.sh: test client for all the new protocols
- dist-local/glass-perf2/: times and pictures of the stones (review.html); dist-local/desktop-basics/: review.html, tab videos, kms/ guest logs, suites/
- dist-local/lens-shape/: evidence of 25 Dec, window-shaped lens (review.html, clip/both.webm old/new, build.sh, run.sh, try.sh demo)
- dist-local/flux-pause/: Flux pause cases in a private session (run.sh COMPOSITOR DAEMON NAME, old/new result.txt)
- dist-local/applets-check/: real panel with Mesmer Glass and Flux applets in a private session (run.sh, wheel test tool eipointer.c)
- packaging/mesmerize-cosmic-ext-flux/0004-…patch: Flux pauses behind a lone tiled window, only visible windows count
- packaging/mesmerize-cosmic-panel/: the panel with the System tray popup (PKGBUILD, one patch)
- dist-local/tray/: System tray and controls widget: review.html (page.sh writes it), install.sh, try.sh, run.sh/client.sh tests, grow.mp4

- `packaging/mesmerize-cosmic-notifications/PKGBUILD` builds and tests System76 notification daemon with Mesmerize cleanup.
- `packaging/mesmerize-cosmic-notifications/0001-prune-disconnected-applets.patch` drops closed applets and tests live delivery.
- `packaging/mesmerize-cosmic-notifications/0002-notification-copy-and-select.patch` right-click copies a notification card's text (wl-copy), the text can be highlighted (NOTIF29).
- `packaging/mesmerize-cosmic-notifications/0003-notification-left-click-focus.patch` (NCLK30) a left click on a card focuses the window of the app that sent it; a click on the arch-update notice starts the update as the tray applet does (new src/focus.rs, src/arch_update.rs).
- `dist-local/notif-click/run.sh` runs the NCLK30 notification click test in a private nested session (BIN MODE NAME STEPS; needs private network).
- `dist-local/notif-click/driver.sh` client of that test: starts the daemon under test and the focus or arch scene, with a logging stand-in for the terminal.
- `dist-local/notif-click/window.py` GTK4 test window that logs when it becomes active.
- `dist-local/notif-click/review.html` evidence page for NCLK30 (pictures in evidence/, results in evidence/RESULTS.txt).
- `packaging/mesmerize-cosmic-hdr/wip/no-focus-nav/` Focus navigation removed: cosmic-settings and cosmic-comp patches (FOCUS29), README.
- `dist-local/focus29/` FOCUS29 evidence (Settings screenshots), repack.sh (mz43 -> mz44 with the two binaries replaced), the mz44 package (not installed).
- `dist-local/notif-copy/` nested test of the card copy and highlight (client.sh), pictures and clipboard captures, install.sh and undo.sh (mz4 / mz3), install-copied.sh and undo-copied.sh (mz5-1 + mz7-3 / mz4 + mz7-2).
- `packaging/mesmerize-cosmic-hdr/top/0041-private-portal-lifetime.patch` controls private settings and portal lifetime and scratch cleanup.
- `packaging/mesmerize-cosmic-hdr/top/0042-client-shutdown.patch` waits for applet clients before stopping watchers.
- `dist-local/boot25b/` local evidence. check.sh and steps drive clock popups, notify.sh and notify.steps reproduce reconnects, client.sh and pair.py spawn private panel and notification peers, recheck.txt records the session and unit checks.
- `auto-fsr/`: FSR 4 for fullscreen games and video: `service/` helper process, `common/` shaders and FSR calls, `session/mesmerize-game-env` Proton on Wayland with the Games switch, `tests/` offscreen desktop tests, `lab/` quality measurements, `docs/AUTO-FSR.md` how it works
- `packaging/mesmerize-auto-fsr/`: PKGBUILD of the helper, the ffx-vk-linux bridge and AMD's signed library
- `upstream/cosmic-hdr-fsr/`: git worktrees of the Auto FSR branches (cosmic-comp, smithay, cosmic-settings)
- packaging/mesmerize-cosmic-terminal/0005-text-halo-white-around-black-text.patch: white outline around black text in the halo tester, terminal mz7
- `packaging/mesmerize-cosmic-osd/`: PKGBUILD (1.12.0.mz1) and the patch that makes the password agent register again after polkit restarts
- `dist-local/polkit-agent/`: review.html (evidence), install.sh, test.log, build.log for PK26
- `packaging/mesmerize-boot-safety/`: `mesmerize-boot` (copies of the boot partition, snapshot checker, kept kernel), `mesmerize-rescue` + `rescue-*` (rescue image), pacman hooks, daily check, `tests/` (virtual computer, `all.sh`)
- `dist-local/boot-safety/`: install.sh, page.py + review.html, test logs, screenshots
- `packaging/mesmerize-iced/text-outline.py`: teaches the text renderers of a package build the outlined fonts (shared by all recipes)
- `packaging/mesmerize-desktop-parts/`: workspace overview, portal and on-screen keyboard with the outline (mesmerize-workspaces, -portal, -osk)
- `packaging/mesmerize-cosmic-ext-flux/session.conf`: Flux waits for the normal wallpaper and ends with the session
- `dist-local/outline-font/`: install.sh, review.html, nested.sh (offscreen pictures of one program), build-all.sh, build logs, font-settings-before/ (old font settings)
- `packaging/mesmerize-update/desktop/`: menu and tray entries named Mesmerize Update, environment for systemd, English tray text; `tests/tray.py` clicks the real tray icon
- `dist-local/round-26b/`: install.sh (all packages of the 26 Dec afternoon), review.html and its pictures, build logs, STATUS
- `dist-local/tray/busy.sh`, `busy.py`: processor use and wake-ups of the panel and its applets, tray shut and open, in a private offscreen session
- `dist-local/printer-26dec/paper-test.sh`: three sheets that tell which part of printing fails (page2.pdf, page3.pdf)
- packaging/mesmerize-cosmic-terminal/0006-text-halo-none-on-own-background.patch: no outline on a cell with its own background (selection, inverse, cursor), terminal mz9
- dist-local/halo-select/: offscreen pictures of a mouse selection in the terminal, mz8 against mz9 (run.sh, before*/ after*/, compare*.png, review.html)
- `dist-local/widgets-tv/`: test that unplugs a pretend screen (`run.sh`), pictures before and after, `review.html`
- `dist-local/wrong-devices/`: hdr mz36: `install.sh`, `check.sh` (after the restart), guest display tests, `review.html`
- `dist-local/journal-26dec/upstream-drafts.md`: reports for BlueZ and limine-snapper-sync, ready to send
- `mesmer-login/`: glass clock and login screen (LOGIN26)
  - `src/`: `clock.rs`, `digits.rs` the clock; `greeter.rs` what SDDM starts; `session.rs` start of the desktop; `root.rs` on, off, prepare, fallback
  - `theme/`: the SDDM theme; `system/`: units, polkit rule, SDDM settings
  - `tests/`: `guest.sh` a computer in memory with the real SDDM, `overlay.sh` unpacks packages for it, `drive.py` keys and pictures; scenarios `login.py`, `wrong.py`, `fallback.py`, `plain.py`
- `packaging/mesmer-login-sddm-theme/`: its package
- `dist-local/login-scene/`: install, undo, check, evidence page of LOGIN26
- `mesmer-gtk/`: one title bar, colours and glass for GTK programs and Flatpaks, the desktop's title bar as the default of browsers, on and off with `mesmer-gtk`; `tests/`
- `packaging/mesmerize-cosmic-session/mesmerize-safe-mode`, `mesmerize-safe.desktop`: safe mode for one login; `faces.py`: the 12 included user pictures; `tests/guest-recovery.py`
- `packaging/mesmerize-update/update-lib/left-alone`: the "Left as it is" list at the end of an update
- `docs/architecture/compositor-restart.md`: why windows cannot survive a compositor restart yet
- `dist-local/round-27/`: install, undo, check, TV checklist and evidence page of 27 Dec
- `dist-local/boot-errors/`: install, undo, check and evidence page of JRN27; `tests/` provokes the lines offscreen (`run.sh`, `osk.sh`, `closed-window.c`) and compares pictures (`look.py`)
- `mesmer-login/tests/nodisplay.py`: the computer starts while the television is off
- `packaging/mesmerize-cosmic-session/tests/guest-logout.py`: login, logout, login in a guest; counts the journal's lines
- `packaging/mesmerize-desktop-parts/{portal,osk}-0001-*.patch`: both end when their display is gone
- `dist-local/app-theme/`: `bench.sh` (programs on an invisible desktop), `pageshot.py` (picture of a web page in it)
- `videos/`: the six wallpaper videos as programs (scenes/*.frag), render.py makes the films, plays.json how often each plays
- `kron-shuffle/`: Kron Shuffle (one video after the other in Flux, plays per video), its user unit and tests
- `packaging/mesmerize-videos/`: package of both; films.sha256 names the films (kept in dist-local/round-28/videos)
- `packaging/mesmerize-kernel/`: CachyOS' kernel with sched_ext working and no TDX; test-vm.sh starts a kernel in a VM and loads a scheduler
- `auto-fsr/common/shaders/{splat,halfway,between}.comp`: frame generation; `auto-fsr/service/tests/film.py` (quality), `auto-fsr/tests/frames.sh` (in the compositor); `auto-fsr/tests/pointer-plane-guest.sh` (the pointer's glass on the pointer plane, in a guest)
- `dist-local/round-28/`: install.sh, undo.sh, check.sh, review.html, tv-checklist.html, kernel/ (install.sh, evidence, report for CachyOS)
- scripts/guest-cpus.sh: qemu arguments for a guest's processors (every thread, SMT shown; GUEST_CPUS=N)
- scripts/guest-cpu-test.sh: guest script that measures how work grows with the number of processors
- the desktop widgets are a repository of their own: `~/Documents/mesmer-widgets` (github.com/TheAssFoundation/mesmer-widgets)
- `scripts/build-package-sandbox.sh`: builds a package in AssCode's RAM sandbox (its makepkg settings: `dist-local/tools/makepkg/`, copied from /etc)
- `packaging/mesmer-widgets/`: their package, built from that repository; `packaging/mesmerize-cosmic-files/0005-edit-widgets-menu.patch`: "Edit widgets" in the desktop menu
- `packaging/mesmer-monitor/`: the system monitor's package, built from its own repository (`~/projects/mesmer-monitor`, github.com/TheAssFoundation/mesmer-monitor); takes the place of mesmerize-monitor
- `dist-local/widget-edit/`: install.sh, undo.sh, review.html, gallery.sh, pictures (`out/`, `media/`), the owner's first patch (`incoming/`)
- `mesmer-login/tests/reboot.py`: guest scenario: restart the computer from a desktop, read what is logged on the way down
- `packaging/mesmerize-cosmic-ext-flux/0008-…patch`: wallpaper video converted on the graphics card and shown without a copy (upstream/cosmic-ext-flux daemon/src/card.rs)
- `packaging/mesmerize-cosmic-ext-flux/0009-…patch`: cross-fade of two playing videos, switch and length (upstream/cosmic-ext-flux daemon/src/change.rs)
- `packaging/mesmerize-cosmic-ext-flux/0010-…patch`: sliders in Flux's popup wide enough to be used
- `packaging/mesmerize-cosmic-ext-flux/tests/`: matrix.sh (five sizes and scales), hard.sh (120 changes, pause, broken file, GIF), change.sh and wire.py (used by both), pace.c (missed pictures on the real screen), perf-live.py (processor and card in and between fades), top.py
- `dist-local/crossfade/`: evidence, install.sh and undo.sh of the cross-fade round
- `packaging/mesmerize-cosmic-panel/0005-…patch`: the tray opens at the first click after it was dismissed
- `dist-local/smooth-desktop/`: round of 28 Dec: install.sh, undo.sh, review.html, measured-live.txt
- `packaging/mesmerize-cosmic-hdr/wip/auto-stack/`: patches of automatic stacking (compositor, Settings) until they get numbers
- `dist-local/auto-stack/`: mz43 with install.sh, undo.sh, check.sh, review.html; tests: all.sh (everything), run.sh (one scenario), *.scen, win.py (test window), motion.py and blank.py (film checks), eikeys.c (knows Super)

## Public release (REL29, 29 Dec 2026)
- `packaging/release/desktop.list` — the parts that make the published desktop (desktop only)
- `scripts/release-collect.py` — gathers the built file of every part, refuses private paths, foreign libraries, native builds
- `scripts/release-arch.py` — the release archive (reproducible) and the AUR recipe
- `packaging/aur/mesmerize-desktop-bin/` — AUR recipe: PKGBUILD, .SRCINFO, mesmerize-desktop.install, mesmerize-login.install
- `packaging/release/tests/arch-guest.sh`, `arch-login.py` — clean Arch container and virtual machine: install, login, AMD's library, login screen, removal
- `packaging/release/foreign/` — Fedora and Ubuntu: `build.sh` (compile in a container), `in-container.sh`, `all.sh`, `recipes.list`, `fedora.setup`, `ubuntu.setup`, `pack.py` + `pack.sh` (the .rpm / .deb), `stock/` (Arch's recipes of five stock COSMIC helpers and the sound theme)
- `packaging/release/tests/foreign-logout.py` — scenario for foreign-guest.sh: N logouts in a row, does the login screen come back every time (REL29-VT)
- `packaging/release/tests/foreign-guest.sh`, `foreign-login.py` — the Fedora / Ubuntu release test: clean system in a container, started as a computer, login, lock, AMD's library, the login screen, removal (30 checks; `SELINUX=1` for Fedora enforcing)
- `packaging/mesmerize-gtk-nocsd/`, `mesmerize-libdisplay-info3/`, `mesmerize-clippy-land/` — recipes for plain x86-64 builds of parts that came from elsewhere
- `auto-fsr/session/mesmerize-fsr-setup`, `test-fsr-setup.sh` — fetches AMD's FSR library from AMD after showing the licence; its test
- `dist-local/release/review.html` — evidence page of the release; `dist-local/release/2026.12.29/` — archive, manifest, test output
- `scripts/desktop-local.sh` — the one desktop package for this computer from the parts in dist-local/desktop-local/parts (a given part file replaces its part); `dist-local/desktop-local/install.sh`, `undo.sh` — root part and the way back

packaging/mesmerize-switcher/        Alt+Tab (ALTTAB32): carousel of live window cards; PKGBUILD, README, man page, user unit
packaging/mesmerize-switcher/src/app.rs       windows in the order used, their live copies, keys, mouse, the hang guard
packaging/mesmerize-switcher/src/carousel.rs  where each card is; unit tests   gl.rs drawing   buffers.rs text.rs icons.rs (from Pivot, MIT)   ipc.rs next/previous
packaging/mesmerize-menu/            Mesmerize launcher (MENU31): grid, search, settings, Super toggle
packaging/mesmerize-menu/mesmerize-menu   the launcher (GTK4 + gtk4-layer-shell, Python)
packaging/mesmerize-menu/PKGBUILD         its package; data/ = hidden entries that send the old COSMIC names to the menu
packaging/mesmerize-apps/menu-page.svg    picture on the last first-start page
packaging/mesmerize-menu/menu_core.py     list of programs, settings file, theme colours, toggle's pid check (no display needed)
packaging/mesmerize-menu/tests/test_menu_core.py  16 unit tests of menu_core
dist-local/settings31/            OPEN31 evidence (review.html), new-user test (fresh-run.sh), settings source bundle
dist-local/crate31/               crate window, crates widget and Brave tests with a real pointer (run.sh)
dist-local/menu31/                         nested-compositor test client scripts, steps, screenshots (shots/), toggle-result.txt
dist-local/open32/               31 Dec: text files by double click, "always open with", never-stack list, dropped file names (review.html; run.sh + dbl.sh, drop.sh, menu.sh = boxes from the Super menu)
packaging/mesmerize-cosmic-files/0006-open-text-and-always-with.patch   text files of any ending open in the text editor; "always" box in Open with
packaging/mesmerize-cosmic-files/0007-view-buttons-and-trash-limit.patch   view and sort buttons in the header; oldest trash deleted when a drive is nearly full (src/trash/trim.rs)
packaging/mesmerize-cosmic-files/mesmerize-trash.{service,timer}   runs that check every five minutes
packaging/mesmerize-cosmic-hdr/wip/never-stack/   compositor half of the never-stack list (Settings half: cosmic-settings/0032)
packaging/mesmerize-crate/data/  Crate Yard's menu entry
