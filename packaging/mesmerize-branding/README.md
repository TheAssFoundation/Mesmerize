# Names, logos and credits

Mesmerize is built from System76's COSMIC desktop. COSMIC is a trademark of System76, Inc. Mesmerize is not made,
endorsed or supported by System76, and does not use the COSMIC name or logo as its own.

**What a person sees says Mesmerize.** `rebrand.py` runs in the `prepare()` step of each recipe and changes the
translations, desktop entries, AppStream metadata, window titles and About pages. About pages point to this
repository for source and bug reports, and keep naming System76 as developers. The Mesmerize logo (`icons/mesmerize-logo.*`, the owner's glass picture cut out by
`make-logo.py`; until 31 December 2026 it was the Assle, `make-icons.py`) is on the App Library, its panel button and the first-start setup.

**What programs read is unchanged:** `com.system76.*` application ids, `cosmic-*` commands, settings folders,
D-Bus names, `Categories=COSMIC`, `OnlyShowIn=COSMIC` and `XDG_CURRENT_DESKTOP=COSMIC`. Applications, applets,
portals and saved settings depend on them, and so does taking fixes from upstream. The icon theme's folder stays
`Cosmic` for the same reason; it is displayed as "Mesmerize".

**Kept, because the licences ask for it or because it is simply true:** every licence file and copyright notice, the
authors in the history, "from … by System76" in the package descriptions, and the names of things that belong to
others ("COSMIC Flatpak" is System76's own software source in the store).

| Part | Licence | From |
|---|---|---|
| Applications, applets, compositor, settings, session | GPL-3.0-only | System76 (COSMIC); compositor and settings also FisiFla (cosmic-hdr) |
| Icon theme | CC BY-SA 4.0 | System76 (COSMIC Icons); changed: the displayed name |
| Theme bundles | CC BY-SA 4.0 and GPL-3.0-only | System76; changed: wallpapers and the name of the default look |
| Wallpapers | public domain / CC0 | see `../mesmerize-artwork/PAINTINGS.tsv` (painter, title, year, source, licence statement, checksum) |

The wallpapers are photographs of paintings by Kandinsky, Klee, Marc, Monet and Van Doesburg, marked public domain or
CC0 on Wikimedia Commons. All five painters died before 1945, so the works are free where copyright lasts 70 years
after death; for the United States we rely on the status Commons states for each file.
