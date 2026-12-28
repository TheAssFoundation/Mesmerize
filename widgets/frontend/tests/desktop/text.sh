# the system's text made twice as large while the widgets are there, and back: they grow, make room, and return. bench.sh OUT text.sh
T=$M/widgets/frontend/tests
python3 "$T/stage.py" "$S/stage" & st=$!; for i in {1..50}; do [ -s "$S/stage/env" ] && break; sleep .1; done; . "$S/stage/env"
export MESMERIZE_WIDGETS_NATIVE=$MW LANG=en_US.UTF-8 GSETTINGS_BACKEND=keyfile; unset MESMERIZE_WIDGETS_TEXT
mkdir -p "$XDG_CONFIG_HOME/mesmerize"; echo "40.0 -75.0" > "$XDG_CONFIG_HOME/mesmerize/weather-location"
# a person's own layout: three widgets under each other on the right
cat > "$XDG_CONFIG_HOME/mesmerize/widgets.json" <<'J'
{"version": 1, "widgets": [
 {"id": "calendar-1", "kind": "calendar", "screen": 0, "anchor": "top right", "x": 28, "y": 36, "w": 330, "h": 310},
 {"id": "weather-1", "kind": "weather", "screen": 0, "anchor": "bottom right", "x": 28, "y": 384, "w": 330, "h": 300},
 {"id": "controls-1", "kind": "controls", "screen": 0, "anchor": "bottom right", "x": 28, "y": 57, "w": 330, "h": 311}]}
J
face="org.gnome.desktop.interface text-scaling-factor"; program="python3 -I $M/widgets/frontend/mesmerize-widgets"
shot() { ffmpeg -v error -y -f x11grab -video_size ${W}x$H -draw_mouse 0 -i ":$XN" -frames:v 1 "$OUT/$1.png"; }
gsettings set $face 1.0; $program watch > "$OUT/watch.log" 2>&1 & w=$!; sleep 6; shot normal; before=$($program list | sed -n 2,4p)
sum=$(sha256sum "$XDG_CONFIG_HOME/mesmerize/widgets.json")
gsettings set $face 1.6; sleep 2; shot large; large=$($program list | sed -n 2,4p)
gsettings set $face 1.0; sleep 2; shot back; after=$($program list | sed -n 2,4p)
bad=0; check() { [ "$2" = "$3" ] && echo "ok    $1" || { echo "WRONG $1"; bad=1; }; }
printf '%s\n' "$before" "$large"
check "larger text made them grow" "$([ "$before" != "$large" ] && echo yes)" yes
check "back to normal, everything is where it was" "$after" "$before"
check "the layout file was not touched" "$(sha256sum "$XDG_CONFIG_HOME/mesmerize/widgets.json")" "$sum"
kill $w; wait $w; kill $st; exit $bad
