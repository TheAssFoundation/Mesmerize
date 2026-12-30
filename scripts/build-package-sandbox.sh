#!/bin/bash
# Build one of packaging/<name> with makepkg inside AssCode's RAM sandbox (bash with ram_scope: "build"), tests included. The sandbox
# is the memory limit and the RAM folder, so there is no systemd scope here; on a normal desktop use build-package.sh.
# For packages that need nothing downloaded and nothing installed for the build. makepkg's settings are not visible in the sandbox:
# dist-local/tools/makepkg is a copy of /etc/makepkg.conf and /etc/makepkg.conf.d.
# Usage: scripts/build-package-sandbox.sh mesmerize-widgets
# Output: dist-local/<name>-<pkgver>-<pkgrel>/ (package + logs); never overwrites.
set -euo pipefail
n=${1:?package folder under packaging/}; M=$(cd "$(dirname "$0")/.." && pwd); S=$M/packaging/$n; conf=$M/dist-local/tools/makepkg/makepkg.conf
V=$(sed -n 's/^pkgver=//p' "$S/PKGBUILD"); R=$(sed -n 's/^pkgrel=//p' "$S/PKGBUILD"); D=$M/dist-local/$n-$V-$R
test ! -e "$D"; test -r "$conf"
w=$(mktemp -d "/tmp/mz-pkg-$n.XXXXXX"); trap 'rm -rf -- "$w"' EXIT
[ "$(findmnt -T "$w" -n -o FSTYPE | tail -1)" = tmpfs ] || { echo "$w is not in RAM"; exit 1; }
mkdir -p "$w"/{build,src,tmp,out,pkgb}; cp -rL "$S/." "$w/pkgb/"; cd "$w/pkgb"
# as build-package.sh: the shared text helper, for every recipe that draws text
grep -q text-outline.py "$S/PKGBUILD" && cp "$M/packaging/mesmerize-iced/text-outline.py" "$w/pkgb/"
# the list of installed packages is not visible either: an empty one, and no dependency check here (pacman does it when installing)
mkdir -p "$w/db/local"; printf '[options]\nDBPath = %s/db\n' "$w" > "$w/pacman.conf"
printf '#!/bin/bash\nexec /usr/bin/pacman --config %q "$@"\n' "$w/pacman.conf" > "$w/pacman"; chmod +x "$w/pacman"
env MESMERIZE_REPO="${MESMERIZE_REPO:-$M}" CARGO_HOME="$w/cargo" BUILDDIR="$w/build" SRCDEST="$w/src" PKGDEST="$w/out" LOGDEST="$w/out" TMPDIR="$w/tmp" PACMAN="$w/pacman" \
  makepkg --config "$conf" -f -d --noconfirm -L ${MAKEPKG_ARGS:-} > "$w/out/makepkg-console.log" 2>&1 || { tail -40 "$w/out/makepkg-console.log"; echo "makepkg failed"; exit 1; }
mkdir "$D"; cp "$w"/out/* "$D/"; cd "$D"; sha256sum ./*.pkg.tar*
