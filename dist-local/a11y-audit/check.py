#!/usr/bin/python3 -I
# SPDX-License-Identifier: GPL-3.0-only
"""Accessibility regression check for Mesmerize's desktop programs (run on every change to the desktop's interface).

    check.py [--live] [--target APP ...] [--wait SECONDS]

For each target program the AT-SPI tree is read (audit.py, read-only) and every control (switch, check, slider,
button, ...) must have an accessible name, so that a screen reader can say what it is. Exit codes:
  0  every target was read and every control is named
  1  a control has no name (the list says which: program, role, position in the tree)
  2  a target could not be read at all (it is not on the accessibility bus): NOT checked, which is not a pass
"""
import argparse, json, os, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
# Programs of the Mesmerize desktop that show controls to the accessibility bus when they run.
DEFAULT_TARGETS = ["mesmer-engine", "asscode-desktop", "mesmerize-widgets"]


def audit(app, wait):
    with tempfile.TemporaryDirectory(prefix="a11y-check-") as tmp:
        out = os.path.join(tmp, "controls.json")
        result = subprocess.run([sys.executable, "-I", os.path.join(HERE, "audit.py"), "--app", app, "--out", out,
                                 "--wait", str(wait)], capture_output=True, text=True, timeout=wait + 60)
        if result.returncode != 0 or not os.path.exists(out):
            return None, (result.stderr or result.stdout).strip()
        with open(out, encoding="utf-8") as handle:
            return json.load(handle), ""


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--target", action="append")
    parser.add_argument("--wait", type=float, default=4)
    parser.add_argument("--json", help="also write the whole report here")
    args = parser.parse_args()
    targets = args.target or DEFAULT_TARGETS
    worst, report = 0, {}
    for app in targets:
        data, why = audit(app, args.wait)
        if data is None:
            report[app] = {"status": "NOT CHECKED", "why": why}
            worst = max(worst, 2)
            print(f"NOT CHECKED  {app}: {why}")
            continue
        unnamed = data["missing_name"]
        if not data["controls"]:
            # Read, but nothing to read: the program shows no controls to the bus. That is not a pass.
            report[app] = {"status": "NOT CHECKED", "why": "no controls exposed on the accessibility bus"}
            worst = max(worst, 2)
            print(f"NOT CHECKED  {app}: no controls exposed on the accessibility bus")
            continue
        report[app] = {"status": "FAIL" if unnamed else "PASS", "controls": len(data["controls"]),
                       "unnamed": [{"role": c["role"], "states": c["states"], "depth": c["path_depth"]} for c in unnamed]}
        print(f"{'FAIL' if unnamed else 'PASS'}         {app}: {len(data['controls'])} controls, {len(unnamed)} without a name")
        for c in unnamed:
            print(f"    no name: {c['role']} (states: {', '.join(c['states'])})")
        if unnamed:
            worst = max(worst, 1)
    if args.json:
        with open(args.json, "w", encoding="utf-8") as handle:
            json.dump(report, handle, indent=1)
    return worst


if __name__ == "__main__":
    sys.exit(main())
