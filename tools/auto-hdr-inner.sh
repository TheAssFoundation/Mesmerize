#!/bin/bash
# The client side of e2e-auto-hdr.sh: runs inside nested-run.sh.
ROOT="$(dirname "$(dirname "$(readlink -f "$0")")")"
N="$ROOT/work/nested"; A="$N/auto-hdr"
STORE="$N/config/cosmic/net.mesmerize.AutoHdr/v1"
SHOT="$ROOT/tools/shot/target/release/shot"; [ -x "$SHOT" ] || SHOT="$ROOT/tools/shot/target/debug/shot"
CHECK="python3 -B $ROOT/tools/auto-hdr-e2e.py"
fails=0
set_key() { mkdir -p "$STORE"; printf '%s\n' "$2" > "$STORE/$1"; }
defaults() { rm -rf "$STORE"; set_key reference_nits 250; set_key peak_nits 500; set_key intensity 100; set_key enabled "${1:-true}"; }
MPV=""
show() { # show <mpv arguments...>: untagged SDR unless the arguments say otherwise
    mpv --no-config --no-audio --no-osc --osd-level=0 --no-input-default-bindings \
        --image-display-duration=inf --vo=gpu-next "$@" > "$A/mpv.log" 2>&1 &
    MPV=$!; sleep "${MPV_SETTLE:-4}"
}
hide() { kill $MPV 2>/dev/null; wait $MPV 2>/dev/null; sleep 0.5; }
shot() { "$SHOT" "$A/$1.ppm" > /dev/null || { echo "FAIL $1: no capture"; fails=$((fails + 1)); return 1; }; }
expect() { # expect <label> <check arguments...>
    label="$1"; shift
    if out=$($CHECK "$@" 2>&1); then echo "PASS $label: $(echo "$out" | tail -n1)"; else echo "FAIL $label: $out"; fails=$((fails + 1)); fi
}
SDR="--target-colorspace-hint=no"
GREY=230

echo "== 1. switched off: an SDR player, fullscreen, is the SDR picture"
defaults false
show $SDR --fullscreen --no-keepaspect "$A/patches.png"; shot off; hide
expect "Auto HDR off" pattern "$A/off.ppm" plain

echo "== 2. games and media: a fullscreen player is expanded, to the reference's numbers"
defaults
show $SDR --fullscreen --no-keepaspect "$A/patches.png"; shot on; hide
expect "fullscreen player" pattern "$A/on.ppm" expanded

echo "== 3. live: the switch, then the per-application choice, without restarting anything"
defaults false
show $SDR --fullscreen --no-keepaspect "$A/patches.png"; shot live0
set_key enabled true; sleep 1.5; shot live1
set_key apps '{"mpv":false}'; sleep 1.5; shot live2
set_key apps '{}'; set_key intensity 0; sleep 1.5; shot live3
hide
expect "before the switch" pattern "$A/live0.ppm" plain
expect "switched on while shown" pattern "$A/live1.ppm" expanded
expect "this application set to Never" pattern "$A/live2.ppm" plain
expect "intensity 0" pattern "$A/live3.ppm" plain

echo "== 4. native HDR (PQ, BT.2020 image description) is never expanded"
defaults false
show --fullscreen --no-keepaspect --target-colorspace-hint=yes --target-trc=pq --target-prim=bt.2020 "$A/patches.png"; shot hdr-off
set_key enabled true; sleep 1.5; shot hdr-on; hide
grep -a -q 'set_tf_named(11)' "$A/mpv.trace" 2>/dev/null || true
expect "HDR surface, Auto HDR off against on" same "$A/hdr-off.ppm" "$A/hdr-on.ppm"

echo "== 5. windows that are not fullscreen"
defaults
show $SDR --wayland-app-id=org.example.Editor --wayland-content-type=none "$A/grey.png"; shot win-editor; hide
expect "an ordinary application's window" grey "$A/win-editor.ppm" $GREY plain
show $SDR --wayland-app-id=org.example.Editor --wayland-content-type=video "$A/grey.png"; shot win-video; hide
expect "a window that says it shows video (wp_content_type_v1)" grey "$A/win-video.ppm" $GREY expanded
show $SDR --wayland-app-id=org.example.Editor --wayland-content-type=game "$A/grey.png"; shot win-game; hide
expect "a window that says it shows a game" grey "$A/win-game.ppm" $GREY expanded
show $SDR --wayland-content-type=none "$A/grey.png"; shot win-mpv; hide
expect "a known player (app id mpv)" grey "$A/win-mpv.ppm" $GREY expanded
show $SDR --wayland-app-id=steam_app_1234 --wayland-content-type=none "$A/grey.png"; shot win-steam; hide
expect "a Steam game (app id steam_app_*)" grey "$A/win-steam.ppm" $GREY expanded
set_key apps '{"org.example.editor":true}'
show $SDR --wayland-app-id=org.example.Editor --wayland-content-type=none "$A/grey.png"; shot win-always; hide
expect "an application set to Always" grey "$A/win-always.ppm" $GREY expanded
set_key apps '{}'; set_key scope '"all"'
show $SDR --wayland-app-id=org.example.Editor --wayland-content-type=none "$A/grey.png"; shot win-all; hide
expect "scope: all SDR surfaces" grey "$A/win-all.ppm" $GREY expanded
set_key apps '{"org.example.editor":false}'
show $SDR --wayland-app-id=org.example.Editor --wayland-content-type=none "$A/grey.png"; shot win-all-never; hide
expect "scope all, this application set to Never" grey "$A/win-all-never.ppm" $GREY plain

echo "== the compositor's list of windows, for Settings"
cat "$N/state/cosmic/net.mesmerize.AutoHdr/v1/windows" 2>/dev/null || echo "(no list written)"
echo
echo "auto-hdr e2e: $fails failed"
exit $((fails > 0))
