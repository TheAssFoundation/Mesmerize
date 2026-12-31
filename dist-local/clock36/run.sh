#!/bin/bash
# run.sh CLOCK OUTDIR : the glass clock (mesmer-login clock, the given build) on a private nested compositor, moved and
# resized by rewriting the layout file the Mesmer Widgets program writes (mesmerize/widgets.json, clock-1).
# Env: W H (physical output size), SCALE (output scale, 1 or 2; set through cosmic-randr).
# Steps: A where the layout puts it (12 hours, seconds, date, Tokyo, city), B moved to the bottom right and smaller,
# C larger, D the clock taken off the layout (nothing drawn), E no layout file at all (the old top-middle clock).
# Each step: a screenshot of the nested output (physical pixels). Positions are logical px.
# Private HOME, XDG dirs and runtime dir; an invisible host compositor (cage, headless) and Xwayland as in login-scene.
set -u
CLOCK=$(readlink -f "$1"); OUT=$2
D=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); M=$(readlink -f "$D/../..")
W=${W:-1280}; H=${H:-720}; SCALE=${SCALE:-1}; XN=${XN:-187}
mkdir -p "$OUT"; OUT=$(readlink -f "$OUT")
S=$(mktemp -d /dev/shm/mz-clock36.XXXXXX); pids=()
cleanup(){ for p in "${pids[@]}"; do kill "$p" 2>/dev/null; done; [ -s "$S/host.pid" ] && kill "$(cat "$S/host.pid")" 2>/dev/null; sleep 0.5; rm -rf -- "$S"; }
trap cleanup EXIT
mkdir -m700 "$S/run" "$S/hostrun"; mkdir -p "$S/home/.config/mesmerize" "$S/home/.local/state" "$S/home/.cache" "$S/home/.local/share"
XDG_RUNTIME_DIR=$S/hostrun "$M/dist-local/tools/headless/run.sh" "$S/host" > "$OUT/host.log" 2>&1 & pids+=($!)
for _ in {1..60}; do [ -s "$S/host" ] && break; sleep 0.1; done
HOSTWL=$(cat "$S/host")
XDG_RUNTIME_DIR=$S/hostrun WAYLAND_DISPLAY=$HOSTWL Xwayland ":$XN" -geometry "${W}x$H" -noreset > "$OUT/xwayland.log" 2>&1 & pids+=($!)
for _ in {1..60}; do [ -S "/tmp/.X11-unix/X$XN" ] && break; sleep 0.1; done
export HOME=$S/home XDG_CONFIG_HOME=$S/home/.config XDG_DATA_HOME=$S/home/.local/share XDG_STATE_HOME=$S/home/.local/state XDG_CACHE_HOME=$S/home/.cache XDG_RUNTIME_DIR=$S/run
unset WAYLAND_DISPLAY DISPLAY DBUS_SESSION_BUS_ADDRESS
LAYOUT=$HOME/.config/mesmerize/widgets.json
# A: as the layout puts it, with every setting on
cat > "$LAYOUT" <<'EOF'
{"version": 1, "widgets": [
 {"id": "clock-1", "kind": "clock", "screen": 0, "display": "", "anchor": "top left", "x": 200, "y": 120, "w": 440, "h": 150,
  "settings": {"hours": "12", "seconds": true, "date": true, "zone": "Asia/Tokyo", "city": true}, "text": 1.0}]}
EOF
env DISPLAY=:$XN COSMIC_BACKEND=x11 COSMIC_X11_SIZE=${W}x$H RUST_LOG=info /usr/lib/cosmic-hdr/cosmic-comp > "$OUT/comp.log" 2>&1 & pids+=($!)
for i in {1..100}; do s=$(ls "$XDG_RUNTIME_DIR" | grep -m1 -E "^wayland-[0-9]$"); [ -n "$s" ] && break; sleep 0.05; done
[ -n "${s:-}" ] || { echo "no compositor socket" >&2; exit 1; }
export WAYLAND_DISPLAY=$s
if [ "$SCALE" != 1 ]; then
    o=$(cosmic-randr list --kdl | sed -n 's/^output "\([^"]*\)".*/\1/p' | head -1)
    cosmic-randr mode "$o" "$W" "$H" --scale "$SCALE" > "$OUT/randr.log" 2>&1; echo "randr $o scale $SCALE: $?"
    sleep 2
fi
(unset WAYLAND_DISPLAY; exec "$CLOCK" clock > "$OUT/clock.log" 2>&1) & pids+=($!)
shot(){ ffmpeg -v error -y -f x11grab -video_size ${W}x$H -i :$XN -frames:v 1 "$OUT/$1.png"; echo "shot $1: $(stat -c %s "$OUT/$1.png") bytes"; }
sleep 8; shot A
cat > "$LAYOUT" <<'EOF'
{"version": 1, "widgets": [
 {"id": "clock-1", "kind": "clock", "screen": 0, "display": "", "anchor": "bottom right", "x": 60, "y": 80, "w": 300, "h": 100,
  "settings": {"hours": "24"}, "text": 1.0}]}
EOF
sleep 4; shot B
cat > "$LAYOUT" <<'EOF'
{"version": 1, "widgets": [
 {"id": "clock-1", "kind": "clock", "screen": 0, "display": "", "anchor": "top left", "x": 60, "y": 260, "w": 760, "h": 240,
  "settings": {"hours": "24", "seconds": true, "date": true}, "text": 1.0}]}
EOF
sleep 4; shot C
echo '{"version": 1, "widgets": []}' > "$LAYOUT"
sleep 4; shot D
rm -f "$LAYOUT"
sleep 4; shot E
echo "clock log:"; tail -5 "$OUT/clock.log"
echo "compositor log:"; tail -3 "$OUT/comp.log"
