#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Live cursor theme change in a private, invisible nested stack, so the live
# session, its displays, the real mouse and the user's settings are not touched:
#   kwin_wayland --virtual (private XDG_RUNTIME_DIR and D-Bus)
#     -> rootful Xwayland :N  -> cosmic-comp (COSMIC_BACKEND=x11, private
#        XDG_CONFIG/STATE/CACHE, no-op systemctl as in tools/nested-run.sh)
# The pointer is moved by EIPOINTER: a libei client that takes a bus name
# cosmic-comp allows on the compositor's own private D-Bus and asks it for an
# EI socket (com.system76.CosmicComp.Ei), because a nested compositor only
# gets pointer events from the real mouse otherwise.
#   nested-cursor-test.sh COSMIC_COMP SHOT EIPOINTER OUTDIR
# SHOT: tools/shot (cargo build there). EIPOINTER: eipointer.c here, built with
#   gcc -O2 -o eipointer eipointer.c $(pkg-config --cflags --libs libei-1.0 libsystemd)
# Needs kwin_wayland, Xwayland and a client (CLIENT, e.g. a zenity dialog).
# Starts with cursor_theme Some("$FROM_THEME") (and XCURSOR_THEME the same),
# then writes Some("$TO_THEME") to the Dark theme's cursor_theme key the way
# cosmic-settings does, and captures the output with the cursor
# (ext-image-copy-capture paint_cursors) before, during and after.
set -euo pipefail
ALIVE='Running the pointer test'; . "$(dirname "$(readlink -f "$0")")/alive.sh"
COMP=$(readlink -f "$1"); SHOT=$(readlink -f "$2"); EIPTR=$(readlink -f "$3"); OUT=$4
AFTER_FRAMES=${AFTER_FRAMES:-12}; CLIENT=${CLIENT:-}; PTR_X=${PTR_X:-640}; PTR_Y=${PTR_Y:-400}
FROM=${FROM_THEME:-Adwaita}; TO=${TO_THEME:-capitaine-cursors-light}; XN=${XDISPLAY_NUM:-87}
[ ! -e "$OUT" ] || { echo "refusing: $OUT exists" >&2; exit 1; }
[ ! -e "/tmp/.X11-unix/X$XN" ] || { echo "refusing: X display :$XN in use" >&2; exit 1; }
mkdir -p "$OUT/frames"
S=$(mktemp -d /dev/shm/mz-nested.XXXXXX)
trap 'rm -rf -- "$S"' EXIT
mkdir -m700 "$S/run"; mkdir -p "$S/bin" "$S/config" "$S/state" "$S/cache" "$S/home"
# A private HOME for the compositor (and no XDG_DATA_HOME, as in a normal
# session), so the user's own ~/.local/share/icons/default is not used.
# USER_DEFAULT_INHERITS (default breeze_cursors, an SVG cursor theme) puts a
# user `default` theme there that leads to SVG cursors, as Mesmerize Desk's
# default -> MineralKiteMesh -> breeze_cursors does; empty: no user default.
# (xcursor 0.3.11 searches $XDG_DATA_HOME itself, without /icons, when it is set.)
UDI=${USER_DEFAULT_INHERITS-breeze_cursors}
if [ -n "$UDI" ]; then
  mkdir -p "$S/home/.local/share/icons/default"
  printf '[Icon Theme]\nName=Default\nInherits=%s\n' "$UDI" > "$S/home/.local/share/icons/default/index.theme"
fi
printf '#!/bin/sh\nexit 0\n' > "$S/bin/systemctl"; chmod +x "$S/bin/systemctl"
C=$S/config/cosmic
# all three folders the compositor watches must exist, as on a real system:
# watch_theme() gives up on the first one it cannot watch
# The theme is config version 2 in current libcosmic and 1 in COSMIC 1.12:
# write both, the same for every compositor under test.
for v in v1 v2; do
  mkdir -p "$C/com.system76.CosmicTheme.Mode/v1" "$C/com.system76.CosmicTheme.Dark/$v" \
    "$C/com.system76.CosmicTheme.Light/$v"
  printf 'Some("%s")' "$FROM" > "$C/com.system76.CosmicTheme.Dark/$v/cursor_theme"
