#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Private nested UI test of a cosmic-settings build:
#   nested-settings-test.sh COMPOSITOR SETTINGS SHOT EIPOINTER STEPS OUTDIR
# Everything runs with a private HOME, XDG dirs, runtime dir and session bus, inside a kwin_wayland
# --virtual -> Xwayland -> cosmic-comp (X11 backend, autotile) stack; nothing of the real session is read
# or written. SEED (optional, a bash snippet) runs on the private bus before SETTINGS starts, to put
# GTK (dconf), KDE and COSMIC settings into a known state. STEPS is a file of lines:
#   shot NAME          screenshot of the output to OUTDIR/NAME.ppm
#   click X Y          left click at X,Y (logical)
#   rclick X Y         right click at X,Y
#   move X Y           move the pointer to X,Y (hover)
#   ei ACTIONS...      keyboard/pointer actions through eikeys (EIKEYS=path to eikeys.c build):
#                      move X Y, press, release, key ctrl+v, type text, wait S
#   scroll X Y DY      scroll by DY at X,Y
#   sleep SECONDS
#   state NAME         record the toolkit settings to OUTDIR/NAME.state
# Outputs: the screenshots, *.state, run.txt, logs. OUTDIR must not exist.
# SETTINGS may be any COSMIC client: it gets PAGE as its argument (PAGE=- for none, e.g. cosmic-files-applet),
# or APP_ARGS (a shell-quoted argument list, e.g. for cosmic-term: "-e python3 /path/driver.py").
# SEED may replace the stub systemctl in $S/bin (first in PATH) or add other stubs there.
set -euo pipefail
ALIVE='Running the private desktop test'; . "$(dirname "$(readlink -f "$0")")/alive.sh"
COMP=$(readlink -f "$1"); SETTINGS=$(readlink -f "$2"); SHOT=$(readlink -f "$3"); EIPTR=$(readlink -f "$4")
STEPS=$(readlink -f "$5"); OUT=$6
W=${OUT_W:-1280}; H=${OUT_H:-3200}; XN=${XDISPLAY_NUM:-88}; PAGE=${PAGE:-appearance}
[ ! -e "$OUT" ] || { echo "refusing: $OUT exists" >&2; exit 1; }
[ ! -e "/tmp/.X11-unix/X$XN" ] || { echo "refusing: X display :$XN in use" >&2; exit 1; }
mkdir -p "$OUT"; OUT=$(readlink -f "$OUT")
S=$(mktemp -d /dev/shm/mz-settings.XXXXXX)
trap 'rm -rf -- "$S"' EXIT
mkdir -m700 "$S/run"; mkdir -p "$S/bin" "$S/home/.config" "$S/home/.local/share" "$S/home/.local/state" "$S/home/.cache"
printf '#!/bin/sh\nexit 0\n' > "$S/bin/systemctl"; chmod +x "$S/bin/systemctl"
C=$S/home/.config/cosmic
mkdir -p "$C/com.system76.CosmicComp/v1"
echo true > "$C/com.system76.CosmicComp/v1/autotile"
mkdir -p "$C/com.system76.CosmicSettings.Shortcuts/v1"
echo '{}' > "$C/com.system76.CosmicSettings.Shortcuts/v1/custom"
{ echo "compositor: $COMP"; sha256sum "$COMP"; echo "settings: $SETTINGS"; sha256sum "$SETTINGS"
  echo "steps: $STEPS"; echo "output ${W}x${H}"; date -u +%FT%TZ; } > "$OUT/run.txt"
# Private everything, set before any bus starts (activated services inherit it).
# NESTED_HOST=winit: no kwin/Xwayland; the compositor opens as a window in the calling Wayland session
# (for machines without KWin). The window is the only thing that touches the real session.
# NESTED_HOST=xwayland: a rootful Xwayland window in the calling session hosts the compositor's X11
# backend, which draws the pointer into its frame (winit leaves the pointer to the host), so SHOT_CURSOR=1
# pictures show it.
# NESTED_HOST=headless (the default): as xwayland, but on an invisible compositor started by HEADLESS (a script that
# writes its Wayland socket to the file it is given, dist-local/tools/headless/run.sh). Nothing appears on the desktop
# and nothing takes the focus. winit and xwayland open a window there: only when a test needs the real screen, and only
# after asking (NESTED_ON_SCREEN=1).
NESTED_HOST=${NESTED_HOST:-headless}; HOSTWL=""
case $NESTED_HOST in winit|xwayland)
  [ "${NESTED_ON_SCREEN:-}" = 1 ] || { echo "refusing: NESTED_HOST=$NESTED_HOST opens a window on the desktop; use headless, or ask and set NESTED_ON_SCREEN=1" >&2; exit 1; } ;;
