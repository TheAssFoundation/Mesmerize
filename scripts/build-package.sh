#!/bin/bash
# Build one of packaging/<name> with makepkg in RAM inside a capped systemd scope (tests included).
# Usage: scripts/build-package.sh mesmerize-cosmic-files
# Output: dist-local/<name>-<pkgver>-<pkgrel>/ (package + logs); never overwrites. Nothing else is left behind.
set -euo pipefail
unset CARGO_TARGET_DIR
n=${1:?package folder under packaging/}; M=$(cd "$(dirname "$0")/.." && pwd); S=$M/packaging/$n
V=$(sed -n 's/^pkgver=//p' "$S/PKGBUILD"); R=$(sed -n 's/^pkgrel=//p' "$S/PKGBUILD"); D=$M/dist-local/$n-$V-$R
test ! -e "$D"
# One package build at a time on this machine: builds through this script wait for each other (the lock is let go by
# the kernel when the script ends, however it ends). MESMERIZE_BUILD_LOCK=0 skips it. Who holds it: cat the file.
L=${XDG_RUNTIME_DIR:-/tmp}/mesmerize-build.lock
if [ "${MESMERIZE_BUILD_LOCK:-1}" != 0 ]; then
  exec 9>>"$L"
  flock -n 9 || "$M/scripts/step" --usual 1800 "Waiting for another build to finish" -- flock 9
  echo "$n-$V-$R pid $$ since $(date +%T)" > "$L"
fi
mkdir -p /tmp/opencode "$D"
# RAM: /dev/shm or /tmp, whichever has more room (each lets one user fill only part of it, and other builds use them too)
ram=/dev/shm; [ "$(df --output=avail /tmp/opencode | tail -1)" -le "$(df --output=avail /dev/shm | tail -1)" ] || ram=/tmp/opencode
w=$(mktemp -d "$ram/mz-pkg-$n.XXXXXX"); trap '"$M/scripts/step" --protect --after 1 --usual 10 "Clearing the memory it used" -- rm -rf -- "$w" || rm -rf -- "$w"' EXIT
[ "$(findmnt -T "$w" -n -o FSTYPE | tail -1)" = tmpfs ] || { echo "$w is not in RAM"; exit 1; }
mkdir -p "$w"/{build,src,cargo,tmp,pkgb}; cp -rL "$S/." "$w/pkgb/"
grep -q text-outline.py "$S/PKGBUILD" && cp "$M/packaging/mesmerize-iced/text-outline.py" "$w/pkgb/" # shared by every recipe that draws text
cd "$w/pkgb"; start=$(date +%s)
"$M/scripts/step" --stages build --usual 30 --log "$D/makepkg-console.log" "Preparing $n" -- \
  systemd-run --user --scope --unit="mz-pkg-$n-$$" -q -p MemoryHigh=30G -p MemoryMax=36G -p MemorySwapMax=12G \
  env BUILDDIR="$w/build" SRCDEST="$w/src" PKGDEST="$D" LOGDEST="$D" CARGO_HOME="$w/cargo" TMPDIR="$w/tmp" \
      CARGO_BUILD_JOBS="${JOBS:-$(( ($(nproc) * 3 + 3) / 4 ))}" CARGO_TERM_PROGRESS_WHEN=always CARGO_TERM_PROGRESS_WIDTH=80 GIT_TERMINAL_PROMPT=0 ${MESMERIZE_REPO:+MESMERIZE_REPO="$MESMERIZE_REPO"} ${MESMERIZE_PAINTINGS:+MESMERIZE_PAINTINGS="$MESMERIZE_PAINTINGS"} makepkg -f --noconfirm -L \
  || { echo "makepkg failed"; exit 1; }
echo "makepkg $(( $(date +%s) - start )) s"
grep -hE 'test result' "$D"/*-check.log 2>/dev/null || true
cd "$D" && sha256sum ./*.pkg.tar*