done
echo true > "$C/com.system76.CosmicTheme.Mode/v1/is_dark"
{ echo "compositor: $COMP"; sha256sum "$COMP"; echo "from: $FROM  to: $TO  user default inherits: ${UDI:-none}"; date -u +%FT%TZ; } > "$OUT/run.txt"
export S OUT COMP SHOT EIPTR FROM TO XN C CLIENT PTR_X PTR_Y AFTER_FRAMES HINT_TO MOVE_AFTER
env -u WAYLAND_DISPLAY -u DISPLAY XDG_RUNTIME_DIR="$S/run" timeout "${NESTED_TIMEOUT:-90}" \
  dbus-run-session -- bash -euo pipefail -c '
kwin_wayland --virtual --socket mzk --width 1920 --height 1080 > "$OUT/kwin.log" 2>&1 & k=$!
for i in $(seq 75); do [ -S "$XDG_RUNTIME_DIR/mzk" ] && break; sleep 0.2; done
WAYLAND_DISPLAY=mzk Xwayland ":$XN" -geometry 1600x900 -noreset > "$OUT/xwayland.log" 2>&1 & x=$!
for i in $(seq 75); do [ -S "/tmp/.X11-unix/X$XN" ] && break; sleep 0.2; done
# the compositor and its test clients get a private bus of their own
dbus-run-session -- bash -euo pipefail -c '"'"'
env -u WAYLAND_DISPLAY -u XCURSOR_PATH -u XDG_DATA_HOME HOME="$S/home" DISPLAY=":$XN" PATH="$S/bin:$PATH" XDG_CONFIG_HOME="$S/config" \
  XDG_STATE_HOME="$S/state" XDG_CACHE_HOME="$S/cache" COSMIC_BACKEND=x11 \
  XCURSOR_THEME="$FROM" XCURSOR_SIZE=24 RUST_LOG="${RUST_LOG:-info}" \
  "$COMP" > "$OUT/comp.log" 2>&1 & c=$!
sock=""
for i in $(seq 100); do
  sock=$(ss -xlHp 2>/dev/null | grep "pid=$c," | grep -o "wayland-[0-9]*" | head -1 || true)
  [ -n "$sock" ] && break; sleep 0.2
done
[ -n "$sock" ] || { echo "NO SOCKET" >> "$OUT/run.txt"; kill $c; exit 1; }
echo "compositor pid $c socket $sock" >> "$OUT/run.txt"
sleep 3
cl=""
if [ -n "${CLIENT:-}" ]; then
  env WAYLAND_DISPLAY="$sock" GDK_BACKEND=wayland QT_QPA_PLATFORM=wayland WAYLAND_DEBUG=1 \
    bash -c "$CLIENT" > "$OUT/client.log" 2>&1 & cl=$!
  sleep 4
