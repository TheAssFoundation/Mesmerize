#!/bin/bash
# game.sh OUT SECONDS [wrapper...] : plays Clair Obscur: Expedition 33 on a screen nobody sees, without sound, in a
# Windows folder (prefix) of its own, so the owner's saves and desktop are not touched. STEPS (default scene.steps)
# walks it into the scene and logs SECONDS of frames to OUT. `wrapper` goes in front of the game, like a launch option.
#   WAYLAND=0  the game on XWayland instead of Wayland
#   DESKTOP=cosmic-comp  the game inside that compositor (desktop.sh), which shows itself on the screen nobody sees; READY is run
#              when it is there, with its bus in $BUS
set -u
HERE=$(dirname "$(realpath "$0")")
OUT=$(realpath -m "$1"); SECS=$2; shift 2
M=$(realpath "$(dirname "$0")/../../.."); WORK=${WORK:-/mnt/3cf44198-70dd-40b7-9bf2-47ee244f4c4f/AgentScratch/mesmer-mode}
STEAM=$HOME/.local/share/Steam; LIB=/mnt/3cf44198-70dd-40b7-9bf2-47ee244f4c4f/SteamLibrary/steamapps
GAME="$LIB/common/Expedition 33/Sandfall/Binaries/Win64/SandFall-Win64-Shipping.exe"; ID=1903340
PROTON=$STEAM/compatibilitytools.d/GE-Proton11-12-x86_64/proton
RUNTIME=$STEAM/steamapps/common/SteamLinuxRuntime_4/_v2-entry-point
mkdir -p "$OUT" "$WORK/prefix"
bash "$M/dist-local/tools/headless/run.sh" "$OUT/screen" > "$OUT/cage.log" 2>&1 & cage=$!
for _ in $(seq 50); do [ -s "$OUT/screen" ] && break; sleep .1; done
[ -s "$OUT/screen" ] || { echo "no screen"; exit 1; }
S=$(cat "$OUT/screen"); X=
if [ "${WAYLAND:-1}" = 0 ] && [ -z "${DESKTOP:-}" ]; then
  X=:77; env WAYLAND_DISPLAY="$S" Xwayland $X -fullscreen -geometry 1280x720 > "$OUT/x.log" 2>&1 & for _ in $(seq 50); do [ -S /tmp/.X11-unix/X77 ] && break; sleep .1; done
fi
P=$S
if [ -n "${DESKTOP:-}" ]; then
  rm -f "$OUT/desktop"; bash "$HERE/desktop.sh" "$DESKTOP" "$S" "$OUT" & desk=$!
  for _ in $(seq 300); do [ -s "$OUT/desktop" ] && break; sleep .1; done
  { read -r P; read -r X; read -r BUS; } < "$OUT/desktop" || { echo "no desktop"; kill "$(cat "$OUT/screen.pid")"; exit 1; }
  [ "${WAYLAND:-1}" = 0 ] || X=
  eval "${READY:-}"
fi
# every run starts from the same save and settings
saved=$WORK/prefix/pfx/drive_c/users/steamuser/AppData/Local/Sandfall/Saved
[ -d "$WORK/start" ] && { rm -rf "$saved/SaveGames" "$saved/Config"; mkdir -p "$saved"; cp -r "$WORK/start/." "$saved/"; }
LOG_FROM=${LOG_FROM:-60}; began=$SECONDS
printf '%s\n' fps_only font_size=8 background_alpha=0 alpha=0.01 "output_folder=$OUT" log_interval=0 "autostart_log=$LOG_FROM" "log_duration=$((SECS + 45))" > "$OUT/mangohud.conf"
cd "$(dirname "$GAME")" || exit 1
env -u DISPLAY -u WAYLAND_DISPLAY -u XAUTHORITY WAYLAND_DISPLAY="$P" ${X:+DISPLAY=$X} MESA_VK_WSI_PRESENT_MODE=mailbox PROTON_ENABLE_WAYLAND="${WAYLAND:-1}" \
  SteamAppId=$ID SteamGameId=$ID STEAM_COMPAT_APP_ID=$ID STEAM_COMPAT_DATA_PATH="$WORK/prefix" \
  STEAM_COMPAT_CLIENT_INSTALL_PATH="$STEAM" STEAM_COMPAT_INSTALL_PATH="$LIB/common/Expedition 33" \
  STEAM_COMPAT_LIBRARY_PATHS="$LIB" STEAM_COMPAT_MOUNTS="$WORK:$OUT" \
  DISABLE_VK_LAYER_VALVE_steam_fossilize_1=1 MANGOHUD=1 MANGOHUD_CONFIGFILE="$OUT/mangohud.conf" WINEDLLOVERRIDES="winemenubuilder.exe=d" \
  "$@" "$RUNTIME" --verb=waitforexitandrun -- "$PROTON" waitforexitandrun "$GAME" -nosound -windowed -ResX=1280 -ResY=720 ${GAMEARGS:-} > "$OUT/game.log" 2>&1 & game=$!
