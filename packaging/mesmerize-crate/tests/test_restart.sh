#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Crate restart test: a running copy of a program is stopped before the boxed copy starts; another program is left alone.
# Uses only process IDs this script started (no name matching). Run on the desktop (needs bwrap).
# Written with AI assistance (Claude).
set -u
CRATE=${CRATE:-crate}
D=$(mktemp -d /tmp/crate-restart.XXXXXX)
cp /usr/bin/sleep "$D/dummy"
# the dummy is a new program file, so crate asks for its approval first: approve it in a throwaway config folder
CRATE_FILE=$(readlink -f "$(command -v "$CRATE")")
DIG=$(python3 -I -c 'import importlib.machinery as m, importlib.util as u, sys
s = u.spec_from_loader("crate", m.SourceFileLoader("crate", sys.argv[1])); c = u.module_from_spec(s); s.loader.exec_module(c)
print(c.fingerprint(c.analyse(sys.argv[2])[0]))' "$CRATE_FILE" "$D/dummy")
mkdir -p "$D/cfg/mesmerize/crates"
printf 'net = "off"\ndbus = "off"\napproved = "%s"\n' "$DIG" > "$D/cfg/mesmerize/crates/dummy.toml"
export XDG_CONFIG_HOME="$D/cfg"
"$D/dummy" 400 & OLD=$!
python3 -c 'import time; time.sleep(400)' & BYSTANDER=$!
sleep 1
echo "before: old copy $OLD, bystander $BYSTANDER"
"$CRATE" run -- "$D/dummy" 30 > "$D/crate.log" 2>&1 &
CR=$!
sleep 4
fail=0
if kill -0 "$OLD" 2>/dev/null; then echo "FAIL: old copy still running"; fail=1; else echo "PASS: old copy stopped"; fi
if kill -0 "$BYSTANDER" 2>/dev/null; then echo "PASS: unrelated python process left alone"; else echo "FAIL: unrelated process was stopped"; fail=1; fi
NEW=""
for p in $(ps -o pid= --ppid "$CR" 2>/dev/null); do NEW=$p; done
for p in /proc/[0-9]*; do
  pid=${p#/proc/}
  [ "$(readlink -f "$p/exe" 2>/dev/null)" = "$(readlink -f "$D/dummy")" ] && NEW=$pid
done
if [ -n "$NEW" ] && [ "$NEW" != "$OLD" ]; then echo "PASS: new copy running as pid $NEW"; else echo "FAIL: no new copy found"; fail=1; fi
cat "$D/crate.log"
kill "$BYSTANDER" 2>/dev/null; [ -n "$NEW" ] && kill "$NEW" 2>/dev/null
wait "$CR" 2>/dev/null; wait "$OLD" 2>/dev/null
rm -rf "$D"
exit $fail
