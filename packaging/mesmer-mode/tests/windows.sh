#!/bin/bash
# tests/windows.sh MESMER-MODE COSMIC-COMP OUT : Mesmer Mode hears from the compositor which window is a game. Small windows (mpv) with the
# names of games and of other programs, in a cosmic-comp of its own on a screen nobody sees; the limits are real, for a few seconds
# at a time, on this computer's own app.slice. Start it as a unit of app.slice:
#   systemd-run --user --wait --pipe --collect --slice=app.slice bash tests/windows.sh …
set -u
here=$(dirname "$(readlink -f "$0")"); mode=$(readlink -f "$1"); comp=$(readlink -f "$2"); mkdir -p "$3"; out=$(readlink -f "$3"); rm -f "$out/desktop" "$out/screen"
M=$(readlink -f "$here/../../.."); ok=0; bad=0
check() { if [ "$2" = "$3" ]; then ok=$((ok+1)); echo "ok    $1: $2"; else bad=$((bad+1)); echo "WRONG $1: $2, expected $3"; fi; }
systemctl --user -q is-active mesmer-mode && { echo "Mesmer Mode runs here already"; exit 2; }
bash "$M/dist-local/tools/headless/run.sh" "$out/screen" > "$out/cage.log" 2>&1 & cage=$!
for _ in $(seq 50); do [ -s "$out/screen" ] && break; sleep .1; done
bash "$here/../bench/desktop.sh" "$comp" "$(cat "$out/screen")" "$out" & desk=$!
for _ in $(seq 300); do [ -s "$out/desktop" ] && break; sleep .1; done
{ read -r W; read -r X; read -r BUS; } < "$out/desktop"
quit() { for u in $(systemctl --user list-units --plain --no-legend 'mm-window-*' | awk '{print $1}'); do systemctl --user stop "$u"; done; systemctl --user stop mesmer-mode 2>/dev/null; kill $desk; wait $desk; kill "$(cat "$out/screen.pid")"; wait $cage; }
trap quit EXIT
serve() { systemd-run --user -q --unit=mesmer-mode --slice=session.slice -p Type=dbus -p BusName=net.mesmerize.MesmerMode1 -p Restart=on-failure -p RestartSec=1 \
  --setenv=XDG_CONFIG_HOME="$out/own/config" --setenv=XDG_STATE_HOME="$out/own/state" \
  -p ExecStopPost="$mode put-back" "$mode" service --compositor "$BUS"; }
U=$(systemctl --user show -p ControlGroup --value -- -.slice); G=/sys/fs/cgroup${U%/}
all=$(cat "$G/app.slice/cpuset.cpus.effective"); cache=$(cat /sys/devices/system/cpu/cpu0/cache/index3/shared_cpu_list)
others() { [ "$(cat "$G/app.slice/cpuset.cpus.effective")" = "$all" ] && echo all || echo limited; }
games() { ls "$G/mesmer.slice/mesmer-game.slice" 2>/dev/null | grep -c '\.scope$'; }
in_game() { grep -q mesmer-game.slice "/proc/$(pidof_ "$1")/cgroup" && echo yes || echo no; }
pidof_() { pgrep -n -f -- "--title=mm-$1( |$)"; }
# how long until it is so, in ms; at most 9 s
until_() { local t=$(date +%s%N); while [ "$(others)" != "$1" ]; do [ $(($(date +%s%N) - t)) -gt 9000000000 ] && { echo never; return; }; sleep .005; done; echo $((($(date +%s%N) - t) / 1000000)); }
between() { [ "$1" != never ] && [ "$1" -ge "$2" ] && [ "$1" -le "$3" ] && echo "in time" || echo "$1 ms"; }
# window NAME APPID [wayland|x11]: a window, started by a helper that stays, in a unit of its own
window() { local e=(--setenv=WAYLAND_DISPLAY="$W") v=(mpv --no-config --really-quiet --idle --force-window=yes --ao=null --vo=wlshm --wayland-app-id="$2" "--title=mm-$1")
  # ffplay, because mpv is always called mpv on X11
  [ "${3:-}" = x11 ] && { e=(--setenv=DISPLAY="$X" --setenv=WAYLAND_DISPLAY= --setenv=SDL_VIDEODRIVER=x11 --setenv=SDL_VIDEO_X11_WMCLASS="$2" --setenv=SDL_APP_ID="$2"); v=(ffplay -loglevel error -f lavfi -i testsrc=size=320x200:rate=5 -window_title "--title=mm-$1"); }
  systemd-run --user -q --collect --unit="mm-window-$1" --slice=app.slice "${e[@]}" bash -c '"$@" & wait' - "${v[@]}"; }
shut() { systemctl --user stop "mm-window-$1" 2>/dev/null; kill "$(pidof_ "$1")" 2>/dev/null; }
told() { DBUS_SESSION_BUS_ADDRESS=$BUS busctl --user --json=short get-property com.system76.CosmicComp /net/mesmerize/Games1 net.mesmerize.Games1 Windows; }

