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
  flock -n 9 || { echo "waiting for another build: $(cat "$L" 2>/dev/null | tail -1)"; flock 9; }
  echo "$n-$V-$R pid $$ since $(date +%T)" > "$L"
fi
mkdir -p /tmp/opencode "$D"
w=$(mktemp -d "/dev/shm/mz-pkg-$n.XXXXXX"); trap 'rm -rf -- "$w"' EXIT
[ "$(findmnt -T "$w" -n -o FSTYPE)" = tmpfs ]
mkdir -p "$w"/{build,src,cargo,tmp,pkgb}; find -L "$S" -maxdepth 1 -type f -exec cp {} "$w/pkgb/" \;
cd "$w/pkgb"; start=$(date +%s)
systemd-run --user --scope --unit="mz-pkg-$n-$$" -q -p MemoryHigh=30G -p MemoryMax=36G -p MemorySwapMax=12G \
  env BUILDDIR="$w/build" SRCDEST="$w/src" PKGDEST="$D" LOGDEST="$D" CARGO_HOME="$w/cargo" TMPDIR="$w/tmp" \
      CARGO_BUILD_JOBS=4 GIT_TERMINAL_PROMPT=0 ${MESMERIZE_REPO:+MESMERIZE_REPO="$MESMERIZE_REPO"} ${MESMERIZE_PAINTINGS:+MESMERIZE_PAINTINGS="$MESMERIZE_PAINTINGS"} makepkg -f --noconfirm -L > "$D/makepkg-console.log" 2>&1 \
  || { echo "makepkg failed"; tail -40 "$D/makepkg-console.log"; exit 1; }
echo "makepkg $(( $(date +%s) - start )) s"
grep -hE 'test result' "$D"/*-check.log 2>/dev/null || true
cd "$D" && sha256sum ./*.pkg.tar.zst
