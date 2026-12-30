#!/bin/bash
# FOCUS29: mesmerize-cosmic-hdr mz44-1 = the installed mz43-1 with the Focus navigation removal.
# Everything in the package stays as it was, except the two binaries that carry the change:
# usr/lib/cosmic-hdr/cosmic-comp and usr/lib/cosmic-hdr/cosmic-settings, and the commit list.
#   repack.sh HDR_PACKAGE_MZ43 COSMIC_COMP_BINARY COSMIC_SETTINGS_BINARY OUT_DIR
# Run in RAM (ram_scope build). OUT_DIR must not exist. Sources and patches: packaging/mesmerize-cosmic-hdr/wip/no-focus-nav.
set -euo pipefail
hdr=$(readlink -f "$1"); comp=$(readlink -f "$2"); settings=$(readlink -f "$3"); out=$4
[ ! -e "$out" ] || { echo "refusing: $out exists" >&2; exit 1; }
mkdir -p "$out"; out=$(readlink -f "$out")
w=$(mktemp -d /dev/shm/mz-focus29.XXXXXX); trap 'rm -rf -- "$w"' EXIT
mkdir "$w/old"; bsdtar -xf "$hdr" -C "$w/old"
field() { sed -n "s/^$1 = //p" "$w/old/.PKGINFO"; }
ver=$(field pkgver); ver=${ver%-*}; newver=${ver%.mz43}.mz44
test "$ver" = "1.12.0+hdr1.mz43"
export W=$w COMP=$comp SETTINGS=$settings
{
  echo "pkgname=mesmerize-cosmic-hdr"; echo "pkgver=$newver"; echo "pkgrel=1"; echo "arch=(x86_64)"
  echo "pkgdesc='Mesmerize: COSMIC desktop with native HDR (cosmic-hdr development build), as a login entry beside stock COSMIC'"
  echo "url='$(field url)'"; echo "license=('GPL-3.0-only')"; echo "options=(!strip !debug)"
  for f in depend:depends optdepend:optdepends; do
    printf '%s=(\n' "${f#*:}"; field "${f%:*}" | while IFS= read -r l; do printf '  %q\n' "$l"; done; echo ")"
  done
  echo "provides=('cosmic-hdr=$newver')"; echo "conflicts=(cosmic-hdr)"
  [ ! -f "$w/old/.INSTALL" ] || { cp "$w/old/.INSTALL" "$w/hdr.install"; echo "install=hdr.install"; }
  cat <<'P'
package() {
  cp -a --no-preserve=ownership "$W/old/usr" "$pkgdir/"
  install -m0755 "$COMP" "$pkgdir/usr/lib/cosmic-hdr/cosmic-comp"
  install -m0755 "$SETTINGS" "$pkgdir/usr/lib/cosmic-hdr/cosmic-settings"
  doc="$pkgdir/usr/share/doc/cosmic-hdr/MESMERIZE-COMMITS"
  sed -i "s/^Mesmerize build of COSMIC HDR .*/Mesmerize build of COSMIC HDR 1.12.0+hdr1.mz44/" "$doc"
  sed -i "s/^cosmic-comp .*/cosmic-comp     95c96fe9e0a64150129e32cdf6a25708e5100236 + wip\/no-focus-nav (FOCUS29)/" "$doc"
  sed -i "s/^cosmic-settings .*/cosmic-settings aa617c3fd855cd15b0e3e52066e08c0993a1dc93 + wip\/no-focus-nav (FOCUS29)/" "$doc"
}
P
} > "$w/PKGBUILD"
cp "$w/PKGBUILD" "$w/PKGBUILD.keep"
(cd "$w" && PKGDEST="$out" makepkg -f --nodeps --noconfirm > "$out/repack.log" 2>&1) || { tail "$out/repack.log"; exit 1; }
mkdir "$w/new"; bsdtar -xf "$out"/*.pkg.tar.zst -C "$w/new"
echo "changed files:"; diff -rq "$w/old/usr" "$w/new/usr" || true
(cd "$out" && sha256sum ./*.pkg.tar.zst | tee receipt.sha256)
