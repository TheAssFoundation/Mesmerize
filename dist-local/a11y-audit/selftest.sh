#!/bin/bash
# selftest.sh: the checker must see the calibration window's unnamed switch and nothing else in it (nested session,
# private network). Exit 0 when it does, 1 when not. Needs: run-calibration.sh (its output is in /ram/a11y).
set -u
A=$(dirname "$(readlink -f "$0")")
"$A/run-calibration.sh" selftest >/dev/null 2>&1
python3 -I -c '
import json, sys
d = json.load(open("/ram/a11y/selftest/controls.json"))
unnamed = [c["role"] for c in d["missing_name"]]
kinds = sorted(c["role"] for c in d["controls"])
print("controls:", kinds, "unnamed:", unnamed)
sys.exit(0 if sorted(unnamed) == ["slider", "switch", "switch"] and "slider" in kinds and "button" in kinds else 1)'
