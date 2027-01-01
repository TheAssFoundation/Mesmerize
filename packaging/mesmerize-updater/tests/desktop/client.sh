#!/bin/bash
# Inside the private desktop: one picture of every state. HOME and XDG_* are private here.
O=$(cosmic-randr list --kdl | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1); cosmic-randr mode "$O" $PW $PH --scale $SC
pic() { $SHOT $OUT/$1.ppm > /dev/null; }; say() { echo "$*" >> $OUT/result.txt; }
ffmpeg -nostdin -loglevel error -y -f lavfi -i "gradients=s=1920x1080:c0=0x1b6ca8:c1=0xe2793a:c2=0x3aa655:n=3:x0=0:y0=0:x1=1920:y1=1080" -frames:v 1 $OUT/wall.jpg
B=$XDG_CONFIG_HOME/cosmic/com.system76.CosmicBackground/v1; mkdir -p $B; echo true > $B/same-on-all
echo "(output: \"all\", source: Path(\"$OUT/wall.jpg\"), filter_by_theme: false, rotation_frequency: 300, filter_method: Lanczos, scaling_mode: Zoom, sampling_method: Alphanumeric)" > $B/all
echo false > $XDG_CONFIG_HOME/cosmic/com.system76.CosmicComp/v1/autotile
mkdir -p $HOME/.local/share/icons/hicolor; cosmic-bg > $OUT/bg.log 2>&1 &
# stand-ins: no list of apps from the network here, and a request that only notes what was asked
for b in flatpak paru yay pacman systemd-run; do printf '#!/bin/sh\necho "%s $*" >> %s/asked.log\n' $b $OUT > $S/bin/$b; done
printf '#!/bin/sh\necho "pkexec $*" >> %s/asked.log\n' $OUT > $S/bin/pkexec; chmod +x $S/bin/*
export MESMERIZE_UPDATER_RECORDS=$XDG_RUNTIME_DIR/records; R="python3 $REPO/tests/desktop/records.py $MESMERIZE_UPDATER_RECORDS"
e() { MZ_PRIVATE_BUS=1 $EIKEYS "$@" >> $OUT/ei.log 2>&1; }
sleep 3
$R none; "$APP" >> $OUT/app.log 2>&1 & app=$!; sleep 4; pic none
for st in ${STATES:-ready restart news removes blocked working done failed half offline}; do $R $st 420; sleep 2.6; pic $st; kill -0 $app && say "$st ok" || say "$st DIED"; done
if [ -n "$DETAILS" ]; then $R news; sleep 2.6; for _ in 1 2 3 4 5 6; do e key tab; done; e key enter; sleep 2.5; pic details; e key escape; fi
if [ -n "$KEYS" ]; then
  # Only the keyboard: Tab to the main button, Enter.
  $R ready; sleep 2.6; : > $OUT/asked.log; e key tab; sleep .3; pic key-1; e key tab key tab key tab key tab; sleep .3; pic key-5; e key enter; sleep 1.2; pic key-enter; sleep 1; cp $OUT/asked.log $OUT/asked-keys.log
  "$APP" >> $OUT/second.log 2>&1 & w=$!; sleep 2; kill -0 $w 2>/dev/null && say "second start: a second window" || say "second start: shows the first window"
fi
say "panics: $(grep -c panick $OUT/app.log)"; kill $app; echo > $OUT/finished; sleep 300
