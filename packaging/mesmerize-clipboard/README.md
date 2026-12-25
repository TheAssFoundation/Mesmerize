# Clipboard with memory

COSMIC 1.12 has no clipboard manager: what you copied is gone when the app you copied from closes, and there
is no history. Mesmerize uses two existing projects instead of writing its own:

| Part | Project | Licence | What it does here |
|---|---|---|---|
| History applet | [Clippy Land](https://github.com/k33wee/clippy-land) 2.0.0 by k33wee | GPL-3.0-or-later | Panel applet: history of copied text and images, search, pin, preview. `Super+V` opens it (`cosmic-applet-clippy-land --toggle`). |
| Persistence | [wl-clip-persist](https://github.com/Linus789/wl-clip-persist) 0.5.0 by Linus789 | MIT | Keeps the current clipboard after the source app closes. Runs as a user service. |

- `PKGBUILD.clippy-land`: the AUR recipe (cosmic-ext-applet-clippy-land, maintainer AngelSherry, commit 344792e) with
  the checksum of upstream's tag v2.0.0 as it is now (upstream re-tagged it three days after the recipe was pinned).
  It applies `clippy-land-0001-*.patch`: the applet leaves quietly at logout, where it used to abort (core dump).
- `wl-clip-persist.service`: the user unit (`~/.config/systemd/user/`, enabled for `graphical-session.target`).
- Panel: `io.github.k33wee.clippy-land` in the right wing of `com.system76.CosmicPanel.Panel/v1/plugins_wings`.
- Shortcut: `Super+V` in `com.system76.CosmicSettings.Shortcuts/v1/custom`.

Not yet a Mesmerize package: on the reference machine these were set up by hand as listed.
Known limit: Clippy Land keeps only pinned entries across a logout; the rest of the history is per session.
