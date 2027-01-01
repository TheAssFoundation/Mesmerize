# zensmu GUI follows the COSMIC theme

**What:** `zensmu-gui` (upstream brauliobo/zensmu, MIT, egui app) painted every surface with a fixed dark palette, so it ignored the COSMIC theme. The patch makes it read the COSMIC colours the desktop writes (`~/.config/cosmic/com.system76.CosmicTheme.{Dark,Light}/v2` and `CosmicTheme.Mode`). It follows light and dark, re-reads the theme every 2 seconds, and falls back to the original dark palette if anything is missing.

**Base:** upstream commit `6f2a8fe9df909cc1ec70e0c5adcc6f31a8f2c7ea` (v0.13.19). Patch `0001-follow-the-cosmic-desktop-theme.patch` (28 files). `cargo fmt` was run, which is why many view files show changes.

**Written with AI assistance** (Claude, via AssCode). Upstream has no contribution guide and no AI-use policy (checked 1 Jan 2027).

**Status (1 Jan 2027):**
- Built: yes (release build in the RAM sandbox, 42 s).
- Tests: 50 pass on the base and on the patched tree; 1 more test reads the real COSMIC files and is ignored by default (`cargo test -p zensmu-gui -- --ignored --nocapture`). On the owner's machine it read the dark theme correctly (canvas #252424, panel #323131, text #E2E2E2, accent #92CF9C).
- Bug found and fixed while testing: every colour line ends with a comma, the parser kept it, and all colours failed to parse. The tests caught it.
- Seen on screen by the owner on 1 Jan 2027: "its amazing". There is no automatic screenshot test: egui_kittest does not build with egui-winit 0.31.1 (it turns on egui's accesskit feature).
- Installed on the owner's machine in place of `/usr/bin/zensmu-gui` of zensmu-bin 0.13.19. An update of that package puts the upstream program back.
- Not offered upstream yet. Owner decides.

**Build:** `packaging/zensmu-cosmic-theme/build.sh OUTDIR`, in the RAM sandbox (`ram_scope: build`). It clones upstream at the base commit, checks the hash, applies the patch, runs the tests, then builds.
