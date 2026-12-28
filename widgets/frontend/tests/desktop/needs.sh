# how much room each widget's content needs, at the catalog's text size: LONG=1 bench.sh OUT needs.sh
T=$M/widgets/frontend/tests
python3 "$T/stage.py" "$S/stage" & st=$!; for i in {1..50}; do [ -s "$S/stage/env" ] && break; sleep .1; done; . "$S/stage/env"
export MESMERIZE_WIDGETS_NATIVE=$MW LANG=en_US.UTF-8 VOLUME=1.0; mkdir -p "$XDG_CONFIG_HOME/mesmerize"; echo "40.0 -75.0" > "$XDG_CONFIG_HOME/mesmerize/weather-location"
python3 "$T/desktop/needs.py"; r=$?; kill $st; exit $r
