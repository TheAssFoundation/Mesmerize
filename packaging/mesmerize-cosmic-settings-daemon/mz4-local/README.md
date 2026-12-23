# mesmerize-cosmic-settings-daemon 1:1.12.0.mz4 (as installed on the reference machine)

The `PKGBUILD` one folder up is **mz3** and builds from this repository alone. **mz4** adds "KDE colours
follow the COSMIC palette" and was built on the reference machine from local checkouts; it cannot yet be
rebuilt from this repository alone, because it needs a patched libcosmic. The sources are kept here so that
nothing exists on one disk only:

- `0001-settings-daemon-epoch-1.12.0-to-6aa4411.patch`: cosmic-settings-daemon, tag `epoch-1.12.0` to branch
  `mesmerize/gtk-twin` 6aa4411. Its last commit points Cargo at a local libcosmic path and is local-only.
- `0001-cosmic-theme-…kde-colour-scheme.patch`: libcosmic 3479b2f plus one commit (the KDE colour scheme writer).

To do: a PKGBUILD that applies the libcosmic patch during the build instead of a local path.
