#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Crate phase 1 network test: runs probe_net.py boxed with the network off, then on, and checks the answers.
# Run on a machine with bwrap (the sandbox cannot nest bwrap). Not hostile code: the probe only tries to connect.
# Usage: test_network.sh [CRATE_PATH]   Writes the result to a new folder under /tmp (never overwrites).
# Written with AI assistance (Claude).
set -u
D=$(cd "$(dirname "$0")" && pwd); CRATE=${1:-$D/../crate}
OUT=$(mktemp -d /tmp/crate-net-test.XXXXXX); echo "results: $OUT"
export XDG_CONFIG_HOME="$OUT/cfg" XDG_DATA_HOME="$OUT/data"      # no settings of yours are read or changed
PORT=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()')
python3 -c "
import socket,time
s=socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR,1)
s.bind(('127.0.0.1',$PORT)); s.listen(5); time.sleep(60)" &
SRV=$!; sleep 1
fail=0
for net in off on; do
  # as text: the box has its own home folder and does not see this script's folder
  python3 -I "$CRATE" run --yes --net "$net" --id crate-probe -- python3 -I -c "$(cat "$D/probe_net.py")" "$PORT" > "$OUT/net-$net.txt" 2> "$OUT/net-$net.err"
  echo "--- network $net"; cat "$OUT/net-$net.txt"
done
kill "$SRV" 2>/dev/null; wait "$SRV" 2>/dev/null
# expected: off = every try FAILs, including the child and the loopback; on = the loopback OK (the internet may vary)
for net in off on; do n=$(grep -cE ": (OK|FAIL)" "$OUT/net-$net.txt"); [ "$n" -ge 7 ] || { echo "FAIL: the probe did not run with the network $net ($n answers of 7): $(tail -1 "$OUT/net-$net.err")"; fail=1; }; done
if grep -q ": OK" "$OUT/net-off.txt"; then echo "FAIL: something got out with the network off"; fail=1; else echo "PASS: nothing got out with the network off"; fi
if grep -q "loopback 127.0.0.1:.*OK" "$OUT/net-on.txt"; then echo "PASS: loopback works with the network on"; else echo "CHECK: loopback with the network on did not answer"; fail=1; fi
exit $fail
