# Mesmerize history

Mesmerize is an independently maintained desktop environment derived from System76's COSMIC. This file sums up where
the repository comes from and what has been done in it. The complete record is the Git history itself, which is kept
intact: every upstream commit, author and date is still in this repository (`git log`).

## Origin: COSMIC Epoch (April 2022 to November 2026)

This repository began as [pop-os/cosmic-epoch](https://github.com/pop-os/cosmic-epoch), the repository that pins the
COSMIC desktop's components as Git submodules. Its history up to the tag `epoch-1.12.0`
(commit `8653f82a0094894ef69c685923e5f78371b70f8c`, 24 November 2026) is preserved here unchanged: 273 commits by
49 authors.

Authors of that history, by number of commits:

Jeremy Soller (87), Victoria Brekenfeld (43), Ashley Wulber (14), Carl Richell (14), Ron Waldon-Howe (14), Ian Douglas Scott (10), Jack Boswell (9), Jacob Kauffmann (7), Michael Aaron Murphy (6), soloturn (5), killertofus (4), Michael Murphy (4), Ron Waldon (4), Dilawar Singh (3), Hadi Chokr (3), Rerum02 (3), Vixea (3), Vukašin Vojinović (3), Aaron Honeycutt (2), Brad Lohmeyer (2), Levi Portenier (2), PixelDoted (2), Qasim Khan (2), wiiznokes (2), Alex (1), Antony Thomas (1), asahi-m (1), AVOnyX (1), Craft (1), dawe (1), Dominic (1), Dr. Quinten Van Damme (1), Eduardo Flores (1), Fizzify (1), golden-spiral (1), Harshit Vijay (1), JPSxzy8 (1), Laurențiu Nicola (1), Marcin Jahn (1), Mark Tomlin (1), Mark Wagie (1), Nazar Mokrynskyi (1), Pebor (1), Prasanna Loganathar (1), Pratham Patel (1), rezso (1), Snêu (1), steelswords (1), Tuan Anh Tran (1)

The components themselves (compositor, panel, settings, applets and the others listed in `.gitmodules`) are developed by
System76 and the COSMIC contributors in their own repositories under <https://github.com/pop-os>. Mesmerize refers to
them as submodules at the pins in [docs/epoch-1.12.0-pins.txt](docs/epoch-1.12.0-pins.txt); their histories, licences and
copyright notices live in those repositories and are not altered.

## Mesmerize (from 17 December 2026)

Work by The Ass Foundation on top of COSMIC Epoch 1.12.0. Changes to upstream components are kept as patch series and
package recipes under [packaging/](packaging/), not as rewritten upstream history.

| Date | What |
|---|---|
| 17 Dec 2026 | Project started on COSMIC Epoch 1.12.0 ("Rustoleum" source preparation), nested Steam desktop launcher |
| 21 Dec 2026 | `mesmerize-theme` (COSMIC theme bundles from a JSON spec); Mesmerize Desk prototype, then retired with its theme settings moved into COSMIC Settings > Appearance; settings daemon that keeps GTK, KDE and Qt apps on the desktop theme; desktop menu flyout for live wallpapers; terminal with desktop clipboard keys |
| 22 Dec 2026 | `mesmerize-readline`; System76's COSMIC Trademark Policy removed from this repository (it is upstream's text, not ours) |
| 23 Dec 2026 | Project README; process recovery policy and `mesmerize-cosmic-session` (supervised session, automatic reconnection, Process protection switch); boot error check; one login entry; HDR and VRR compositor patch series (`mesmerize-cosmic-hdr`, based on [FisiFla/cosmic-hdr](https://github.com/FisiFla/cosmic-hdr)); clipboard history; Mesmer Glass lens, glass behind desktop widgets; live wallpaper cross-fade fixes for [cosmic-ext-flux](https://github.com/franz-net/cosmic-ext-flux) |
| 24 Dec 2026 | Taskbar window previews on hover (`mesmerize-cosmic-applets`); glass pointer, widget opacity and shadow; repository recorded as independent (this file) |

Parts of the Mesmerize work were written with AI assistance (Claude, Codex), reviewed and tested by the maintainer.

## Repository independence (24 December 2026)

- The authoritative repository is <https://github.com/TheAssFoundation/Mesmerize>. On GitHub it is a standalone
  repository, not a fork.
- `pop-os/cosmic-epoch` is kept as a fetch-only remote named `upstream` for importing fixes and for attribution.
- Internal COSMIC names (binaries, configuration namespaces, D-Bus interfaces) are unchanged.
- Mesmerize contains COSMIC-derived code and says so. It is not affiliated with or endorsed by System76.

## Source preservation and safe maintenance (24 December 2026)

- Every Mesmerize change to upstream code is a tracked patch series with its exact upstream base and resulting tree in
  `packaging/series.tsv`, checked by `scripts/verify-patches.sh`. This includes the whole HDR, VRR, cursor and glass
  work on cosmic-hdr, which until then existed only in one local checkout.
- Component pointers in the repository were set back to the upstream Epoch 1.12.0 pins; five had drifted to local
  commits that a fresh clone could not fetch.
- The maintenance scripts inherited from cosmic-epoch, which force-push and hard-reset component checkouts, were
  retired behind a guard. `scripts/release-tag.sh` replaces them: preflight by default, never forces.
- `CONTRIBUTING.md` (open to human and AI-assisted contributions) and `BACKLOG.md` were added.

## Licences and credit

The repository's [LICENSE](LICENSE) (GPL-3.0) and every component's own licence, copyright notices and author
attribution are retained. Third-party projects that Mesmerize packages or patches are credited in the recipe folders
under [packaging/](packaging/) and in the [README](README.md#upstream-acknowledgments).
