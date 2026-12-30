#!/bin/bash
# Runs inside the build container (see build.sh): one recipe of packaging/ through makepkg, as on Arch, with the
# foreign system's own compiler and libraries. in-container.sh NAME [NAME=value ...]
set -euo pipefail
n=$1; shift
export HOME=/work/home CARGO_HOME=/work/cargo GIT_TERMINAL_PROMPT=0 CARGO_NET_GIT_FETCH_WITH_CLI=true
mkdir -p "$HOME" /work/{src,build,recipes} /out/{pkgs,logs}
git config --global --get-all safe.directory > /dev/null 2>&1 || git config --global --add safe.directory '*'
git config --global advice.detachedHead false; git config --global protocol.file.allow always
case $n in stock/*) from=/repo/packaging/release/foreign/$n ;; *) from=/repo/packaging/$n ;; esac
rm -rf "/work/recipes/$n" "/work/build"/*; mkdir -p "/work/recipes/$(dirname "$n")"; cp -rL "$from" "/work/recipes/$n"; cd "/work/recipes/$n"
# Arch's helper for meson, for recipes that call it
mkdir -p /work/bin; printf '#!/bin/sh\nexec meson setup --prefix=/usr --libexecdir=lib --sbindir=bin --buildtype=plain --wrap-mode=nodownload "$@"\n' > /work/bin/arch-meson
chmod +x /work/bin/arch-meson; export PATH=/work/bin:$PATH
# Arch moved its stock compositor to libdisplay-info 0.4 with a patch; a system that still has 0.3 builds it as upstream wrote it
[ "$n" != stock/cosmic-comp ] || pkg-config --atleast-version=0.4 libdisplay-info || sed -i '/patch -Np1 -i .*switch_to_libdisplay-info/d' PKGBUILD
[ -f PKGBUILD ] || { echo "no PKGBUILD in $from" >&2; exit 2; }
grep -q text-outline.py PKGBUILD && cp /repo/packaging/mesmerize-iced/text-outline.py .
# the HDR recipe's install file lives beside its upstream copy
[ "$n" != mesmerize-cosmic-hdr ] || cp /repo/upstream/cosmic-hdr/packaging/arch-mesmerize/mesmerize-cosmic-hdr.install .
for kv; do
  case $kv in
    PKGVER=*) sed -i "s/^pkgver=.*/pkgver=${kv#*=}/" PKGBUILD ;;
    PKGREL=*) sed -i "s/^pkgrel=.*/pkgrel=${kv#*=}/" PKGBUILD ;;
    *) export "$kv" ;;
  esac
done
# makepkg's settings as on the Arch build (plain x86-64, no debug package), whatever this system's own file says
sed -e 's/^OPTIONS=.*/OPTIONS=(strip docs !libtool !staticlibs emptydirs zipman purge !debug !lto)/' /repo/dist-local/tools/makepkg/makepkg.conf > /work/makepkg.conf
echo 'RUSTFLAGS="-C force-frame-pointers=yes"' >> /work/makepkg.conf
echo "MAKEFLAGS=-j${JOBS:-12}" >> /work/makepkg.conf
export CARGO_BUILD_JOBS=${JOBS:-12} BUILDDIR=/work/build SRCDEST=/work/src PKGDEST=/work/pkgdest LOGDEST=/out/logs
rm -rf /work/pkgdest; mkdir -p /work/pkgdest
makepkg --config /work/makepkg.conf -f -d --nocheck --noconfirm
cp /work/pkgdest/*.pkg.tar.zst /out/pkgs/; rm -rf /work/build/* /work/pkgdest
