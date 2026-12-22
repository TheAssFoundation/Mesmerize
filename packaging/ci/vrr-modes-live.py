#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Live check of the three adaptive sync modes on a real output.

Run inside the COSMIC session that is being tested, by the person sitting at
the display: it changes the output's VRR mode (and puts it back at the end),
and asks what the display itself shows, which software can not see.

For each of `true`, `automatic` and `false` it records
  * the CLI: `cosmic-randr mode ... --adaptive-sync MODE`, its exit status
    and output;
  * the compositor's state: `cosmic-randr list --kdl` (adaptive_sync and
    adaptive_sync_support) and cosmic-comp's `cosmic_comp::vrr` journal lines;
  * the kernel: the CRTC's VRR_ENABLED property (`modetest -p`), on the
    desktop and, for `automatic`, while a fullscreen window is up;
  * the hardware: the owner's answers (the TV's VRR readout, a blank on the
    automatic toggle).

A mode passes when it is applied and every layer agrees, or (automatic only)
when it is refused with cosmic-comp's reason and nothing reports it as On:
Automatic must never be aliased to On. The receipt is JSON.
"""

import argparse
import datetime
import json
import os
import re
import subprocess
import sys
import time

MODES = ("true", "automatic", "false")


def run(cmd, timeout=20):
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout, p.stderr
    except (OSError, subprocess.TimeoutExpired) as err:
        return 127, "", str(err)


# ---- parsers (tested offline in tools/distro/tests/test_vrr_modes.py) ----

def parse_kdl(text, output):
    """adaptive_sync and adaptive_sync_support of `output` from `list --kdl`."""
    state = {"found": False, "adaptive_sync": None, "support": None, "mode": None}
    inside = False
    for line in text.splitlines():
        s = line.strip()
        m = re.match(r'output "([^"]+)"', s)
        if m:
            inside = m.group(1) == output
            state["found"] |= inside
            continue
        if not inside:
            continue
        m = re.match(r"adaptive_sync_support (.+)$", s)
        if m:
            state["support"] = {"#true": "supported", '"requires_modeset"': "requires_modeset",
                                "#false": "not_supported"}.get(m.group(1), m.group(1))
            continue
        m = re.match(r"adaptive_sync (.+)$", s)
        if m:
            state["adaptive_sync"] = {"#true": "true", '"automatic"': "automatic",
                                      "#false": "false"}.get(m.group(1), m.group(1))
            continue
        m = re.match(r"mode (\d+) (\d+) (\d+) current=#true", s)
        if m:
            state["mode"] = [int(m.group(1)), int(m.group(2)), int(m.group(3))]
    return state


def crtc_of(connectors, encoders, output):
    """CRTC id driving `output`, from `modetest -c` and `modetest -e`."""
    encoder = None
    for line in connectors.splitlines():
        f = line.split()
        if len(f) >= 4 and f[0].isdigit() and f[3] == output:
            encoder = f[1]
    if encoder is None:
        return None
    for line in encoders.splitlines():
        f = line.split()
        if len(f) >= 2 and f[0] == encoder and f[1].isdigit() and f[1] != "0":
            return int(f[1])
    return None


def vrr_enabled(props, crtc):
    """VRR_ENABLED value of `crtc` from `modetest -p` (None if not found)."""
    section = None
    current = None
    want = False
    for line in props.splitlines():
        if line in ("CRTCs:", "Planes:", "Connectors:", "Encoders:"):
            section = line
            continue
        if section != "CRTCs:":
            continue
        f = line.split("\t")
        if f and f[0].isdigit():
            current = int(f[0])
            want = False
            continue
        if current == crtc and re.match(r"\s+\d+ VRR_ENABLED:", line):
            want = True
            continue
        if want:
            m = re.match(r"\s+value: (\d+)", line)
            if m:
                return int(m.group(1))
    return None


def judge(mode, rc, kdl, kernel_desktop, kernel_fullscreen, journal):
    """(verdict, why) for one mode; verdict is pass, fail or refused."""
    reported = kdl.get("adaptive_sync")
    if mode == "automatic" and rc != 0:
        if reported == "true":
            return "fail", "refused, yet the compositor reports On (aliased)"
        if not any("VRR mode refused" in line for line in journal):
            return "fail", "refused without cosmic-comp's reason in the journal"
        return "refused", "refused with a reason, not aliased"
    if rc != 0:
        return "fail", f"cosmic-randr exited {rc}"
    if reported != mode:
        return "fail", f"compositor reports {reported!r} after asking for {mode!r}"
    expect_desktop = {"true": 1, "automatic": 0, "false": 0}[mode]
    if kernel_desktop != expect_desktop:
        return "fail", f"kernel VRR_ENABLED {kernel_desktop} on the desktop, expected {expect_desktop}"
    if mode == "automatic" and kernel_fullscreen is not None and kernel_fullscreen != 1:
        return "fail", f"kernel VRR_ENABLED {kernel_fullscreen} with a fullscreen window, expected 1"
    return "pass", "every layer agrees"


# ---- live ----

class Live:
    def __init__(self, args):
        self.args = args
        self.card = args.card

    def kdl(self):
        rc, out, err = run(["cosmic-randr", "list", "--kdl"])
        return parse_kdl(out, self.args.output), rc, err

    def kernel(self):
        _, c, _ = run(["modetest", "-M", self.card, "-c"])
        _, e, _ = run(["modetest", "-M", self.card, "-e"])
        crtc = crtc_of(c, e, self.args.output)
        if crtc is None:
            return None, None
        _, p, _ = run(["modetest", "-M", self.card, "-p"])
        return crtc, vrr_enabled(p, crtc)

    def cursor(self):
        _, out, _ = run(["journalctl", "--user", "-n", "0", "--show-cursor", "--no-pager"])
        m = re.search(r"-- cursor: (\S+)", out)
        return m.group(1) if m else None

    def journal(self, cursor):
        cmd = ["journalctl", "--user", "--no-pager", "-o", "cat", "_COMM=cosmic-comp"]
        cmd += ["--after-cursor", cursor] if cursor else ["--since", "-30s"]
        _, out, _ = run(cmd)
        return [l for l in out.splitlines() if "VRR" in l or "vrr" in l][-40:]

    def set_mode(self, mode):
        a = self.args
        return run(["cosmic-randr", "mode", a.output, str(a.width), str(a.height),
                    "--refresh", str(a.refresh), "--adaptive-sync", mode], timeout=30)

    def ask(self, question, choices):
        if self.args.no_ask:
            return "skipped"
        while True:
            try:
                a = input(f"{question} [{'/'.join(choices)}] ").strip().lower()
            except EOFError:
                return "skipped"
            if a in choices:
                return a


def live(args):
    L = Live(args)
    before, rc, err = L.kdl()
    if rc != 0 or not before["found"]:
        print(f"cosmic-randr list found no output {args.output}: {err.strip()}", file=sys.stderr)
        return 2
    receipt = {"when": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
               "output": args.output, "mode": [args.width, args.height, args.refresh],
               "before": before, "results": []}
    print(f"{args.output}: support {before['support']}, adaptive_sync {before['adaptive_sync']}")
    try:
        for mode in args.modes:
            cur = L.cursor()
            rc, out, err = L.set_mode(mode)
            time.sleep(args.settle)
            kdl, _, _ = L.kdl()
            crtc, k_desk = L.kernel()
            k_full = None
            blank = tv = "skipped"
            if mode == "automatic" and rc == 0:
                if not args.no_ask:
                    input(f"Press Enter, then within {args.window:.0f} s put a window fullscreen on "
                          f"this output (a video or game), keep it a few seconds, and leave "
                          f"fullscreen again. VRR_ENABLED is sampled meanwhile... ")
                    seen = []
                    end = time.monotonic() + args.window
                    while time.monotonic() < end:
                        seen.append(L.kernel()[1])
                        time.sleep(0.5)
                    k_full = 1 if 1 in seen else (0 if 0 in seen else None)
                    print(f"  VRR_ENABLED samples: {''.join('-' if v is None else str(v) for v in seen)}")
                    tv = L.ask("While fullscreen: does the TV report VRR / a variable rate?", ["y", "n", "s"])
                    blank = L.ask("Did the TV blank or flash when the window went fullscreen or left it?",
                                  ["y", "n", "s"])
            elif mode == "true" and rc == 0:
                tv = L.ask("On the desktop: does the TV report VRR / a variable rate?", ["y", "n", "s"])
            elif mode == "false" and rc == 0:
                tv = L.ask("On the desktop: does the TV report VRR off / a fixed rate?", ["y", "n", "s"])
            journal = L.journal(cur)
            verdict, why = judge(mode, rc, kdl, k_desk, k_full, journal)
            if blank == "y" and verdict == "pass":
                why += "; the display blanks on toggles: list it in MESMERIZE_VRR_TOGGLE_REQUIRES_MODESET"
            r = {"mode": mode, "cli_exit": rc, "cli_output": (out + err).strip()[-2000:],
                 "compositor": kdl, "crtc": crtc, "kernel_vrr_desktop": k_desk,
                 "kernel_vrr_fullscreen": k_full, "tv_reports": tv, "tv_blanked": blank,
                 "journal": journal, "verdict": verdict, "why": why}
            receipt["results"].append(r)
            print(f"{mode:9} {verdict:7} cli={rc} kdl={kdl['adaptive_sync']} kernel={k_desk}"
                  f"{'' if k_full is None else f' fullscreen={k_full}'} tv={tv} blank={blank}: {why}")
    finally:
        restore = before["adaptive_sync"] or "false"
        rc, _, err = L.set_mode(restore)
        receipt["restored"] = {"mode": restore, "cli_exit": rc, "after": L.kdl()[0]}
        print(f"restored adaptive_sync {restore}: exit {rc} {err.strip()}")
    os.makedirs(args.receipts, exist_ok=True)
    path = os.path.join(args.receipts, "vrr-modes-" + receipt["when"].replace(":", "") + ".json")
    with open(path, "x") as f:
        json.dump(receipt, f, indent=2)
    print(f"receipt {path}")
    bad = [r for r in receipt["results"] if r["verdict"] == "fail"]
    return 1 if bad else 0


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--output", default="HDMI-A-1")
    p.add_argument("--width", type=int, default=3840)
    p.add_argument("--height", type=int, default=2160)
    p.add_argument("--refresh", type=float, default=120)
    p.add_argument("--card", default="amdgpu", help="modetest -M module")
    p.add_argument("--modes", nargs="+", choices=MODES, default=list(MODES))
    p.add_argument("--settle", type=float, default=3.0, help="seconds after each change")
    p.add_argument("--window", type=float, default=20.0,
                   help="seconds of VRR_ENABLED sampling for the automatic fullscreen step")
    p.add_argument("--no-ask", action="store_true", help="skip the physical questions")
    p.add_argument("--receipts", default=os.path.expanduser("~/Documents/Mesmerize/dist-local/vrr-modes"))
    return live(p.parse_args())


if __name__ == "__main__":
    sys.exit(main())
