#!/bin/bash
# what runs in the private desktop of run.sh. Env: PW PH SC, BIN (cosmic-settings), KIND (for stand-in.py)
O=$(cosmic-randr list --kdl | grep -oE '^output "[^"]+"' | cut -d'"' -f2 | head -1); cosmic-randr mode "$O" "$PW" "$PH" --scale "$SC"
[ "$KIND" = missing ] || { /usr/bin/python3 -I "$HERE/stand-in.py" "$OUT/told" $KIND & sleep .7; }
exec env LANG=en_US.UTF-8 LANGUAGE=en "$BIN" "${SHOWN:-games}"