esac
if [ "$NESTED_HOST" = headless ]; then
  HEADLESS=$(readlink -f "${HEADLESS:-$(dirname "$(readlink -f "$0")")/../../../../dist-local/tools/headless/run.sh}")
  [ -x "$HEADLESS" ] || { echo "refusing: no headless host at $HEADLESS" >&2; exit 1; }
  mkdir -m700 "$S/hostrun"
  XDG_RUNTIME_DIR="$S/hostrun" "$HEADLESS" "$S/hostsock" > "$OUT/headless.log" 2>&1 & hp=$!
  # the host leaves when its child does
  trap 'kill -TERM "$(cat "$S/hostsock.pid")" 2>/dev/null || kill -TERM $hp 2>/dev/null; wait $hp 2>/dev/null || { rc=$?; [ "$rc" = 143 ] || echo "headless host exit $rc" >&2; }; rm -rf -- "$S"' EXIT
  for _ in $(seq 75); do [ -s "$S/hostsock" ] && break; sleep 0.2; done
  [ -s "$S/hostsock" ] || { echo "the headless host did not start, see $OUT/headless.log" >&2; exit 1; }
  HOSTWL=$(cat "$S/hostsock"); NESTED_HOST=xwayland
elif [ "$NESTED_HOST" = winit ] || [ "$NESTED_HOST" = xwayland ]; then
  case ${WAYLAND_DISPLAY:?NESTED_HOST=winit and xwayland need a Wayland session} in
    /*) HOSTWL=$WAYLAND_DISPLAY ;; *) HOSTWL=$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY ;; esac
fi
export NESTED_HOST HOSTWL
export HOME="$S/home" XDG_CONFIG_HOME="$S/home/.config" XDG_DATA_HOME="$S/home/.local/share" \
  XDG_STATE_HOME="$S/home/.local/state" XDG_CACHE_HOME="$S/home/.cache" XDG_RUNTIME_DIR="$S/run" \
  PATH="$S/bin:$PATH"
unset WAYLAND_DISPLAY DISPLAY DBUS_SESSION_BUS_ADDRESS XCURSOR_PATH SESSION_MANAGER
export S OUT COMP SETTINGS SHOT EIPTR STEPS W H XN C PAGE SEED="${SEED:-}" XRESIZE="${XRESIZE:+$(readlink -f "${XRESIZE}")}" EIKEYS="${EIKEYS:+$(readlink -f "${EIKEYS}")}" APP_ARGS="${APP_ARGS:-}"
timeout "${NESTED_TIMEOUT:-240}" dbus-run-session -- bash -euo pipefail -c '
k=""; x=""
if [ "$NESTED_HOST" = kwin ]; then
kwin_wayland --virtual --socket mzk --width "$W" --height "$H" > "$OUT/kwin.log" 2>&1 & k=$!
for i in $(seq 75); do [ -S "$XDG_RUNTIME_DIR/mzk" ] && break; sleep 0.2; done
WAYLAND_DISPLAY=mzk Xwayland ":$XN" -geometry "${W}x${H}" -noreset > "$OUT/xwayland.log" 2>&1 & x=$!
for i in $(seq 75); do [ -S "/tmp/.X11-unix/X$XN" ] && break; sleep 0.2; done
fi
if [ "$NESTED_HOST" = xwayland ]; then
WAYLAND_DISPLAY="$HOSTWL" Xwayland ":$XN" -geometry "${W}x${H}" -noreset > "$OUT/xwayland.log" 2>&1 & x=$!
for i in $(seq 75); do [ -S "/tmp/.X11-unix/X$XN" ] && break; sleep 0.2; done
fi
dbus-run-session -- bash -euo pipefail -c '"'"'
[ -n "$SEED" ] && bash -euo pipefail -c "$SEED" >> "$OUT/seed.log" 2>&1
if [ "$NESTED_HOST" = winit ]; then
env WAYLAND_DISPLAY="$HOSTWL" COSMIC_BACKEND=winit XCURSOR_SIZE=24 RUST_LOG=${COMP_RUST_LOG:-warn} "$COMP" > "$OUT/comp.log" 2>&1 & c=$!
else
env DISPLAY=":$XN" COSMIC_BACKEND=x11 XCURSOR_SIZE=24 RUST_LOG=${COMP_RUST_LOG:-warn} "$COMP" > "$OUT/comp.log" 2>&1 & c=$!
fi
sock=""
for i in $(seq 100); do
  sock=$(ss -xlHp 2>/dev/null | grep "pid=$c," | grep -oE "/wayland-[0-9]+" | tr -d / | head -1 || true)
  [ -n "$sock" ] && break; sleep 0.2
done
[ -n "$sock" ] || { echo "NO SOCKET" >> "$OUT/run.txt"; kill $c; exit 1; }
echo "compositor pid $c socket $sock" >> "$OUT/run.txt"
# Services this private bus starts (the desktop portal) need the nested display, or they panic and fill the journal.
WAYLAND_DISPLAY="$sock" XDG_CURRENT_DESKTOP=COSMIC dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP 2>> "$OUT/run.txt" || true
# Start watchers before the portal. Keep locale and power requests off the real
# system bus. Set NESTED_SETTINGS_DAEMON=0 for a test supplying its own daemon.
has_settings_daemon() {
  busctl --address="$DBUS_SESSION_BUS_ADDRESS" --no-pager --acquired list | grep "^com.system76.CosmicSettingsDaemon " >/dev/null
}
settings_daemon=""
if [ "${NESTED_SETTINGS_DAEMON:-1}" = 1 ] && [ -x /usr/bin/cosmic-settings-daemon ] && ! has_settings_daemon; then
  DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" WAYLAND_DISPLAY="$sock" /usr/bin/cosmic-settings-daemon > "$OUT/settings-daemon.log" 2>&1 & settings_daemon=$!
  for i in $(seq 30); do
    has_settings_daemon && break
    sleep 0.1
  done
  has_settings_daemon || echo "settings daemon failed readiness" >> "$OUT/run.txt"
fi
# Own the private portal so it exits before the display instead of losing its socket.
portal=""
if [ -x /usr/lib/xdg-desktop-portal-cosmic ]; then
  WAYLAND_DISPLAY="$sock" XDG_CURRENT_DESKTOP=COSMIC /usr/lib/xdg-desktop-portal-cosmic > "$OUT/portal.log" 2>&1 & portal=$!
  echo "private portal pid $portal" >> "$OUT/run.txt"
fi
sleep 2
# The X11 backend opens at its default size; make the output the whole test height (XRESIZE: xresize.c).
[ -n "${XRESIZE:-}" ] && DISPLAY=":$XN" "$XRESIZE" "$W" "$H" >> "$OUT/run.txt" 2>&1
sleep 1
if [ -n "${APP_ARGS:-}" ]; then eval "set -- $APP_ARGS"; elif [ "$PAGE" = - ]; then set --; else set -- "$PAGE"; fi
env WAYLAND_DISPLAY="$sock" RUST_LOG=warn ${SETTINGS_ENV:-} "$SETTINGS" "$@" > "$OUT/settings.log" 2>&1 & st=$!
sleep 8
state() {
  { echo "gtk-theme $(gsettings get org.gnome.desktop.interface gtk-theme)"
    echo "gtk-icons $(gsettings get org.gnome.desktop.interface icon-theme)"
    echo "gtk-cursor $(gsettings get org.gnome.desktop.interface cursor-theme)"
    echo "kde-scheme $(kreadconfig6 --file kdeglobals --group General --key ColorScheme)"
    echo "kde-icons $(kreadconfig6 --file kdeglobals --group Icons --key Theme)"
    echo "kde-cursor $(kreadconfig6 --file kcminputrc --group Mouse --key cursorTheme)"
    echo "xcursor $(sed -n "s/^Inherits=//p" "$HOME/.local/share/icons/default/index.theme" 2>/dev/null)"
    for f in "$C"/net.mesmerize.Theme/v1/*; do [ -f "$f" ] && echo "mesmerize ${f##*/} $(cat "$f")"; done
    for m in Dark Light; do for v in v1 v2; do
      echo "cosmic-$m-$v-icons $(cat "$C/com.system76.CosmicTheme.$m/$v/icon_theme" 2>/dev/null)"; done; done
    echo "cosmic-Dark-theme $(grep -h -o "name: *\"[^\"]*\"" "$C/com.system76.CosmicTheme.Dark/v2/name" 2>/dev/null; cat "$C/com.system76.CosmicTheme.Dark/v2/name" 2>/dev/null)"
  } > "$OUT/$1.state" 2>&1 || true
}
while read -r cmd a b d; do
  case $cmd in
    ""|"#"*) ;;
    shot) env WAYLAND_DISPLAY="$sock" timeout 10 "$SHOT" "$OUT/$a.ppm" >> "$OUT/run.txt" 2>&1 || echo "shot $a failed" >> "$OUT/run.txt" ;;
    click) MZ_PRIVATE_BUS=1 MZ_CLICK=1 "$EIPTR" "$((a - 8))" "$((b - 8))" 0.3 >> "$OUT/run.txt" 2>&1 || echo "click failed" >> "$OUT/run.txt" ;;
    ei) [ -n "${EIKEYS:-}" ] || { echo "ei step needs EIKEYS (eikeys.c)" >> "$OUT/run.txt"; continue; }
        # shellcheck disable=SC2086 # the rest of the line is the eikeys action list
        MZ_PRIVATE_BUS=1 "$EIKEYS" $a $b $d >> "$OUT/run.txt" 2>&1 || echo "ei failed: $a $b $d" >> "$OUT/run.txt" ;;
    rclick) MZ_PRIVATE_BUS=1 MZ_CLICK=right "$EIPTR" "$((a - 8))" "$((b - 8))" 0.3 >> "$OUT/run.txt" 2>&1 || echo "rclick failed" >> "$OUT/run.txt" ;;
    move) MZ_PRIVATE_BUS=1 "$EIPTR" "$((a - 8))" "$((b - 8))" 0.3 >> "$OUT/run.txt" 2>&1 || echo "move failed" >> "$OUT/run.txt" ;;
    scroll) MZ_PRIVATE_BUS=1 MZ_SCROLL="$d" "$EIPTR" "$((a - 8))" "$((b - 8))" 0.3 >> "$OUT/run.txt" 2>&1 || echo "scroll failed" >> "$OUT/run.txt" ;;
    sleep) sleep "$a" ;;
    state) state "$a" ;;
    *) echo "unknown step $cmd" >> "$OUT/run.txt" ;;
  esac