pid=; for _ in $(seq 60); do pid=$(pgrep -n -f '^[A-Z]:.*SandFall-Win64-Shipping.exe' || true); [ -n "$pid" ] && break; sleep .5; done
echo "$pid" > "$OUT/pid"
[ -n "$pid" ] || { echo "the game did not start"; tail -5 "$OUT/game.log"; }
export WAYLAND_DISPLAY=$S
shot() { "$WORK/tools/grim/usr/bin/grim" "$OUT/$1.png" 2>>"$OUT/cage.log"; }
KEYS=$WORK/tools/keys
if [ ! -x "$KEYS" ] || [ "$HERE/keys.c" -nt "$KEYS" ] || [ "$HERE/virtual-keyboard.xml" -nt "$KEYS" ]; then
  t=$(mktemp -d); wayland-scanner client-header "$HERE/virtual-keyboard.xml" "$t/vk.h"; wayland-scanner private-code "$HERE/virtual-keyboard.xml" "$t/vk.c"
  gcc -O1 -Wall -I"$t" -o "$KEYS" "$HERE/keys.c" "$t/vk.c" -lwayland-client -lxkbcommon || exit 1; rm -r "$t"
fi
rm -f "$OUT/keys"; mkfifo "$OUT/keys"; "$KEYS" "$OUT/keys" 2>>"$OUT/cage.log" & exec 7<>"$OUT/keys"
down() { echo "down $1" >&7; }; up() { echo "up $1" >&7; }
declare -A CODE=([esc]=1 [enter]=28 [space]=57 [w]=17 [a]=30 [s]=31 [d]=32 [e]=18 [f]=33 [q]=16 [up]=103 [down]=108 [left]=105 [right]=106 [tab]=15 [shift]=42)
key() { for k; do down "${CODE[$k]}"; sleep "${HOLD:-.12}"; up "${CODE[$k]}"; sleep .3; done; }
# the game notices the pointer at its second move
click() { echo "x $(($1 - 5)) y $2" >&7; sleep .2; echo "x $1 y $2" >&7; sleep .6; down 272; sleep .15; up 272; }
# MangoHud logs by its own timer (a game with two graphics instances does not answer on its control socket): from LOG_FROM
# seconds after the first picture, long enough. `measure` notes which part of it counts and waits for the file.
measure() {
  local late=$((SECONDS - began - LOG_FROM)); [ $late -lt 2 ] && sleep $((2 - late))
  date +%s.%N > "$OUT/from"; sleep "$SECS"; date +%s.%N > "$OUT/to"
  for _ in $(seq 60); do ls "$OUT"/*_summary.csv >/dev/null 2>&1 && break; sleep 1; done
}
where() { cat "/proc/$pid/cgroup"; cat "/sys/fs/cgroup$(cut -d: -f3 "/proc/$pid/cgroup")/cpuset.cpus.effective"; grep -h Cpus_allowed_list /proc/$pid/task/*/status 2>/dev/null | sort | uniq -c; gamemoded -s; }
# the way into the scene: a file with the calls above and plain bash, `alive` while the game runs
alive() { [ -d "/proc/$pid" ]; }
alive && . "${STEPS:-$M/packaging/mesmer-mode/bench/scene.steps}"
alive && kill "$pid"; for _ in $(seq 20); do kill -0 $game 2>/dev/null || break; sleep .5; done
kill $game 2>/dev/null; [ -z "${desk:-}" ] || { kill "$desk"; wait "$desk"; } 2>/dev/null; kill "$(cat "$OUT/screen.pid")" 2>/dev/null; wait $cage 2>/dev/null
