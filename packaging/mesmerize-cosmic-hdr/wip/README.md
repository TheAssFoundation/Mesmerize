# Work in progress, saved so it exists somewhere other than one disk

Snapshots refreshed on 26 December 2026 from the maintainer's cosmic-hdr checkout. **Not applied by any build, not tested,
not part of the installed package.** They are plain `git diff` output and apply with `git apply` on the commit named.

| File | Applies on | What |
|---|---|---|
| `cosmic-comp-uncommitted.patch` | cosmic-comp series, after patch 0039 | Implicit pointer grab while a button is held (`src/input/mod.rs`, `src/shell/focus/mod.rs`) |
| `top-uncommitted.patch` | top series, after patch 0045 | Packaging edits for two login entries (since replaced by one entry) and a pointer trace script |

See `BACKLOG.md` for what should happen to each.

The pointer grab in `cosmic-comp-uncommitted.patch` is known to break drag and drop. Do not build it in as it is.
The same idea for the stock compositor is tracked as patches in `packaging/mesmerize-cosmic-comp`.
