# Keeping windows when the compositor restarts

**Status:** investigated on 2026-12-26 (FIN26-G). Nothing built, nothing promised.

**Answer: not now.** When the compositor dies, every open program goes with it, and this cannot be changed from the
compositor's side alone. What stays true: the desktop itself comes back (process recovery), open programs do not.

## What was tested

COSMIC's HDR compositor (mz38 source) in a nested session, seven programs open, compositor killed (`kill -9`) and started
again under the same socket name. Scripts: `dist-local/comp-restart/` (`step.sh`, `keep.py`, `step-kept.sh`).

| Program | Plain restart | Socket kept open for them (`keep.py`) |
|---|---|---|
| GTK 4 (Calculator), GTK 3 (Network Connections) | gone, "Lost connection to Wayland compositor" | gone |
| COSMIC's own (Text Editor, iced/winit) | gone, "Broken pipe" | gone |
| Electron 44 | gone | gone |
| X11 through Xwayland (Zenity) | gone: Xwayland belongs to the compositor | gone |
| Qt 6.12.1 | gone | gone |
| Qt 6.12.1 with `QT_WAYLAND_RECONNECT=1` | gone | reconnects (asks for the registry again), then crashes (SIGSEGV) |

## Why

- A Wayland program holds its windows through one connection. When that breaks, the toolkit has to connect again and make
  every window, buffer and input object anew. Only Qt has code for it, and in this test it crashed. The cause of that crash
  was not looked into (one program, qt6ct; core dumps exist).
- GTK has a draft change for it, winit (COSMIC's programs) an open issue (3427). SDL and Chromium were not checked.
- Steam and most games run through Xwayland. Their X server would have to outlive the compositor.
- A program between the two that remembers all windows and plays them to a new compositor (as `wprs` does for remote windows)
  would cover every toolkit, but every frame, HDR, VRR and direct scanout would go through it. That is the opposite of what
  this desktop is for.

## What would be sensible later

1. Hold the listening socket outside the compositor (cosmic-session), so that programs which can reconnect do. Small, and
   worth it once GTK or winit can.
2. Look into the Qt crash, and report it to Qt if it is theirs.
3. Until then: fewer compositor crashes, and programs that save their own state.
