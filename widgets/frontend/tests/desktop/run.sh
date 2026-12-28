#!/bin/bash
# inside bench.sh: the pretend services, then the scenario
[ -n "${SCALE:-}" ] && [ "$SCALE" != 1 ] && { o=$(cosmic-randr list --kdl | sed -n 's/^output "\([^"]*\)".*/\1/p' | head -1); cosmic-randr mode "$o" "$W" "$H" --scale "$SCALE"; sleep 2; }
T=$M/widgets/frontend/tests
python3 "$T/stage.py" "$S/stage" & st=$!; for i in {1..50}; do [ -s "$S/stage/env" ] && break; sleep .1; done; . "$S/stage/env"
export MESMERIZE_WIDGETS_NATIVE=$MW LANG=en_US.UTF-8; mkdir -p "$XDG_CONFIG_HOME/mesmerize"; echo "40.0 -75.0" > "$XDG_CONFIG_HOME/mesmerize/weather-location"
rm -f "$OUT"/{edit,watch}.log; python3 "$T/desktop/${1:-scenario}.py"; kill $st
