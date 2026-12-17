# Gamescope Desktop

Launch native Steam in a fullscreen Gamescope window on the current desktop. Keep your editors, browser and other desktop work running. Switch to a different desktop with the separate **Switch Desktop** button. There is no autologin change.

## Install on CachyOS or Arch

Run the downloaded self-contained installer with Bash as your regular user. From a source checkout, `/usr/bin/python3 -B install.py` does the same job. Installation is local to the current user. It does not install system packages. It refuses to overwrite unrelated or edited files. The installed scripts use `/usr/bin/python3` and a system PyQt installation.

Check for `gamescope`, native `steam`, `xorg-xwayland`, `python-pyqt6`, `qt6-svg` and `qt6-wayland`. The GUI can also use system PyQt5 with Qt SVG. Diagnostics can use `kscreen-doctor` and `wayland-info` when present. The desktop switch button uses systemd's `loginctl` and `busctl`. Flatpak Steam is outside this launcher’s scope.

1. Run `"$HOME/.local/bin/gamescope-desktop" --check` on your usual desktop to see the requested command and inspect dependencies. This only starts `gamescope --help`.
2. Open **Gamescope Desktop** from the app menu. Use **Diagnostics** for a preflight report and **Launch fullscreen** to play. Right-click the launcher and choose **Launch fullscreen** for the saved profile. You can also run `"$HOME/.local/bin/gamescope-desktop" --quick`.
3. If Steam is running, save your game, wait for Steam Cloud and confirm the restart. The launcher asks native Steam to shut down, waits for the current user's Steam client and web helpers to disappear in two consecutive checks, then checks once more before launch. This prevents a second Steam command from just raising the existing desktop window. An unresponsive Steam client blocks launch. The launcher never force-kills it.
4. Finish the game and choose **Exit Steam**. For a separate return button, launch **Return to Desktop (Gamescope)** or run `"$HOME/.local/bin/gamescope-desktop-exit"`. You can assign that file to a global shortcut in your desktop settings or add it as a native shortcut in Steam. The script requests a graceful exit and returns immediately. Confirm any prompts. Gamescope should close with its primary client. **Reopen desktop Steam** is off by default. When enabled it only relaunches a client that was open to begin with.
5. Closing the launcher window during play minimizes it. The app stays available from the task switcher. Keyboard grab stays off so desktop shortcuts are available where the host allows them.

### Default 4K120 profile on Wayland

```bash
gamescope --backend wayland -f -e -W 3840 -H 2160 -w 3840 -h 2160 -r 120 \
  --hdr-enabled --adaptive-sync --force-grab-cursor -- steam -gamepadui
```

The app resolves binaries to full paths and sets `ENABLE_HDR_WSI=1` and `DXVK_HDR=1` for the nested process tree when requesting HDR. It preserves the desktop's existing environment. Automatic backend selection uses Wayland when available and SDL on X11. The app never chooses the standalone DRM backend. It requests the specified nested game refresh and dimensions. Set the physical mode and adaptive sync policy separately on the desktop. The default holds the pointer in relative mode, which may affect menu navigation. Disable just **Force cursor grab** to isolate that case. Settings save when launching.

## Exit and session selection are separate

The system-wide `/usr/bin/steamos-session-select` remains package-owned. The nested process gets `~/.local/lib/gamescope-desktop/hooks` first on its own PATH. Its private `steamos-session-select` accepts `plasma`, `desktop` or no argument. It only queues a request to the launcher. It refuses requests to start Gaming Mode. The launcher checks the running Steam process tree and its private process session before issuing `steam -shutdown`. An idle exit command or uncertain process ownership leaves ordinary Steam alone. The private named pipe carries a single exit event. No stored PID, daemon, session restart, login configuration write or package removal is required.

Use normal **Exit Steam** or the dedicated return shortcut for your initial runs. Steam's **Switch to Desktop** menu is client-dependent. This app uses `-gamepadui`, without forcing SteamOS device emulation. A client using a fixed absolute path or a D-Bus session service can bypass a private PATH hook. That route could trigger the real system switcher. The app does not intercept those interfaces. Only a log line reading `Private steamos-session-select received.` confirms the private hook handled that event. To test the hook without touching the system script, run this exact path while inside a test session, with the game closed.

