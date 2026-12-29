#!/bin/bash
# nested.sh COMPOSITOR UPSCALER FSR_LIBRARY CLIENT_DIR OUT_DIR SCRIPT: SCRIPT runs inside an invisible desktop of its own (4K unless
# OUT_W, OUT_H), with $CL (the test client), $OUT, set KEY VALUE (Auto FSR settings), shot NAME, status. Nothing of the
# real session is touched. HERTZ=144: the screen shows that many pictures a second (a compositor from mz41 on), 60 without.
M=$(cd "$(dirname "$(readlink -f "$0")")/../.." && pwd); T=$M/dist-local/tools
[ -z "${HERTZ:-}" ] || export HERTZ COSMIC_X11_REFRESH=$HERTZ HEADLESS=$M/auto-fsr/tests/headless-hertz.sh OUT_W=${OUT_W:-3840} OUT_H=${OUT_H:-2160}
export CL=$(readlink -f "$4")/lowres-client USERSCRIPT=$(readlink -f "$6") MESMERIZE_UPSCALER=$(readlink -f "$2") MESMERIZE_FSR_LIBRARY=$(readlink -f "$3")
O=$5; rm -rf -- "$O"; D=$(mktemp -d /dev/shm/auto-fsr-test.XXXX); trap 'rm -rf -- "$D"' EXIT
cat > "$D/client.sh" <<'I'
#!/bin/bash
F=$C/net.mesmerize.AutoFsr/v1; mkdir -p "$F"
set_() { echo "$2" > "$F/.t"; mv "$F/.t" "$F/$1"; }
shot() { "$SHOT" "$OUT/$1.ppm" >> "$OUT/shots.log" 2>&1; }
status() { cat "$XDG_STATE_HOME/cosmic/net.mesmerize.AutoFsr/v1/status" 2>/dev/null || echo none; echo; }
upscalers() { pgrep -c -P "$(sed -n 's/^compositor pid \([0-9]*\).*/\1/p' "$OUT/run.txt")" -f mesmerize-upscaler; }
. "$USERSCRIPT" > "$OUT/script.log" 2>&1; touch "$OUT/done"; sleep infinity & wait
I
chmod +x "$D/client.sh"; echo "sleep ${SECONDS_:-20}" > "$D/steps"
COSMIC_X11_SIZE=${OUT_W:-3840}x${OUT_H:-2160} COMP_RUST_LOG=${COMP_RUST_LOG:-warn,cosmic_comp::backend::render::auto_fsr=debug} OUT_W=${OUT_W:-3840} OUT_H=${OUT_H:-2160} PAGE=- XDISPLAY_NUM=${XDISPLAY_NUM:-71} XRESIZE=$T/xresize NESTED_HOST=headless \
 "$M/scripts/step" --usual $((${SECONDS_:-20} + 20)) "Running $(basename "$6") on an invisible desktop" -- bash "$M/upstream/cosmic-hdr/packaging/arch-mesmerize/nested-settings-test.sh" "$1" "$D/client.sh" "$T/shot" "$T/eipointer" "$D/steps" "$O"
cat "$O/script.log"; [ -e "$O/done" ] || echo "SCRIPT DID NOT FINISH"; grep -a auto_fsr "$O/comp.log"; echo "panics: $(grep -ac panicked "$O/comp.log")"
