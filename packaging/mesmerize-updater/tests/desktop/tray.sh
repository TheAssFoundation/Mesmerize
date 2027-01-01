#!/bin/bash
# The icon in the real panel and the real notification, in the invisible private desktop (with run.sh: CLIENT=tray.sh SECS=100
# NT=170). An icon when there is nothing to do, another when updates are there, told once, a click opens the window.
O=$(cosmic-randr list --kdl | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1); cosmic-randr mode "$O" $PW $PH --scale $SC
pic() { $SHOT $OUT/$1.ppm > /dev/null; }; say() { echo "$*" >> $OUT/result.txt; }
e() { MZ_PRIVATE_BUS=1 $EIKEYS "$@" >> $OUT/ei.log 2>&1; }
windows() { pgrep -fc "^$APP\$"; }
for k in none ready; do mkdir -p $HOME/.local/share/icons/hicolor/{symbolic,scalable}/apps; cp $REPO/data/icons/mesmerize-update-$k-symbolic.svg $HOME/.local/share/icons/hicolor/symbolic/apps/; cp $REPO/data/icons/mesmerize-update-$k.svg $HOME/.local/share/icons/hicolor/scalable/apps/; done
for b in flatpak paru yay pacman systemd-run pkexec; do printf '#!/bin/sh\necho "%s $*" >> %s/asked.log\n' $b $OUT > $S/bin/$b; done; chmod +x $S/bin/*
real=$(command -v notify-send); printf '#!/bin/sh\necho told >> %s/told.log\nexec %s "$@"\n' $OUT $real > $S/bin/notify-send; chmod +x $S/bin/notify-send
export MESMERIZE_UPDATER_RECORDS=$XDG_RUNTIME_DIR/records; R="python3 $REPO/tests/desktop/records.py $MESMERIZE_UPDATER_RECORDS"; $R none
cosmic-bg > $OUT/bg.log 2>&1 & cosmic-notifications > $OUT/notif.log 2>&1 & cosmic-panel > $OUT/panel.log 2>&1 & sleep 7
"$APP" --tray > $OUT/tray.log 2>&1 & t=$!; sleep 4; pic tray-none
busctl --user --no-pager list | grep -i StatusNotifier >> $OUT/result.txt
$R ready; sleep 42; pic tray-ready; say "told: $(wc -l < $OUT/told.log 2>/dev/null) (1 is right)"
sleep 22; say "told after another round: $(wc -l < $OUT/told.log)"
W=$(python3 -c "print(round($PW/$SC))"); : > $OUT/asked.log
if [ -n "$ICON" ]; then
  say "windows before: $(windows)"; e move ${ICON/,/ } wait .3 press release; sleep 3; pic tray-click; say "windows after a click on the icon: $(windows)"; pkill -xf "$APP"; sleep 1
fi
if [ -n "$CARD" ]; then
  rm -f $OUT/told.log; kill $t; find $HOME -name told -delete; "$APP" --tray >> $OUT/tray.log 2>&1 & t=$!; for _ in $(seq 400); do [ -s $OUT/told.log ] && break; sleep .1; done; sleep 1; pic card; e move ${CARD/,/ } wait .3 press release; sleep 3; pic card-click; say "windows after a click on the notice: $(windows)"
fi
kill -0 $t && say "the icon's program lives"; kill $t; echo > $OUT/finished; sleep 300
