#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Crate resource limits (memory, CPU quota, tasks): a program over its memory limit is stopped, one under it runs,
# too many threads are refused, and a bad limit value is refused. Bounded allocations only (at most 700 MiB); runs
# through a private settings folder and a test-only app name. Written with AI assistance (Claude).
set -u
HERE=$(cd "$(dirname "$0")/.." && pwd)
D=$(mktemp -d /tmp/crate-limits.XXXXXX)
trap 'rm -rf -- "$D"' EXIT
export XDG_CONFIG_HOME="$D/cfg" XDG_DATA_HOME="$D/data"
CRATE="python3 -I $HERE/crate"
rc=0
ok()   { echo "PASS: $1"; }
bad()  { echo "FAIL: $1"; rc=1; }
$CRATE set limtest mem 200M >/dev/null && $CRATE set limtest cpu 400 >/dev/null && $CRATE set limtest tasks 30 >/dev/null || bad "could not save limits"
$CRATE show limtest | grep -q 'memory 200M, cpu 400%, tasks 30' && ok "settings saved and shown" || bad "settings not shown"
$CRATE set limtest mem 16X >/dev/null 2>&1 && bad "a bad memory value was accepted" || ok "bad memory value 16X refused"
$CRATE set limtest cpu fast >/dev/null 2>&1 && bad "a bad cpu value was accepted" || ok "bad cpu value refused"

# 1. over the memory limit (200 MiB cap, 600 MiB touched): must be stopped
out=$($CRATE run --yes --id limtest -- python3 -I -c 'b = b"x" * (600 * 1024 * 1024); print("ALLOC_OK", len(b))' 2>"$D/err1")
code=$?
# killed by the scope, and not because the program itself failed. 137: the kernel's SIGKILL ended the program and the box said
# so. 143: systemd, told of the kernel's kill, ended the rest of the scope (SIGTERM) before the box could.
if { [ "$code" -eq 137 ] || [ "$code" -eq 143 ]; } && [ -z "$out" ] && ! grep -q 'Error' "$D/err1"; then ok "over the memory limit: killed by the scope (exit $code)"
else bad "over the memory limit: not killed by the scope (exit $code, out: $out, err: $(tail -2 "$D/err1"))"; fi

# 2. under the memory limit (100 MiB): must run
out=$($CRATE run --yes --id limtest -- python3 -I -c 'b = b"x" * (100 * 1024 * 1024); print("ALLOC_OK", len(b))' 2>"$D/err2")
echo "$out" | grep -q 'ALLOC_OK' && ok "under the memory limit: runs" || bad "under the memory limit: did not run ($(tail -2 "$D/err2"))"

# 3. too many threads (limit 30 tasks, 80 threads asked): must be refused by the limit
out=$($CRATE run --yes --id limtest -- python3 -I -c '
import threading, time
ok = 0
try:
    ts = [threading.Thread(target=time.sleep, args=(3,)) for _ in range(80)]
    for t in ts: t.start(); ok += 1
except RuntimeError:
    print("THREAD_REFUSED", ok)
else:
    print("THREADS_ALL_STARTED", ok)
' 2>"$D/err3")
echo "$out" | grep -q 'THREAD_REFUSED' && ok "too many tasks: refused by the limit ($(echo "$out" | tail -1))" \
  || bad "too many tasks: not refused ($out)"

# 4. no limits at all: the plain start still works
$CRATE set limtest mem off >/dev/null; $CRATE set limtest cpu off >/dev/null; $CRATE set limtest tasks off >/dev/null
out=$($CRATE run --yes --id limtest -- python3 -I -c 'print("PLAIN_OK")' 2>"$D/err4")
echo "$out" | grep -q PLAIN_OK && ok "limits off: plain start works" || bad "limits off: plain start failed ($(tail -2 "$D/err4"))"
# 5. the scope really carries the CPU quota and the task cap (read from systemd while the program runs)
$CRATE set limtest mem 200M >/dev/null; $CRATE set limtest cpu 400 >/dev/null; $CRATE set limtest tasks 30 >/dev/null
$CRATE run --yes --id limtest -- python3 -I -c 'import time; time.sleep(4)' 2>/dev/null &
sleep 2
unit=$(systemctl --user list-units 'crate-limtest-*' --state=running --no-legend 2>/dev/null | awk '{print $1}' | head -1)
if [ -n "$unit" ]; then
  props=$(systemctl --user show "$unit" -p CPUQuotaPerSecUSec -p TasksMax -p MemoryMax -p MemorySwapMax 2>/dev/null)
  echo "$props" | grep -q 'CPUQuotaPerSecUSec=4s' && echo "$props" | grep -q 'TasksMax=30' \
    && echo "$props" | grep -q 'MemoryMax=209715200' && echo "$props" | grep -q 'MemorySwapMax=0' \
    && ok "running scope has CPU 400%, 30 tasks, 200 MiB, no swap" || bad "scope properties wrong: $props"
else bad "no scope found while the program runs"; fi
wait
exit $rc
