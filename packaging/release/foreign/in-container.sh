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
# RECIPE_FROM (a folder of the repository): the recipe as it was for a release that is already out, when packaging/ has moved on
[ -z "${RECIPE_FROM:-}" ] || from=/repo/$RECIPE_FROM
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
# Auto FSR needs VK_EXT_cooperative_matrix_maintenance1 in the Vulkan headers. A system whose own headers are older gets
# Khronos' headers of the version the Arch build used (headers only, pinned and checked; the system's loader is used as it is)
if [ "$n" = mesmerize-auto-fsr ] && ! grep -qs VK_EXT_cooperative_matrix_maintenance1 /usr/include/vulkan/vulkan_core.h; then
  vh=/work/src/vulkan-headers-1.4.370.0
  [ -d "$vh" ] || git clone -q --depth 1 --single-branch --branch vulkan-sdk-1.4.370.0 https://github.com/KhronosGroup/Vulkan-Headers "$vh"
  test "$(git -C "$vh" rev-parse HEAD)" = ca4ece43971296ea761ab4d80425b2bdc142db71
  echo "CXXFLAGS=\"\$CXXFLAGS -isystem $vh/include\"" >> /work/makepkg.conf
  echo "system Vulkan headers lack VK_EXT_cooperative_matrix_maintenance1: using Khronos Vulkan-Headers 1.4.370.0 for this build"
fi
rm -rf /work/pkgdest; mkdir -p /work/pkgdest
makepkg --config /work/makepkg.conf -f -d --nocheck --noconfirm
cp /work/pkgdest/*.pkg.tar.zst /out/pkgs/; rm -rf /work/build/* /work/pkgdest
