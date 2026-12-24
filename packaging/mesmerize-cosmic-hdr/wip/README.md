# Work in progress, saved so it exists somewhere other than one disk

Snapshots taken on 24 December 2026 from the maintainer's cosmic-hdr checkout. **Not applied by any build, not tested,
not part of the installed package.** They are plain `git diff` output and apply with `git apply` on the commit named.

| File | Applies on | What |
|---|---|---|
| `cosmic-comp-stash-implicit-pointer-grab.patch` | cosmic-comp series, after patch 0014 | A stash: implicit pointer grab while a button is held (`src/input/mod.rs`, `src/shell/focus/mod.rs`) |
| `cosmic-comp-uncommitted.patch` | cosmic-comp series, after patch 0014 | Uncommitted edits to the widget shadow and the render path (`shadow.rs`, `render/wayland/mod.rs`) |
| `top-uncommitted.patch` | top series, after patch 0020 | Packaging edits for two login entries (since replaced by one entry) and a pointer trace script |

See `BACKLOG.md` for what should happen to each.
