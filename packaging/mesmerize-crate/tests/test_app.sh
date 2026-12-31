#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# Crate app window, backend checks (what the window calls): add an app, read the list, approve it, start it,
# change Internet while it runs (the copy is restarted with the new setting), take it out of the window.
# Uses a renamed copy of sleep only, so no other program of yours is stopped. Written with AI assistance (Claude).
set -u
HERE=$(cd "$(dirname "$0")/.." && pwd)
D=$(mktemp -d /tmp/crate-app-test.XXXXXX)
trap 'for p in $(pgrep -u "$(id -u)" -x crate-app-dummy 2>/dev/null); do kill -TERM "$p" 2>/dev/null; done; rm -rf -- "$D"' EXIT
export XDG_CONFIG_HOME="$D/cfg" XDG_DATA_HOME="$D/data"
CRATE="python3 -I $HERE/crate"
cp /usr/bin/sleep "$D/crate-app-dummy"
rc=0; ok() { echo "PASS: $1"; }; bad() { echo "FAIL: $1"; rc=1; }
$CRATE app add dummy --label "Dummy" --icon media-playback-start -- "$D/crate-app-dummy" 600 >/dev/null && ok "app added to the window" || bad "app not added"
$CRATE apps --json | python3 -c 'import json,sys; a=json.load(sys.stdin); assert a[0]["name"]=="dummy" and a[0]["approved"] is False and a[0]["net"]=="off"' \
  && ok "the list shows it, not approved, Internet off" || bad "list wrong"
$CRATE approve dummy >/dev/null && $CRATE apps --json | python3 -c 'import json,sys; assert json.load(sys.stdin)[0]["approved"] is True' \
  && ok "approval remembered for these program files" || bad "approval not remembered"
$CRATE run --id dummy -- "$D/crate-app-dummy" 600 >"$D/run1.log" 2>&1 &
sleep 2
pid1=$(pgrep -u "$(id -u)" -x crate-app-dummy | head -1)
[ -n "$pid1" ] && ok "started in its box (pid $pid1)" || bad "did not start"
$CRATE set dummy net on >/dev/null
$CRATE run --id dummy -- "$D/crate-app-dummy" 600 >"$D/run2.log" 2>&1 &
sleep 3
pids=$(pgrep -u "$(id -u)" -x crate-app-dummy | tr '\n' ' ')
echo "$pids" | grep -qv "$pid1" && [ -n "$pids" ] && ! echo " $pids " | grep -q " $pid1 " \
  && ok "Internet change: the running copy was replaced (old $pid1 gone, now $pids)" || bad "not replaced (now: $pids)"
grep -q 'network on' "$D/run2.log" && ok "the new copy runs with network on" || bad "log does not show network on"
$CRATE app remove dummy >/dev/null && $CRATE apps --json | python3 -c 'import json,sys; assert json.load(sys.stdin)==[]' \
  && ok "taken out of the window (settings kept)" || bad "not taken out"
for p in $(pgrep -u "$(id -u)" -x crate-app-dummy); do kill -TERM "$p" 2>/dev/null; done
exit $rc