```bash
"$HOME/.local/lib/gamescope-desktop/hooks/steamos-session-select" plasma
```

**Switch Desktop** is separate. It lists installed desktop entries and offers running local graphical sessions of the same user and seat. It also offers the login chooser when the display manager advertises support. Before switching it requests a lock and waits for confirmation. If the desktop cannot confirm the lock it stays on that desktop. Starting another graphical session for the same user depends on your login manager. A separate test account can keep simultaneous sessions isolated. Only actually installed session entries appear. No COSMIC or Rustoleum login is created here.

## Compare against the existing Gaming Mode

Keep the current kernel, normal Gamescope session, login manager, monitor input, cable, RADV version, resolution, game, settings, Steam runtime and controller identical. Test your existing Gaming Mode first and record a reference. Then try the nested app. Only change one variable per run. Use **Diagnostics** before and during play. **Open logs** shows private files under `${XDG_STATE_HOME:-$HOME/.local/state}/gamescope-desktop`. They can contain local paths, game or Steam output and account details. Review before sharing.

| Check | Evidence to record |
|---|---|
| Lifecycle | Three starts with Steam closed, three with it open. Exactly one active Steam client. Confirm a blocked shutdown never spawns a second client. Try both exit buttons. Existing non-Steam desktop apps and unsaved test buffers must survive. |
| HDR | Confirm the host output is in HDR and Gamescope has its WSI layer available for the game's architecture. Use a known HDR title, check its output mode and a calibrated test image for black level, white clipping and highlights. Compare HDR off and on with VRR fixed. A desktop HDR badge alone can persist with SDR content. |
| VRR | Keep HDR fixed. Vary a known workload between two in-range frame caps, for example 75 and 100 fps if supported. Record display-side live refresh, game frame times and pacing. Compare adaptive sync disabled and enabled. A 120 Hz mode label gives no VRR evidence. |
| Combined | Verify 3840 × 2160 at nominal 120 Hz with both features enabled, clean SDR overlays, no washed-out menus or intermittent blanking. Avoid debug switches that force support. |
| Input and audio | Controller navigation and reconnect, haptics, Steam overlay, on-screen keyboard, relative pointer, focus return, audio output, volume and microphone. Check suspend and resume separately after saving work. |
| Performance | Warm both paths equally. Alternate at least five paired runs in the same scene. Record median and 99th percentile frame times, dropped frames, CPU/GPU load and kernel/driver warnings. Pause unrelated render jobs and recordings. |
| Desktops | Save work, test lock and return on the current desktop, then independently test the second desktop once installed. Verify the normal login route is unchanged. |

A verified launcher does not establish full parity with a dedicated session. Hold removal while any required check is missing. After parity, capture the installed package inventory and review dependency impact without modifying the system.

```bash
pacman -Qi gamescope-session-cachyos
pacman -Ql gamescope-session-cachyos
pacman -R --print --print-format '%n %v' gamescope-session-cachyos
```

Keep the `gamescope` compositor and Steam. Review the active display manager's autologin target and recovery login before any separate package removal. No uninstallation of the system session is included here.

## Local tests and removal

From source, run `/usr/bin/python3 -B tests/test_app.py -v` and `/usr/bin/python3 -B tests/integration.py`. The second exercise uses stand-in programs in a temporary home. It requires Qt and asks you to close real Steam before running the process fixture.

To remove just this user app, exit Gamescope first and run the following command. It leaves settings and logs in place.

```bash
/usr/bin/python3 -B "$HOME/.local/lib/gamescope-desktop/install.py" --uninstall
```

[Gamescope options](https://github.com/ValveSoftware/gamescope/blob/master/src/main.cpp) · [CachyOS selector](https://github.com/CachyOS/gamescope-session/blob/a8f4111c5c04d9c70717b015a935b92fc4b8fdbe/usr/bin/steamos-session-select) · [Arch-Deckify installer](https://github.com/unlbslk/arch-deckify/blob/8f080b696ef3fd2a0514ee90a1b6632df2b07df8/install.sh#L150-L195) · [CachyOS client routing report](https://github.com/CachyOS/CachyOS-Handheld/issues/141) · [loginctl](https://www.freedesktop.org/software/systemd/man/latest/loginctl.html)
