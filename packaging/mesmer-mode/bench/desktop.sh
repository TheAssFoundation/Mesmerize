#!/bin/bash
# desktop.sh COMPOSITOR SCREEN OUT : cosmic-comp on a screen nobody sees (the Wayland socket SCREEN), with a home, a runtime folder and a
# session bus of its own. Writes OUT/desktop: its Wayland socket, its X display, the address of its bus. Ends with SIGTERM.
set -u
comp=$(readlink -f "$1"); screen=$2; out=$3; X=:78; H=$(mktemp -d /dev/shm/mesmer-desktop.XXXXXX); mkdir -m700 "$H/run"; mkdir -p "$H/.config/cosmic/com.system76.CosmicComp/v1"
echo false > "$H/.config/cosmic/com.system76.CosmicComp/v1/autotile"; echo "$X" > "$H/x"
WAYLAND_DISPLAY=$screen Xwayland $X -geometry 1280x720 -noreset > "$out/desktop-x.log" 2>&1 & x=$!
for _ in $(seq 50); do [ -S /tmp/.X11-unix/X78 ] && break; sleep .1; done
export HOME=$H XDG_CONFIG_HOME=$H/.config XDG_DATA_HOME=$H/.local/share XDG_STATE_HOME=$H/.local/state XDG_CACHE_HOME=$H/.cache XDG_RUNTIME_DIR=$H/run
unset WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS
dbus-daemon --session --nofork --print-address=3 3> "$H/bus" > "$out/desktop-bus.log" 2>&1 & bus=$!
for _ in $(seq 50); do [ -s "$H/bus" ] && break; sleep .1; done
export DBUS_SESSION_BUS_ADDRESS; DBUS_SESSION_BUS_ADDRESS=$(cat "$H/bus")
DISPLAY=$X COSMIC_BACKEND=x11 RUST_LOG=${COMP_LOG:-warn,cosmic_comp::vrr=info} "$comp" > "$out/desktop.log" 2>&1 & c=$!
trap 'kill $c; wait $c; kill $x $bus; rm -rf "$H"' EXIT; trap 'exit 0' TERM
for _ in $(seq 100); do w=$(find "$H/run" -maxdepth 1 -name 'wayland-*' -type s | head -1); [ -n "$w" ] && break; sleep .1; done
# its X display, from the line its Xwayland was started with
for _ in $(seq 50); do d=$(for p in $(pgrep -P $c Xwayland); do tr '\0' '\n' < "/proc/$p/cmdline" | grep -m1 '^:[0-9]*$'; done); [ -n "$d" ] && break; sleep .1; done
printf '%s\n' "$w" "${d:-}" "$DBUS_SESSION_BUS_ADDRESS" > "$out/desktop.new"; mv "$out/desktop.new" "$out/desktop"
wait $c
