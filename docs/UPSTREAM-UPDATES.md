# Sources, patches and upstream updates

Mesmerize does not fork the components it builds on. The repository holds:

- **Pins.** Each COSMIC component is a Git submodule recorded at the exact upstream revision of COSMIC Epoch 1.12.0
  ([epoch-1.12.0-pins.txt](epoch-1.12.0-pins.txt)). The repository never records a component revision that upstream
  does not have. `scripts/prepare-rustoleum.sh --check` compares the two.
- **Patch series.** Every Mesmerize change to someone else's code is a numbered patch under `packaging/<package>/`.
- **The manifest** [`packaging/series.tsv`](../packaging/series.tsv): for each series the upstream URL, the exact base
  revision, the patch folder, and the Git tree the patches must produce.
- **Recipes.** Each `PKGBUILD` fetches upstream at a fixed revision and applies its patches in `prepare()` with
  `git apply --check` first, so a patch that no longer fits stops the build.

Other sources (not COSMIC submodules) and their pins: cosmic-hdr (four branches, in `series.tsv`), cosmic-ext-flux
(`cc9897d2`, in its PKGBUILD and `series.tsv`), libdisplay-info 0.3.0 (`47a5590e`, in the HDR PKGBUILD), libcosmic
(`3479b2fd`) and iced (`25ad1b4f`) in `series.tsv`, readline 8.3 patch level 6 in its PKGBUILD.

## Checks

    scripts/verify-patches.sh            # every series applies in order and gives the recorded tree (offline)
    scripts/verify-patches.sh --fetch    # the same from the upstream URLs, as a fresh machine would
    scripts/test-maintenance.sh          # the maintenance scripts against throw-away fixtures
    scripts/prepare-rustoleum.sh --check # Epoch base, tag and the 30 component pins

A missing patch, a gap in the numbering, a patch that does not apply, or a result that differs from the recorded tree
is an error. Nothing is skipped, and no build falls back to unpatched upstream source.

## Building the HDR compositor from this repository alone

    scripts/build-hdr-from-patches.sh /path/to/new/output/folder

It fetches cosmic-hdr's four upstream branches at the recorded revisions, applies the series (`scripts/hdr-source.sh`),
checks the trees, and runs `makepkg` in RAM inside a memory-capped systemd scope. Nothing is installed.

## Adding or changing a patch

1. Work in the component's checkout on a branch that starts at the recorded base.
2. Commit with a message that says what and why. Disclose significant AI assistance.
3. Export: `git format-patch -o packaging/<package>/ <base>..HEAD` (replace the folder's numbered patches).
4. Record the new tree in `packaging/series.tsv` (`git rev-parse 'HEAD^{tree}'` in the checkout).
5. Run `scripts/verify-patches.sh`. Bump `pkgver`/`pkgrel` and list the patch in the PKGBUILD's `source`.
6. Commit the patch, the manifest and the recipe together.

Work that is not finished goes in a `wip/` folder beside the series, described in its README and in `BACKLOG.md`. It is
never applied by a build.

## Importing a new upstream version

1. Fetch upstream (`git fetch upstream` here for cosmic-epoch; `git fetch origin` inside a component checkout).
2. Read upstream's changes since the recorded base. Drop any Mesmerize patch that upstream has made unnecessary.
3. In the component checkout, rebase the Mesmerize branch onto the new upstream revision; resolve conflicts by hand.
4. Run the component's own tests and the package's `check()`.
5. Export the series again, and update the base revision and tree in `series.tsv`, the pin in the PKGBUILD and, for a
   new Epoch, a new pins file.
6. `scripts/verify-patches.sh`, then build the package (`scripts/build-package.sh <package>`), install it on a test
   session, and run `scripts/boot-check.sh` after the next login ([DEBUGGING.md](DEBUGGING.md)).
7. Record what was and was not checked in `BACKLOG.md`.

Fixes to upstream's own bugs are offered to upstream first where upstream accepts them (an issue that links to the
patch here). COSMIC's pull request rules do not accept AI-written content, so nothing AI-assisted is offered to pop-os.

## Releases and destructive operations

- `scripts/release-tag.sh VERSION` runs a preflight and changes nothing. `--tag` creates a local tag, `--publish` pushes
  that one tag after the repository name is typed. It never forces and never moves or deletes a tag.
- Force-pushes, history rewrites, and deleting or moving published tags are done only by the maintainer, by hand.
- The scripts inherited from cosmic-epoch (`tag.sh`, `policy-update.sh`, `version-update.sh`) force-push and hard-reset
  component checkouts. They are retired in [upstream-github/scripts](upstream-github/scripts) behind a guard and must
  not be revived as they are.
