#!/bin/bash
# Put the settings application of a mesmerize-settings build into an existing mesmerize-cosmic-hdr package without
# rebuilding the compositor: repack-hdr.sh HDR_PACKAGE SETTINGS_PACKAGE HDR_APPLET PKGREL SETTINGS_COMMIT OUT_DIR
# Everything else in the package stays byte-identical (checked).
set -euo pipefail
[ -n "${MESMERIZE_ALIVE:-}" ] || [ ! -x "${0%/*}/../../scripts/step" ] || MESMERIZE_ALIVE=1 exec "${0%/*}/../../scripts/step" --verbose "Repacking the HDR package" -- bash "$0" "$@"
hdr=$(readlink -f "$1") settings=$(readlink -f "$2") applet=$(readlink -f "$3") rel=$4 commit=$5 out=$6
[ ! -e "$out" ] || { echo "refusing: $out exists" >&2; exit 1; }
mkdir -p "$out"; out=$(readlink -f "$out")
w=$(mktemp -d /dev/shm/mz-repack.XXXXXX); trap 'rm -rf -- "$w"' EXIT
mkdir "$w/old" "$w/set"
bsdtar -xf "$hdr" -C "$w/old"; bsdtar -xf "$settings" -C "$w/set" usr/bin/cosmic-settings
field() { sed -n "s/^$1 = //p" "$w/old/.PKGINFO"; }
ver=$(field pkgver); ver=${ver%-*}
export W=$w APPLET=$applet COMMIT=$commit
{
  echo "pkgname=mesmerize-cosmic-hdr"; echo "pkgver=$ver"; echo "pkgrel=$rel"; echo "arch=(x86_64)"
  echo "pkgdesc='Mesmerize: the HDR compositor and settings (from cosmic-hdr by FisiFla and COSMIC by System76)'"
  echo "url='$(field url)'"; echo "license=('GPL-3.0-only')"; echo "options=(!strip !debug)"
  for f in depend:depends optdepend:optdepends; do
    printf '%s=(\n' "${f#*:}"; field "${f%:*}" | while IFS= read -r l; do printf '  %q\n' "$l"; done; echo ")"
  done
  echo "provides=('cosmic-hdr=$ver')"; echo "conflicts=(cosmic-hdr)"
  [ ! -f "$w/old/.INSTALL" ] || { cp "$w/old/.INSTALL" "$w/hdr.install"; echo "install=hdr.install"; }
  cat <<'P'
package() {
  cp -a "$W/old/usr" "$pkgdir/"
  install -m0755 "$W/set/usr/bin/cosmic-settings" "$pkgdir/usr/lib/cosmic-hdr/cosmic-settings"
  install -m0755 "$APPLET" "$pkgdir/usr/bin/cosmic-hdr-applet"
  sed -i 's/^Keywords=COSMIC;/Keywords=Mesmerize;/' "$pkgdir/usr/share/applications/cosmic-hdr-applet.desktop"
  sed -i "s/^cosmic-settings .*/cosmic-settings $COMMIT/" "$pkgdir/usr/share/doc/cosmic-hdr/MESMERIZE-COMMITS"
}
P
} > "$w/PKGBUILD"
(cd "$w" && PKGDEST="$out" makepkg -f --nodeps --noconfirm > "$out/repack.log" 2>&1) || { tail "$out/repack.log"; exit 1; }
mkdir "$w/new"; bsdtar -xf "$out"/*.pkg.tar.zst -C "$w/new"
echo "changed files:"; diff -rq "$w/old/usr" "$w/new/usr" || true