done < "$STEPS"
alive=yes; kill -0 $st 2>/dev/null || alive=no; echo "settings alive at end: $alive" >> "$OUT/run.txt"
stop_child() {
  # Only signal a job still owned by this shell.
  jobs -pr | grep -Fx "$1" >/dev/null && kill -TERM "$1"
}
stop_child "$st" || echo "client already gone" >> "$OUT/run.txt"
# A client may supervise applets. Give it time to reap them while their
# config watchers and portal are still available.
for i in $(seq 40); do
  jobs -pr | grep -Fx "$st" >/dev/null || break
  sleep 0.05
done
if [ -n "$portal" ]; then
  stop_child "$portal" || echo "portal exited early" >> "$OUT/run.txt"
  rc=0; wait "$portal" || rc=$?
  echo "private portal exit $rc before display shutdown" >> "$OUT/run.txt"
fi
if [ -n "$settings_daemon" ]; then
  stop_child "$settings_daemon" || echo "settings daemon exited early" >> "$OUT/run.txt"
  wait "$settings_daemon" || echo "settings daemon exit $?" >> "$OUT/run.txt"
fi
stop_child "$c" || echo "compositor exited early" >> "$OUT/run.txt"
wait || true
'"'"' || echo "inner exit $?" >> "$OUT/run.txt"
[ -z "$x$k" ] || kill -TERM $x $k 2>/dev/null || true; wait || true
' > "$OUT/host-stderr.log" 2>&1 || echo "stack exit $?" >> "$OUT/run.txt"
echo "settings panics: $(grep -a -c panicked "$OUT/settings.log" || true)" >> "$OUT/run.txt"
cat "$OUT/run.txt"
