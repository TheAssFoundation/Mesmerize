#!/bin/bash
# run.sh COSMIC-SETTINGS COSMIC-COMP NAME W H SCALE STEPS OUT [KIND] : the Games page of Settings in a desktop nobody sees, with a stand-in for
# Mesmer Mode. In the sandbox: private_net. STEPS: see nested-settings-test.sh. Pictures and what was saved in OUT/NAME.
H=$(dirname "$(readlink -f "$0")"); M=$(readlink -f "$H/../../../.."); O=$8/$3; rm -rf "$O"; mkdir -p "$8"
export HERE=$H BIN=$(readlink -f "$1") PW=$4 PH=$5 SC=$6 KIND=${9:-} OUT_W=$4 OUT_H=$5 COSMIC_BACKEND=x11 COSMIC_X11_SIZE=$4x$5 PAGE=- XRESIZE=$M/dist-local/tools/xresize \
  EIKEYS=$M/dist-local/alttab32/eikeys-hold FONTCONFIG_FILE=$M/dist-local/tools/fonts/fonts.conf HEADLESS=$M/auto-fsr/tests/headless-hertz.sh
# what was chosen is read from the private home before it is gone
cat "$7" > "$8/$3.steps"; export SEED="(while :; do for s in Display AutoFsr; do cp -r \"\$C/net.mesmerize.\$s\" \"\$OUT/\" 2>/dev/null || true; done; sleep .5; done) & ${MORE_SEED:-}"
bash "$M/upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh" "$2" "$H/client.sh" "$M/dist-local/tools/shot" "$M/dist-local/tray/eip" "$8/$3.steps" "$O" > "$8/$3.txt" 2>&1 || tail -5 "$8/$3.txt"
grep -a "panicked" "$O"/*.log | head -3
for f in "$O"/*.ppm; do ffmpeg -nostdin -v error -y -i "$f" "${f%.ppm}.png" && rm "$f"; done; cat "$O/told" 2>/dev/null; find "$O"/net.mesmerize.* -type f 2>/dev/null | while read -r f; do echo "${f#"$O"/}: $(tr -d '\n' < "$f")"; done
