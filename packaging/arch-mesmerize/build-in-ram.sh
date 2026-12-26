#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Builds mesmerize-cosmic-hdr with makepkg --cleanbuild entirely in RAM inside
# a capped systemd user scope, then runs COSMIC HDR's CPU and Mesa tests in the
# assembled tree. Only the package, the logs and a receipt leave RAM:
#   build-in-ram.sh OUTDIR        (OUTDIR must not exist)
# Not the VT tests: they need sudo and take over the displays.
set -euo pipefail
HERE=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
REPO=$(git -C "$HERE" rev-parse --show-toplevel)
OUT=${1:?usage: build-in-ram.sh OUTDIR}
[ ! -e "$OUT" ] || { echo "refusing: $OUT exists" >&2; exit 1; }
work=$(mktemp -d /dev/shm/mesmerize-cosmic-hdr-build.XXXXXX)
trap '${STEP:+"$STEP" --protect --after 1 --usual 10 "Clearing the memory it used" --} rm -rf -- "$work" || rm -rf -- "$work"' EXIT
. "$HERE/alive.sh"      # sets STEP; every phase of the build becomes a line of its own
[ "$(findmnt -T "$work" -n -o FSTYPE)" = tmpfs ] || { echo "$work is not tmpfs" >&2; exit 1; }
mkdir -p "$OUT.partial"
unit=mesmerize-cosmic-hdr-build-$$
echo "unit: $unit  work: $work"
cp "$HERE/PKGBUILD" "$HERE/mesmerize-cosmic-hdr.install" "$HERE/text-outline.py" "$work/"
mkdir -p "$work/logs"
status=0
${STEP:+"$STEP" --stages build --usual 120 --log "$OUT.partial/console.log" "Preparing the build" --} \
systemd-run --user --scope --unit="$unit" -q -p MemoryHigh=44G -p MemoryMax=51G -p MemorySwapMax=16G \
  /usr/bin/env -i PATH=/usr/bin:/bin TERM=dumb LANG=C.UTF-8 \
    HOME="$work/home" XDG_CACHE_HOME="$work/home/.cache" XDG_CONFIG_HOME="$work/home/.config" \
    XDG_DATA_HOME="$work/home/.local/share" XDG_STATE_HOME="$work/home/.local/state" \
    TMPDIR="$work/tmp" CARGO_HOME="$work/cargo" CARGO_BUILD_JOBS=4 CARGO_TERM_PROGRESS_WHEN=always CARGO_TERM_PROGRESS_WIDTH=80 GIT_TERMINAL_PROMPT=0 \
    BUILDDIR="$work/build" SRCDEST="$work/srcdest" PKGDEST="$work/pkgdest" LOGDEST="$work/logs" \
    COSMIC_HDR_REPO="file://$REPO" WORK="$work" \
  /usr/bin/bash -se <<'BUILD' || status=$?
set -euo pipefail
mkdir -p "$HOME" "$TMPDIR" "$CARGO_HOME" "$BUILDDIR" "$SRCDEST" "$PKGDEST" "$LOGDEST"
cd "$WORK"
start=$(date +%s)
makepkg --cleanbuild --log --noconfirm 2>&1 | tee "$LOGDEST/makepkg-console.log"
echo "makepkg seconds: $(( $(date +%s) - start ))" > "$LOGDEST/timing.txt"
src="$BUILDDIR/mesmerize-cosmic-hdr/src"
export PKG_CONFIG_PATH="$src/ldi-prefix/lib/pkgconfig"
export RUSTFLAGS="-L native=$src/ldi-prefix/lib"
cd "$src/cosmic-hdr"
for suite in cpu mesa; do
  t=$(date +%s); rc=0
  echo "mesmerize-step: Testing the compositor ($suite)"
  sh packaging/ci/test-hdr.sh "$suite" 2>&1 | tee "$LOGDEST/test-hdr-$suite.log" || rc=$?
  echo "test-hdr $suite exit $rc seconds $(( $(date +%s) - t ))" >> "$LOGDEST/timing.txt"
done
BUILD
cp -a "$work/logs/." "$OUT.partial/" 2>/dev/null || true
pkgs=("$work"/pkgdest/*.pkg.tar.zst)
if [ "$status" -eq 0 ] && [ "${#pkgs[@]}" -eq 1 ] && [ -f "${pkgs[0]}" ]; then
  cp -n "${pkgs[0]}" "$OUT.partial/"
  src="$work/build/mesmerize-cosmic-hdr/src/cosmic-hdr"
  pdir="$work/build/mesmerize-cosmic-hdr/pkg/mesmerize-cosmic-hdr"
  {
    echo "package: $(basename "${pkgs[0]}")"
    (cd "$OUT.partial" && sha256sum ./*.pkg.tar.zst)
    echo; echo "source commits:"; cat "$pdir/usr/share/doc/cosmic-hdr/MESMERIZE-COMMITS"
    echo; echo "makepkg RUSTFLAGS from /etc/makepkg.conf.d/rust.conf:"; grep '^RUSTFLAGS' /etc/makepkg.conf.d/rust.conf || true
    echo; echo "readelf NEEDED, cosmic-comp:"; readelf -d "$pdir/usr/lib/cosmic-hdr/cosmic-comp" | grep -E 'NEEDED|RPATH|RUNPATH'
    echo; echo "installed /usr/lib/cosmic-hdr/cosmic-comp (current package) for comparison:"; readelf -d /usr/lib/cosmic-hdr/cosmic-comp | grep -E 'libdisplay'
    echo; echo "cosmic-hdr --version:"; "$pdir/usr/bin/cosmic-hdr" --version
    echo; echo "commit embedded in compositor:"; comp=$(sed -n 's/^_comp=${COSMIC_HDR_COMP:-\([0-9a-f]*\)}$/\1/p' "$HERE/PKGBUILD"); echo "PKGBUILD _comp $comp"; grep -a -o "${comp:0:9}[0-9a-f]*" "$pdir/usr/lib/cosmic-hdr/cosmic-comp" | sort -u
    echo; echo "file list:"; pacman -Qlp "${pkgs[0]}" | awk '{print $2}' | grep -v '/$'
    echo; echo "package info:"; pacman -Qip "${pkgs[0]}"
    echo; echo "timing:"; cat "$work/logs/timing.txt"
  } > "$OUT.partial/receipt.txt" 2>&1
fi
mv "$OUT.partial" "$OUT"
# A package whose tests failed, or never ran (a full RAM disk), is kept but is not a success.
grep -E '^test-hdr' "$OUT/timing.txt" || true
if [ "$status" -eq 0 ] && [ "$(grep -cE '^test-hdr (cpu|mesa) exit 0 ' "$OUT/timing.txt")" -ne 2 ]; then
  echo "TESTS DID NOT PASS: see $OUT/test-hdr-*.log" >&2; status=1
fi
echo "out: $OUT  status: $status"
exit "$status"
