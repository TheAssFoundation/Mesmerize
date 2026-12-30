#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# The one desktop package (mesmerize-desktop-bin + mesmerize-login-bin) for THIS computer, from the parts it runs.
# Since 29 December 2026 the owner's computer has the one package and none of the separate ones, so a newer build of
# one part is installed by making the one package again with that part exchanged:
#
#   scripts/desktop-local.sh [PART.pkg.tar.zst ...]      then:  pkexec bash dist-local/desktop-local/install.sh
#
# The parts are kept in dist-local/desktop-local/parts/ (one file per part; a file given here replaces the part of the
# same name). The first run fills that folder from the separate packages still installed. Each run makes
# dist-local/desktop-local/build-N/ with the two packages, release number 1.N (above the published 1, so an AUR helper
# does not put the published one back). Nothing is compiled: it is a repack, in RAM. Run on the desktop.
# Publishing is another thing: scripts/release-collect.py + release-arch.py + the test in packaging/release/tests.
# Written with AI assistance (Claude).
set -euo pipefail
M=$(cd "$(dirname "$0")/.." && pwd); L=$M/dist-local/desktop-local; parts=$L/parts; mkdir -p "$L"
ver=$(sed -n 's/^pkgver=//p' "$M/packaging/aur/mesmerize-desktop-bin/PKGBUILD")
name() { bsdtar -xOf "$1" .PKGINFO | sed -n 's/^pkgname = //p'; }
if [ ! -d "$parts" ]; then
  echo "first run: the parts as they are installed now"
  python3 "$M/scripts/release-collect.py" "$L/first" | tail -3
  mkdir "$parts"; cp -L "$L/first/pkgs"/* "$parts/"; rm -rf "$L/first/pkgs"
fi
for f in "$@"; do
  n=$(name "$f"); [ -n "$n" ] || { echo "$f is not a package file" >&2; exit 2; }
  for old in "$parts"/*; do [ "$(name "$old")" != "$n" ] || { echo "replacing $(basename "$old") by $(basename "$f")"; rm -- "$old"; }; done
  cp -- "$f" "$parts/$(basename "$f" | tr : _)"
done
n=$(( $(cat "$L/count" 2>/dev/null || echo 0) + 1 )); out=$L/build-$n; [ ! -e "$out" ]
MZ_PARTS=$parts python3 "$M/scripts/release-collect.py" "$out" | tail -4
# RAM for the archive (about 0.5 GB): /dev/shm when it has room, else /tmp (also RAM here). Other jobs may fill /dev/shm.
base=/dev/shm; [ "$(df --output=avail -B1 /dev/shm | tail -1)" -gt 3000000000 ] || base=/tmp
w=$(mktemp -d "$base/mz-desktop-local.XXXXXX"); trap 'rm -rf -- "$w"' EXIT
MZ_RECIPE_DIR=$w/recipe MZ_PKGREL=1.$n MZ_LOCAL=1 python3 "$M/scripts/release-arch.py" "$out" "$ver" | head -1
mv "$out"/mesmerize-desktop-*-arch-x86_64.tar "$w/recipe/"
(cd "$w/recipe" && BUILDDIR=$w/build PKGDEST=$out SRCDEST=$w/recipe makepkg -f -d --noconfirm > "$out/makepkg.log" 2>&1) || { tail -20 "$out/makepkg.log"; exit 1; }
rm -rf "$out/pkgs"; echo "$n" > "$L/count"; ln -sfn "build-$n" "$L/newest"
ls -la "$out"/*.pkg.tar.zst
echo "install it:  pkexec bash $L/install.sh"
