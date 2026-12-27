#!/bin/bash
# Mesmerize health check after a boot or login: run it after installing a build
# and rebooting. Read-only. The first part is the owner's method:
#   journalctl -b -p 3     errors (priority 3 and worse) since this boot; no sudo
#                          needed for a user in the wheel/adm group
# then the error record across boots (scripts/boot-errors.py), the recovery ledger, failed units, units systemd dropped to break an
# ordering cycle, and core dumps since boot.
# Usage: scripts/boot-check.sh [-b N]   (N as in journalctl: 0 this boot, -1 the one before)
set -u
if [ -z "${MESMERIZE_ALIVE:-}" ]; then     # never silent, also when only this file was copied somewhere
  for s in "$(dirname "$0")/step" "$HOME/Documents/Mesmerize/scripts/step" /usr/bin/mesmerize-step; do
    [ ! -x "$s" ] || MESMERIZE_ALIVE=1 exec "$s" --verbose "Checking this boot" -- bash "$0" "$@"
  done
fi
boot=0; [ "${1:-}" = -b ] && boot=$2
echo "== errors this boot (journalctl -b $boot -p 3)"
# the same line again and again is shown once, with how often it came; nothing is left out
journalctl -b "$boot" -p 3 --no-pager | awk '
  function out() { if (n) print line (n > 1 ? "   (" n " times in a row)" : "") }
  { key = $0; sub(/^[A-Z][a-z][a-z] +[0-9]+ [0-9:]+ /, "", key)
    if (n && key == last) { n++; next }
    out(); line = $0; last = key; n = 1 }
  END { out() }'
[ "$boot" = 0 ] || exit 0
echo; echo "== error record (which lines are new, which keep coming back)"
errors="$(dirname "$0")/boot-errors.py"   # beside this script, or in the repository when only this file was copied
[ -f "$errors" ] || errors="$HOME/Documents/Mesmerize/scripts/boot-errors.py"
if [ -f "$errors" ]; then python3 -B "$errors"; else echo "boot-errors.py not found; run this from the repository"; fi
echo; echo "== session"
pacman -Q mesmerize-cosmic-session 2>/dev/null || pacman -Q cosmic-session
ps -C cosmic-comp -o pid=,etimes=,args= | cut -c1-120
echo; echo "== recovery ledger"
python3 - <<'PY'
import json, os
p = os.path.expanduser("~/.local/state/mesmerize/recovery/ledger.json")
try:
    d = json.load(open(p))
except OSError as e:
    print("no ledger:", e); raise SystemExit
for s in d["services"]:
    flag = "" if (s["failures_this_session"] == 0 and s["health"] != "degraded"
                  and s["phase"] in ("ready", "idle", "finished", "stopped")) else "   <-- look"
    print(f'{s["id"]:24} {s["phase"]:10} {s["health"]:11} failures {s["failures_this_session"]}{flag}')
print("failure records kept:", len(d["history"]))
for r in d["history"][-10:]:
    print("  ", json.dumps(r)[:300])
PY
echo; echo "== failed units"
systemctl --failed --no-pager --no-legend; systemctl --user --failed --no-pager --no-legend
echo; echo "== units dropped to break an ordering cycle"
journalctl -b --no-pager | grep 'deleted to break ordering cycle' | cut -c1-220
echo; echo "== core dumps since boot"
coredumpctl list --since "$(uptime -s)" --no-pager 2>&1 | tail -n +1 | tail -10