chosen() { busctl --user call net.mesmerize.MesmerMode1 /net/mesmerize/MesmerMode1 net.mesmerize.MesmerMode1 "$@" > /dev/null; }
now_() { cat "$G/app.slice/cpuset.cpus.effective"; }
rm -rf "$out/own"; serve; sleep 1
echo "== windows that are no games"
for app in firefox UnrealEditor mpv steam; do window n "$app"; sleep 1.5; check "$app in front" "$(told | grep -o '"data":.*') $(others)" '"data":[]} all'; shut n; sleep .3; done
echo "== a game on Wayland"
window a steam_app_1; ms=$(until_ limited); echo "      limited $ms ms after the start"; check "limited" "$(between "$ms" 0 3000)" "in time"
check "told" "$(told | grep -o '"steam_app_1",true')" '"steam_app_1",true'
check "the game and its helper moved" "$(wc -l < "$(ls -d "$G"/mesmer.slice/mesmer-game.slice/*.scope | head -1)/cgroup.procs")" 2
check "its cores" "$(cat "$G"/mesmer.slice/mesmer-game.slice/*.scope/cpuset.cpus.effective)" "$cache"
"$mode" status
echo "== looking at something else"
window n firefox; sleep 1; check "still limited after a second" "$(others)" limited; ms=$(until_ all); echo "      all cores after another $ms ms"; check "given back after five seconds" "$(between "$ms" 3000 5500)" "in time"
check "the game keeps its own" "$(cat "$G"/mesmer.slice/mesmer-game.slice/*.scope/cpuset.cpus.effective)" "$cache"
shut n; ms=$(until_ limited); echo "      back in the game: limited after $ms ms"; check "at once" "$(between "$ms" 0 600)" "in time"
echo "== a second game, and the first one ends"
window b some-game.exe; sleep 1.5; check "two groups" "$(games)" 2; check "limited" "$(others)" limited; shut a; sleep 1; check "one is left" "$(games)" 1; check "limited" "$(others)" limited
echo "== kill -9 Mesmer Mode with a game in front"
kill -9 "$(systemctl --user show mesmer-mode -p MainPID --value)"; ms=$(until_ all); check "cores are back" "$(between "$ms" 0 1000)" "in time"
ms=$(until_ limited); echo "      it runs again and limits again after $ms ms"; check "it goes on" "$(between "$ms" 0 4000)" "in time"
kill -9 "$(pidof_ b)"; ms=$(until_ all); echo "      kill -9 the game: $ms ms"; check "at once when the last game ends" "$(between "$ms" 0 1000)" "in time"; shut b
echo "== on XWayland"
window c steam_app_2 x11; ms=$(until_ limited); echo "      limited $ms ms after the start"; check "limited" "$(between "$ms" 0 3000)" "in time"; check "it moved" "$(in_game c)" yes
shut c; ms=$(until_ all); check "back" "$(between "$ms" 0 1000)" "in time"
echo "== another choice, while the game is in front"
fast=$(cat "$(for c in /sys/devices/system/cpu/cpu[0-9]*; do echo "$c/cache/index3/shared_cpu_list"; done | xargs grep -Lx "$cache" | head -1)")
own() { cat "$G"/mesmer.slice/mesmer-game.slice/*.scope/cpuset.cpus.effective; }
window e steam_app_5; until_ limited > /dev/null; check "automatic" "$(own) $(now_)" "$cache $fast"
chosen Choose ss steam_app_5 fast; check "fast cores" "$(own) $(now_)" "$fast $cache"
chosen Choose ss steam_app_5 all; check "all cores" "$(own) $(now_)" "$all $all"
chosen Choose ss steam_app_5 cache; check "big cache" "$(own) $(now_)" "$cache $fast"
chosen Switch b false; check "Mesmer Mode off" "$(own) $(now_)" "$all $all"
shut e; sleep .5; window f steam_app_6; sleep 1.5; check "off: the next game is left alone" "$(in_game f) $(others)" "no all"
chosen Switch b true; check "on again: that one too" "$(in_game f) $(own) $(now_)" "yes $cache $fast"; shut f; until_ all > /dev/null
check "kept" "$(tr -d ' \n' < "$out/own/config/mesmer-mode/settings.json")" '{"on":true,"cores":{"steam_app_5":"cache"}}'
check "the list of games" "$(grep -c '"name"' "$out/own/state/mesmer-mode/games.json")" 5
echo "== the choice for the refresh rate, read by the compositor while the window is open"
H=${W%/run/*}/.config/cosmic/net.mesmerize.Display/v1; mkdir -p "$H"
window g firefox; sleep 1.5; check "no game" "$(told | grep -c firefox)" 0; echo '{"firefox": true}' > "$H/vrr_apps"; sleep 1; check "chosen" "$(told | grep -c firefox)" 1
echo '{}' > "$H/vrr_apps"; sleep 1; check "taken back" "$(told | grep -c firefox)" 0; shut g; until_ all > /dev/null
echo "== a publisher's launcher, then its game"
window l steam_app_3-launcher; sleep 1.5; check "nobody is limited" "$(told | grep -o '"data":.*launcher.*true' | wc -l) $(others)" "1 all"; window d steam_app_3; check "its game" "$(between "$(until_ limited)" 0 3000)" "in time"; shut d; shut l
echo "== started by hand, under a name nobody knows"
until_ all > /dev/null; systemd-run --user -q --collect --unit=mm-window-h --slice=app.slice --setenv=WAYLAND_DISPLAY="$W" "$mode" mpv --no-config --really-quiet --idle --force-window=yes --vo=wlshm --ao=null --wayland-app-id=unheard.of --title=mm-h
sleep 1.5; check "told" "$(told | grep -o '"unheard.of",true')" '"unheard.of",true'; check "limited" "$(others)" limited
window n firefox; sleep 7; check "in the back" "$(others)" all; shut n; shut h
echo; echo "$ok right, $bad wrong"; journalctl --user -u mesmer-mode --since "-3min" -o short-precise --no-pager > "$out/service.log"; [ "$bad" = 0 ]
