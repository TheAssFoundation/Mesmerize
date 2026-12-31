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

## film-frames (29 December 2026): tested, meant for the next build
Frame generation for video (BACKLOG MFG29). `cosmic-comp/` applies on d3cf91785 (series patch 0056), `cosmic-settings/` on 05e4627c2 (and
together with the accessibility patch 0024). Also as branches in the cosmic-hdr checkout: `mesmerize/film-frames` and
`mesmerize/film-frames-settings`. Package mz41 is mz40-6 with these two. They become numbered series patches once the other work in
those checkouts has its numbers. **Whoever builds a newer mesmerize-cosmic-hdr: include both, and mesmerize-auto-fsr 0.4.0 with it**
(the helper speaks protocol 3; a compositor without the patch cannot use it and stretches the picture).

## glass-and-pointer (29 December 2026): tested off the real display, package mz42
Two patches on top of film-frames (cosmic-comp 095990b31): the glass panes copy and blur at every second picture (BACKLOG GLASS29,
branch `mesmerize/glass-half`), and the Mineral Kite's glass on the display's pointer plane (KITE29, branch `mesmerize/kite-plane`,
which contains both). Store keys in net.mesmerize.Glass: `every_picture` = true and `cursor_glass` = false bring the old ways back.
Test: `auto-fsr/tests/pointer-plane-guest.sh`. **Whoever builds a newer mesmerize-cosmic-hdr: include these too.**

## auto-stack (29 December 2026): tested, meant for the next build
A program's second window becomes a tab of the first (BACKLOG STACK29). `cosmic-comp/` applies on glass-and-pointer (35062474c), `cosmic-settings/`
on film-frames plus the accessibility patch 0024. Also as branches in the cosmic-hdr checkout: `mesmerize/auto-stack` and
`mesmerize/auto-stack-settings`. Package mz43 is mz42 with these two. Not in it: TILE29-1 (another session's, not finished).

## never-stack (31 December 2026): tested off the real display, package mz45
Programs whose windows never become tabs (BACKLOG STACKLIST31): store key `auto_stack_exceptions` in com.system76.CosmicComp, a list of app
ids, at first only `net.mesmerize.Crate` (Crate Yard). Applies on auto-stack (95c96fe9e) plus no-focus-nav; the list in Settings is patch 0032 of the
cosmic-settings series. Tests: `dist-local/auto-stack/never.scen`, `never-settings.scen`. Package mz45 is mz44 with these two.
**Whoever builds a newer mesmerize-cosmic-hdr: include it.** Not in it: TILE29-1.