fi
MZ_PRIVATE_BUS=1 "$EIPTR" "${PTR_X:-640}" "${PTR_Y:-400}" 60 >> "$OUT/run.txt" 2>&1 & e=$!
sleep 1.5
shot() { env WAYLAND_DISPLAY="$sock" ${2:+SHOT_CURSOR=1} timeout 10 "$SHOT" "$OUT/$1.ppm" >> "$OUT/run.txt" 2>&1; }
n=0
seq_shot() { n=$((n+1)); env WAYLAND_DISPLAY="$sock" SHOT_CURSOR=1 timeout 10 "$SHOT" "$OUT/frames/$(printf %03d $n).ppm" > /dev/null 2>&1 || true; }
{ echo "inotify watches of the compositor (inode hex):"
  grep -h "^inotify" /proc/$c/fdinfo/* 2>/dev/null | sed -E "s/.*ino:([0-9a-f]+).*/  \\1/" | sort -u | tr "\\n" " "; echo
  for d in Mode/v1 Dark/v1 Dark/v2 Light/v1 Light/v2; do printf "  %s inode %x\\n" $d $(stat -c %i "$C/com.system76.CosmicTheme.$d"); done
} >> "$OUT/run.txt" 2>&1 || true
shot before-with 1; shot before-without
for i in 1 2 3 4 5 6 7 8; do seq_shot; sleep 0.25; done
for v in v1 v2; do
  f=$C/com.system76.CosmicTheme.Dark/$v/cursor_theme
  printf "Some(\"%s\")" "$TO" > "$f.tmp"; mv "$f.tmp" "$f"
  if [ -n "${HINT_TO:-}" ]; then
    printf "%s" "$HINT_TO" > "$f.hint.tmp"; mv "$f.hint.tmp" "${f%/*}/active_hint"
  fi
done
echo "theme written after frame $n" >> "$OUT/run.txt"
if [ -n "${MOVE_AFTER:-}" ]; then
  # what a user does after picking: move the mouse a little (to PTR+MOVE_AFTER)
  for i in 1 2 3 4; do seq_shot; sleep 0.25; done
  kill -TERM $e 2>/dev/null || true; wait $e 2>/dev/null || true
  MZ_PRIVATE_BUS=1 "$EIPTR" "$((PTR_X + MOVE_AFTER))" "$((PTR_Y + MOVE_AFTER))" 30 >> "$OUT/run.txt" 2>&1 & e2=$!
  sleep 0.5
  echo "pointer moved after frame $n" >> "$OUT/run.txt"
fi
for i in $(seq ${AFTER_FRAMES:-12}); do seq_shot; sleep 0.25; done
shot after-with 1; shot after-without
alive=yes; kill -0 $c 2>/dev/null || alive=no; echo "compositor alive at end: $alive" >> "$OUT/run.txt"
kill -TERM $e ${e2:-} $cl $c 2>/dev/null || true; wait || true
'"'"' || echo "inner exit $?" >> "$OUT/run.txt"
kill -TERM $x $k 2>/dev/null || true; wait || true
' > "$OUT/host-stderr.log" 2>&1 || echo "stack exit $?" >> "$OUT/run.txt"
python3 -B - "$OUT" "$((PTR_X + 8 + ${MOVE_AFTER:-0} / 2))" "$((PTR_Y + 8 + ${MOVE_AFTER:-0} / 2))" >> "$OUT/run.txt" 2>&1 <<'PY'
import sys
out = sys.argv[1]
def ppm(p):
    d = open(p, "rb").read(); m, s, dep, px = d.split(b"\n", 3)
    w, h = map(int, s.split()); return w, h, px
def box(a, b, w):
    xs, ys = [], []
    for i in range(0, len(a), 3):
        if a[i:i+3] != b[i:i+3]:
            xs.append(i // 3 % w); ys.append(i // 3 // w)
    return (min(xs), min(ys), max(xs), max(ys), len(xs)) if xs else None
w, h, bw = ppm(f"{out}/before-with.ppm"); _, _, aw = ppm(f"{out}/after-with.ppm")
px, py = int(sys.argv[2]), int(sys.argv[3])
b = box(bw, aw, w)
print("size", w, h, "pointer", px, py)
print("changed between before and after (x0,y0,x1,y1,pixels):", b)
near = b is not None and b[0] >= px - 64 and b[2] <= px + 64 and b[1] >= py - 64 and b[3] <= py + 64
print("RESULT:", "cursor changed live, only around the pointer" if near else
      ("no change" if b is None else "changed outside the cursor area"))
PY
echo "compositor panics: $(grep -a -c panicked "$OUT/comp.log" || true)" >> "$OUT/run.txt"
cat "$OUT/run.txt"
