# the widgets under Mesmerize's own process protection: the real session program (its test build: SESSION, FAKE for every other part)
# with the real widgets. SESSION=... FAKE=... bench.sh OUT session.sh
T=$M/widgets/frontend/tests
python3 "$T/stage.py" "$S/stage" & st=$!; for i in {1..50}; do [ -s "$S/stage/env" ] && break; sleep .1; done; . "$S/stage/env"
export MESMERIZE_WIDGETS_NATIVE=$MW LANG=en_US.UTF-8; D=$S/session; mkdir -p "$D/bin" "$D/behave" "$D/state" "$XDG_CONFIG_HOME/mesmerize"
echo '{"version": 1, "widgets": [{"id": "clock-1", "kind": "clock", "screen": 0, "anchor": "top left", "x": 40, "y": 40, "w": 300, "h": 140}]}' > "$XDG_CONFIG_HOME/mesmerize/widgets.json"
for name in fake-comp cosmic-{settings-daemon,notifications,panel,app-library,launcher,workspaces,osd,osk,bg,greeter,files-applet,idle}; do ln -s "$FAKE" "$D/bin/$name"; done
export -p > "$D/env"          # the session gives its parts a compositor of its own (a stand-in); the widgets need the real one
printf '#!/bin/bash\n. "%s"\nexec /usr/bin/python3 -I "%s" "$@"\n' "$D/env" "$M/widgets/frontend/mesmerize-widgets" > "$D/bin/mesmerize-widgets"; chmod +x "$D/bin/mesmerize-widgets"
widgets="python3 -I $M/widgets/frontend/mesmerize-widgets"; bad=0
is() { [ "$2" = "$3" ] && echo "ok    $1" || { echo "WRONG $1: $2, not $3"; bad=1; }; }
$widgets protected; is "nobody protects them yet" $? 1
PATH=$D/bin:/usr/bin FAULT_DIR=$D XDG_STATE_HOME=$D/state NO_COLOR=1 "$SESSION" fake-comp > "$OUT/session.log" 2>&1 & c=$!
part() { busctl --user call net.mesmerize.Recovery1 /net/mesmerize/Recovery1 net.mesmerize.Recovery1 Ledger --json=short | python3 -c 'import json,sys
one = next(one for one in json.loads(json.load(sys.stdin)["data"][0])["services"] if one["id"] == "mesmerize-widgets"); print(one["pid"], one["phase"], one["health"])'; }
healthy() { for i in {1..600}; do said=$(part 2>/dev/null); [[ $said == *"ready healthy" ]] && [ "${said%% *}" != "${1:-}" ] && break; sleep .2; done; is "$2" "${said#* }$([ "${said%% *}" = "${1:-}" ] && echo ", but the old one")" "ready healthy"; is "... the clock is there" "$(for i in {1..50}; do a=$(eww --config "$M/widgets/eww" active-windows 2>/dev/null); [ "$a" ] && break; sleep .1; done; echo "$a")" "clock-1: clock"; sleep 1; is "... one eww" "$(pgrep -c -x eww)" 1; }
healthy "" "started by the session"
$widgets protected; is "they are protected, so systemd leaves them alone" $? 0
old=${said%% *}; kill -9 $old; t=$(date +%s%N); healthy $old "killed and back"; echo "      after $((($(date +%s%N) - t) / 1000000)) ms"
old=${said%% *}; kill -STOP $old; t=$SECONDS; healthy $old "frozen, noticed and back"; echo "      after $((SECONDS - t)) s"
kill $c; wait $c 2>/dev/null; sleep 1; is "the session ends: nothing left" "$(pgrep -c -x eww)" 0
kill $st; exit $bad
