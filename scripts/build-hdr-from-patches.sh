#!/usr/bin/env bash
# Build mesmerize-cosmic-hdr from this repository alone: upstream cosmic-hdr at the recorded revisions plus the tracked
# patch series (scripts/hdr-source.sh), then makepkg in RAM inside a capped systemd scope. Nothing is installed.
#   scripts/build-hdr-from-patches.sh OUTDIR [UPSTREAM]     OUTDIR must not exist; package, logs and receipt land there
set -euo pipefail
M=$(cd "$(dirname "$0")/.." && pwd); OUT=$(realpath -m "${1:?output folder}"); test ! -e "$OUT"
w=$(mktemp -d /dev/shm/mz-hdr-build.XXXXXX); trap '"$M/scripts/step" --protect --after 1 --usual 10 "Clearing the memory it used" -- rm -rf -- "$w" || rm -rf -- "$w"' EXIT
[ "$(findmnt -T "$w" -n -o FSTYPE)" = tmpfs ] || { echo "$w is not in RAM"; exit 1; }
line=$("$M/scripts/hdr-source.sh" "$w/source" ${2:+"$2"} | sed -n 's/^  \(COSMIC_HDR_REPO=.*\) makepkg --cleanbuild$/\1/p')
[ -n "$line" ] || { echo "source reconstruction failed"; exit 1; }
mkdir -p "$w/pkgb" "$OUT"; cp "$w/source/packaging/arch-mesmerize/PKGBUILD" "$w/source/packaging/arch-mesmerize/mesmerize-cosmic-hdr.install" "$w/source/packaging/arch-mesmerize/text-outline.py" "$w/pkgb/"
unit=mz-hdr-from-patches-$$; echo "unit: $unit"; start=$(date +%s); st=0
# --nodeps: what it needs at run time may come from the same round and not be installed yet
# shellcheck disable=SC2086
"$M/scripts/step" --stages build --usual 60 --log "$OUT/makepkg-console.log" "Preparing mesmerize-cosmic-hdr" -- \
  systemd-run --user --scope --unit="$unit" -q -p MemoryHigh=44G -p MemoryMax=51G -p MemorySwapMax=16G \
  /usr/bin/env -i PATH=/usr/bin:/bin TERM=dumb LANG=C.UTF-8 HOME="$w/home" XDG_CACHE_HOME="$w/home/.cache" XDG_CONFIG_HOME="$w/home/.config" \
    XDG_DATA_HOME="$w/home/.local/share" XDG_STATE_HOME="$w/home/.local/state" TMPDIR="$w/tmp" CARGO_HOME="$w/cargo" CARGO_BUILD_JOBS="${JOBS:-$(( ($(nproc) * 3 + 3) / 4 ))}" \
    CARGO_TERM_PROGRESS_WHEN=always CARGO_TERM_PROGRESS_WIDTH=80 GIT_TERMINAL_PROMPT=0 BUILDDIR="$w/build" SRCDEST="$w/srcdest" PKGDEST="$w/pkgdest" LOGDEST="$OUT" $line \
  /usr/bin/bash -c 'mkdir -p "$HOME" "$TMPDIR" "$CARGO_HOME" "$BUILDDIR" "$SRCDEST" "$PKGDEST"; cd "$1" && makepkg --cleanbuild --log --noconfirm --nodeps' _ "$w/pkgb" || st=$?
{ echo "status $st, $(( $(date +%s) - start )) s"; echo "$line"; } > "$OUT/receipt.txt"
[ $st = 0 ] || exit 1
cp -n "$w"/pkgdest/*.pkg.tar.zst "$OUT/"; (cd "$OUT" && sha256sum ./*.pkg.tar.zst | tee -a receipt.txt)
cat "$w/build/mesmerize-cosmic-hdr/pkg/mesmerize-cosmic-hdr/usr/share/doc/cosmic-hdr/MESMERIZE-COMMITS" >> "$OUT/receipt.txt" 2>/dev/null || true
