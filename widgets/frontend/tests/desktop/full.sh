# text far too large for the screen, every widget there, and a panel that comes late: none off the edge, none on another, the text as large
# as the system's, and a turn of the wheel brings up the rest. SCALES="3 4" bench.sh OUT full.sh
T=$M/widgets/frontend/tests
python3 "$T/stage.py" "$S/stage" & st=$!; for i in {1..50}; do [ -s "$S/stage/env" ] && break; sleep .1; done; . "$S/stage/env"
export MESMERIZE_WIDGETS_NATIVE=$MW LANG=en_US.UTF-8 GSETTINGS_BACKEND=keyfile LONG=${LONG:-1}; unset MESMERIZE_WIDGETS_TEXT
mkdir -p "$XDG_CONFIG_HOME/mesmerize"; echo "40.0 -75.0" > "$XDG_CONFIG_HOME/mesmerize/weather-location"
python3 "$T/desktop/full.py"; r=$?; kill $st; exit $r
