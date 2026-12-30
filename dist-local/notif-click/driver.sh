#!/bin/bash
# Client of nested-settings-test.sh for the notification click test (NCLK30). It runs inside the private nested
# session and starts: the notification daemon under test (NOTIF_BIN), then the scene of MODE:
#   focus  two test windows (the sending one first, a decoy second, so the decoy has the focus) and a notice from the
#          sending app (desktop entry mz.focustest); a left click on the notice should bring the sending window forward
#   arch   arch-update's notice (app name "Mesmerize Update", actions run and close); a left click should start the
#          update as the tray does: gio launch of arch-update.desktop. The terminal is a stub that only logs, so no
#          real update runs; the stub log says what would have started.
# Everything the test writes goes to OUT (set by the harness). Nothing of the owner's session is touched.
set -u
D=$(cd "$(dirname "$(readlink -f "$0")")" && pwd)
: "${OUT:?}" "${NOTIF_BIN:?}" "${MODE:=focus}"
mkdir -p "$OUT/stubs"
# stand-in for the terminal: logs the command it was given and runs nothing
printf '#!/bin/sh\necho "xdg-terminal-exec $*" >> "%s"\n' "$OUT/stub-calls.log" > "$OUT/stubs/xdg-terminal-exec"
chmod +x "$OUT/stubs/xdg-terminal-exec"
export PATH="$OUT/stubs:$PATH" GDK_BACKEND=wayland RUST_LOG=${RUST_LOG:-info}
{ echo "mode $MODE"; echo "daemon $NOTIF_BIN"; sha256sum "$NOTIF_BIN"; } > "$OUT/driver.log"

# a card stays for 60 s in this test (the daemon's default is 5 s): the private config of the daemon, not the owner's
mkdir -p "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicNotifications/v1"
printf 'Some(60000)' > "$XDG_CONFIG_HOME/cosmic/com.system76.CosmicNotifications/v1/max_timeout_normal"

"$NOTIF_BIN" > "$OUT/notifications.log" 2>&1 &
echo "daemon pid $!" >> "$OUT/driver.log"
sleep 3

case $MODE in
focus)
  python3 -I "$D/window.py" mz.focustest "$OUT/focus-target.log" > "$OUT/target.out" 2>&1 &
  sleep 3
  python3 -I "$D/window.py" mz.decoy "$OUT/focus-decoy.log" > "$OUT/decoy.out" 2>&1 &
  sleep 3
  notify-send -t 60000 -a "Focus test" -h string:desktop-entry:mz.focustest \
    "Focus test notice" "Left click this card: the test window must come forward" \
    > "$OUT/notice-focus.out" 2>&1 &
  echo "focus scene sent" >> "$OUT/driver.log"
  ;;
arch)
  notify-send -t 60000 -a "Mesmerize Update" "1 update available" -A run=Run -A close=Close \
    > "$OUT/notice-arch.out" 2>&1 &
  echo "arch notice sent, pid $!" >> "$OUT/driver.log"
  ;;
*)
  echo "unknown MODE $MODE" >> "$OUT/driver.log"
  ;;
esac
