# Weird issues log (menu and test harness)
Kept so they can be addressed together. Each entry: what was seen, where, whether it is a real defect.

1. **Terminal start shows nothing** (owner, 30 Dec, on the desktop). Two runs of `~/.local/bin/mesmerize-menu` printed only `WARNING: radv is not a conformant Vulkan implementation` and no window appeared. Nested test with a focused window and the launcher started from a shell: window shown and stayed (`dist-local/menu33/terminal-then-menu.png`, focus log `active=True`). Not reproduced. Need from owner: does the Super key open it, and the output of `MZ_MENU_DEBUG=1 ~/.local/bin/mesmerize-menu` (focus lines are printed to stderr).
2. **`radv is not a conformant Vulkan implementation`**: normal Mesa driver notice for GTK's renderer. Not an error. Not bwrap (bwrap only exists in my sandbox, not on the desktop).
3. **`GLib-GIO-CRITICAL: g_list_store_remove: assertion '!g_sequence_iter_is_end (it)' failed`** when the launcher closes (nested runs). Real GTK warning, source not traced yet. Candidate: a popover or the search entry being removed while the window closes.
4. **`Failed to connect to user scope bus via local transport`** (nested test log). Expected inside the private test session (no systemd user bus there). Not a desktop defect.
5. **`Failed to initialize layer surface, GTK4 Layer Shell may have been linked after libwayland`**: happens only when the preload is skipped (my own diagnostic run set `MZ_MENU_PRELOADED=1`). The normal start preloads the library and does not show it.
6. **`ei step needs EIKEYS`** (sandbox test runner): the typing step needs `EIKEYS=dist-local/tools/eikeys`. Harness setting, not a defect.
7. **`ModeNotFound` / `mode or scale not set`** (nested test): the output size needs `COSMIC_BACKEND=x11 COSMIC_X11_SIZE=WxH XRESIZE=...` as well as `cosmic-randr mode`. Harness setting.
8. **`PyGIDeprecationWarning: GLib.unix_signal_add`**: fixed (now `GLibUnix.signal_add`).
