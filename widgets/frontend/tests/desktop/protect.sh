# what keeps the widgets going: killed, frozen, eww frozen, eww killed, a second one. A small loop stands for whoever starts them again.
# bench.sh OUT protect.sh
T=$M/widgets/frontend/tests
python3 "$T/stage.py" "$S/stage" & st=$!; for i in {1..50}; do [ -s "$S/stage/env" ] && break; sleep .1; done; . "$S/stage/env"
export MESMERIZE_WIDGETS_NATIVE=$MW LANG=en_US.UTF-8 MESMERIZE_WIDGETS_BEAT=1; mkdir -p "$XDG_CONFIG_HOME/mesmerize"
file=$XDG_CONFIG_HOME/mesmerize/widgets.json; good='{"version": 1, "widgets": [{"id": "clock-1", "kind": "clock", "screen": 0, "anchor": "top left", "x": 40, "y": 40, "w": 300, "h": 140}]}'
echo "$good" > "$file"; bad=0
start() { python3 -I "$M/widgets/frontend/mesmerize-widgets" watch >> "$OUT/watch.log" 2>&1 & w=$!; }
is() { [ "$2" = "$3" ] && echo "ok    $1" || { echo "WRONG $1: $2, not $3"; bad=1; }; }
up() { for i in {1..60}; do e=$(pgrep -P $w -x eww) && eww --config "$M/widgets/eww" active-windows 2>/dev/null | grep -q clock-1 && break; sleep .2; done; is "$1: the clock is there" "$(eww --config "$M/widgets/eww" active-windows)" "clock-1: clock"; is "$1: one eww" "$(pgrep -c -x eww)" 1; }
ends() { t=$SECONDS; for i in {1..100}; do kill -0 $w 2>/dev/null && [ "$(ps -o stat= -p $w)" != Z ] || break; sleep .2; done; wait $w; r=$?; echo "      ended after $((SECONDS - t)) s with status $r"; sleep .3; is "$1: no eww left behind" "$(pgrep -c -x eww)" 0; }
: > "$OUT/watch.log"
start; up start
python3 -I "$M/widgets/frontend/mesmerize-widgets" watch 2>/dev/null; is "a second one steps aside" "$?" 0; up "after that"
kill -9 $w; ends killed; start; up "started again"
kill -STOP $e; ends "eww frozen"; is "... and it says so" "$(grep -c 'eww has stopped answering' "$OUT/watch.log")" 1; start; up "started again"
kill -9 $e; ends "eww killed"; start; up "started again"
rm "$file"; mkfifo "$file"; ends "the program frozen (its file never answers)"; is "... and it says where" "$(grep -c 'Timeout' "$OUT/watch.log")" 1
rm "$file"; echo "$good" > "$file"; start; up "started again"
kill $w; ends "asked to stop"; is "... which is no failure" "$r" 0
kill $st; exit $bad
