#!/bin/bash
# usage: e2e-auto-hdr.sh [compositor binary]
#
# End-to-end check of Auto HDR in the real compositor with real clients, nested and without an HDR
# display: which surfaces are expanded (fullscreen, known players and games, wp_content_type_v1, the
# per-application choices, the scope), that the settings are followed live, that an HDR surface is
# never expanded, and that the pixels are the reference's (tools/auto-hdr-e2e.py).
#
# A nested frame ends at SDR white, so the compositor is told to draw as for an HDR output whose
# peak is its SDR white (MESMERIZE_AUTO_HDR_TEST_TARGET=500:500) and the settings put the content's
# reference white at half of that: expansion then stays within what a capture holds.
#
# A compositor window opens on the desktop for about two minutes. Needs mpv and tools/shot built.
ROOT="$(dirname "$(dirname "$(readlink -f "$0")")")"
BIN="${1:-$ROOT/cosmic-comp/target/debug/cosmic-comp}"
N="$ROOT/work/nested"; A="$N/auto-hdr"
rm -rf "$A" "$N/config/cosmic/net.mesmerize.AutoHdr" "$N/state/cosmic/net.mesmerize.AutoHdr"; mkdir -p "$A"
python3 -B "$ROOT/tools/patches.py" make "$A/patches.png" || exit 1
python3 -c "from PIL import Image; Image.new('RGB', (640, 360), (230, 230, 230)).save('$A/grey.png')" || exit 1
MESMERIZE_AUTO_HDR_TEST_TARGET=500:500 NESTED_TIMEOUT="${NESTED_TIMEOUT:-300}" \
    "$ROOT/tools/nested-run.sh" "$BIN" "$ROOT/tools/auto-hdr-inner.sh" 2>&1 | tee "$A/result.txt"
rc=${PIPESTATUS[0]}
grep -a -c 'MESMERIZE_AUTO_HDR_TEST_TARGET' "$N/comp.log" | sed 's/^/test target announced in the compositor log: /' | tee -a "$A/result.txt"
grep -a 'panicked' "$N/comp.log" | cut -c1-300 | head -n 5 | tee -a "$A/result.txt"
[ "$rc" = 0 ] && echo PASS || echo FAIL
exit "$rc"
