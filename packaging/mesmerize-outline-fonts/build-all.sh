#!/bin/bash
# build-all.sh OUTDIR : every family and weight. PYTHON picks the interpreter (needs fonttools and skia-pathops).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$1; mkdir -p "$out"
sans=${SANS_DIR:-/usr/share/fonts/TTF}; mono=${MONO_DIR:-/usr/share/fonts/noto}
make() { "${PYTHON:-python3}" "$here/build.py" "$1" "$out/${2// /}-$3.ttf" "$2" "$4"; }
for tone in dark light; do
  [ $tone = dark ] && o="Outline" || o="White Outline"
  for s in Light Regular SemiBold Bold ExtraBold LightItalic Italic SemiBoldItalic BoldItalic ExtraBoldItalic; do
    make "$sans/OpenSans-$s.ttf" "Mesmerize Sans $o" $s $tone; done
  for s in Regular Bold; do make "$mono/NotoSansMono-$s.ttf" "Mesmerize Mono $o" $s $tone; done
done
