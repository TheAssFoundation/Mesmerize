#!/bin/bash
# bench.sh OUT SCRIPT [ARGS]: SCRIPT runs on an invisible Mesmerize desktop (the real compositor and wallpaper program); adapted
# from dist-local/app-theme/bench.sh. MW: the folder with the native parts. env: COMP, MODE=dark|light, W, H, WAIT (seconds before the picture), CONF (folder laid
# over ~/.config of the test), PRE (folder first in PATH), WALL (picture), STEP (shell command run before the picture)
set -u
D=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); M=$(readlink -f "$D/../../../..")
COMP=${COMP:-/usr/lib/cosmic-hdr/cosmic-comp} W=${W:-1280} H=${H:-720} XN=${XN:-187} MODE=${MODE:-dark} WAIT=${WAIT:-4}
OUT=$1; shift; mkdir -p "$OUT"; OUT=$(readlink -f "$OUT"); real=$HOME
S=$(mktemp -d ${SDIR:-/dev/shm}/mz-bench.XXXXXX); pids=()
exec 3>&1 1>/dev/null 2>&1
cleanup(){ for p in "${pids[@]}"; do kill "$p" 2>/dev/null; done; [ -s "$S/host.pid" ] && kill "$(cat "$S/host.pid")" 2>/dev/null; sleep 0.5; rm -rf -- "$S"; }
trap cleanup EXIT
mkdir -m700 "$S/run" "$S/hostrun"; mkdir -p "$S/home/.config/cosmic" "$S/home/.local/share" "$S/home/.local/state" "$S/home/.cache"
C=$S/home/.config/cosmic
for d in com.system76.CosmicTheme.Dark com.system76.CosmicTheme.Light com.system76.CosmicTheme.Mode com.system76.CosmicTk com.system76.CosmicComp net.mesmerize.Glass; do cp -r "$HOME/.config/cosmic/$d" "$C/" 2>/dev/null; done
[ $MODE = dark ] && echo true > "$C/com.system76.CosmicTheme.Mode/v1/is_dark" || echo false > "$C/com.system76.CosmicTheme.Mode/v1/is_dark"
echo false > "$C/com.system76.CosmicTheme.Mode/v1/auto_switch"
WALL=${WALL:-$M/dist-local/app-theme/wall.png}; mkdir -p "$C/com.system76.CosmicBackground/v1"
echo "(output: \"all\", source: Path(\"$WALL\"), filter_by_theme: false, rotation_frequency: 3600, filter_method: Lanczos, scaling_mode: Zoom, sampling_method: Alphanumeric)" > "$C/com.system76.CosmicBackground/v1/all"; echo true > "$C/com.system76.CosmicBackground/v1/same-on-all"
mkdir -p "$S/home/.config/gtk-3.0" "$S/home/.config/gtk-4.0"; cp "$real/.config/gtk-3.0/settings.ini" "$S/home/.config/gtk-3.0/"; cp "$real/.config/gtk-4.0/settings.ini" "$S/home/.config/gtk-4.0/"
[ -n "${REAL:-}" ] || for v in 3 4; do cp -L "$real/.config/gtk-4.0/cosmic/$MODE.css" "$S/home/.config/gtk-$v.0/gtk.css"; done
[ -n "${CONF:-}" ] && cp -r "$CONF/." "$S/home/.config/"
XDG_RUNTIME_DIR=$S/hostrun "$M/dist-local/tools/headless/run.sh" "$S/host" > "$OUT/.host.log" 2>&1 & pids+=($!)
for _ in {1..60}; do [ -s "$S/host" ] && break; sleep 0.1; done
R=$M/dist-local/tools/headless; WR=$(find $R/pkg/wlr-randr -name wlr-randr -type f | head -1)
XDG_RUNTIME_DIR=$S/hostrun WAYLAND_DISPLAY=$(cat "$S/host") LD_LIBRARY_PATH=$R/root/usr/lib "$WR" --output HEADLESS-1 --custom-mode ${W}x$H; sleep 0.3
XDG_RUNTIME_DIR=$S/hostrun WAYLAND_DISPLAY=$(cat "$S/host") Xwayland ":$XN" -geometry "${W}x$H" -noreset > /dev/null 2>&1 & pids+=($!)
for _ in {1..60}; do [ -S "/tmp/.X11-unix/X$XN" ] && break; sleep 0.1; done
export S D M REAL=${REAL:-} HOME=$S/home XDG_CONFIG_HOME=$S/home/.config XDG_DATA_HOME=$S/home/.local/share XDG_STATE_HOME=$S/home/.local/state XDG_CACHE_HOME=$S/home/.cache XDG_RUNTIME_DIR=$S/run
export XDG_CURRENT_DESKTOP=COSMIC XDG_SESSION_TYPE=wayland DCONF_PROFILE=/usr/share/dconf/profile/cosmic GTK_A11Y=none NO_AT_BRIDGE=1 MODE COMP W H XN OUT WAIT QT_QPA_PLATFORM="wayland;xcb" QT_QPA_PLATFORMTHEME=qt5ct
export LD_LIBRARY_PATH=$M/upstream/libdisplay-info-0.3-prefix/lib
[ -n "${PRE:-}" ] && export PATH=$PRE:$PATH
# a sandbox without /etc/fonts: there emoji would be drawn 136 pixels high (the rule that scales them is in there)
[ -e /etc/fonts/fonts.conf ] || [ ! -e "$R/../fonts/fonts.conf" ] || export FONTCONFIG_PATH=$(readlink -f "$R/../fonts") FONTCONFIG_FILE=$(readlink -f "$R/../fonts/fonts.conf")
unset WAYLAND_DISPLAY DISPLAY DBUS_SESSION_BUS_ADDRESS GTK_THEME
dbus-run-session -- bash -c 'exec 2>"$OUT/.err.log"
g(){ gsettings set org.gnome.desktop.interface "$@"; }
g color-scheme prefer-$MODE; [ $MODE = dark ] && g gtk-theme adw-gtk3-dark || g gtk-theme adw-gtk3; g icon-theme Mineral-Glass-Icons-Dark; g font-name "Mesmerize Sans Outline 10.5"
gsettings set org.gnome.desktop.wm.preferences button-layout ":minimize,maximize,close"
env DISPLAY=:$XN COSMIC_BACKEND=x11 COSMIC_X11_SIZE=${W}x$H RUST_LOG=${COMPLOG:-info} "$COMP" > "$OUT/.comp.log" 2>&1 & c=$!
for i in {1..100}; do s=$(ls "$XDG_RUNTIME_DIR" | grep -m1 -E "^wayland-[0-9]$"); [ -n "$s" ] && break; sleep 0.05; done
unset LD_LIBRARY_PATH; export WAYLAND_DISPLAY=$s
sleep 1; x=$(ls -t /tmp/.X11-unix | head -1); [ "$x" != X$XN ] && export DISPLAY=:${x#X}
dbus-update-activation-environment WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP DCONF_PROFILE HOME XDG_CONFIG_HOME >/dev/null 2>&1
if [ -n "$REAL" ]; then RUST_LOG=info cosmic-settings-daemon > "$OUT/.daemon.log" 2>&1 & t=$!; sleep 2; export PATH=/var/lib/mesmer-gtk/bin:$PATH; fi
cosmic-bg > "$OUT/.bg.log" 2>&1 & b=$!; sleep 1.5
bash "$@" >&3 2>&1
kill $b $c $t; sleep 0.5' _ "$@" 2> "$OUT/.bus.log"
