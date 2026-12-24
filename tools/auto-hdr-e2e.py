#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Checks captures of e2e-auto-hdr.sh against what Auto HDR must make of the content.

  auto-hdr-e2e.py pattern <capture.ppm> plain|expanded     the patch pattern, fullscreen
  auto-hdr-e2e.py grey <capture.ppm> <code> plain|expanded a window of one grey, at the centre
  auto-hdr-e2e.py same <a.ppm> <b.ppm>                     two captures of the same thing

The nested compositor runs with MESMERIZE_AUTO_HDR_TEST_TARGET=500:500 and the settings
reference white 250, target peak 500, intensity 100: an expanded surface is shown at half the
light, its highlights rising to white, all of it within what a capture holds.
"""
import importlib.util
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import patches  # noqa: E402

spec = importlib.util.spec_from_file_location("ahp", HERE.parent / "packaging/ci/auto-hdr-patterns.py")
ahp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ahp)

SDR, PEAK, REF = 500.0, 500.0, 250.0


def expected(code, mode):
    rel = (np.array(code, float) / 255.0) ** 2.2
    if mode == "plain":
        return np.array(code, float)
    nits = ahp.mesmerize(rel[None, :], REF, PEAK, 1.0)[0]
    return np.clip(nits / SDR, 0, 1) ** (1 / 2.2) * 255


def close(got, want):
    """3 codes, or 0.6 % of white in linear light (see patches.py)."""
    got, want = np.array(got, float), np.array(want, float)
    return bool(np.all((np.abs(got - want) <= 3) | (np.abs((got / 255) ** 2.2 - (want / 255) ** 2.2) <= 0.006)))


def main(argv):
    if argv[0] == "pattern":
        im = Image.open(argv[1]).convert("RGB")
        bad = 0
        for colour, (x, y) in zip(patches.colours(), patches.centres(*im.size)):
            got, want = im.getpixel((x, y)), expected(colour, argv[2])
            if not close(got, want):
                bad += 1
                print(f"  patch {colour}: captured {got}, expected {np.round(want, 1).tolist()}")
        changed = sum(not close(expected(c, "expanded"), c) for c in patches.colours())
        print(f"{argv[2]}: {len(patches.colours()) - bad} of {len(patches.colours())} patches as expected"
              f" ({changed} of them differ between plain and expanded)")
        return 1 if bad else 0
    if argv[0] == "grey":
        im = Image.open(argv[1]).convert("RGB")
        got = im.getpixel((im.size[0] // 2, im.size[1] // 2))
        code = int(argv[2])
        want, other = expected([code] * 3, argv[3]), expected([code] * 3, "plain" if argv[3] == "expanded" else "expanded")
        ok = close(got, want) and not close(got, other)
        print(f"{argv[3]}: centre {got}, expected {np.round(want, 1).tolist()} (the other way would be {np.round(other, 1).tolist()}): {'ok' if ok else 'WRONG'}")
        return 0 if ok else 1
    if argv[0] == "same":
        a, b = (np.asarray(Image.open(p).convert("RGB"), float) for p in argv[1:3])
        worst = np.abs(a - b).max() if a.shape == b.shape else 999
        print(f"same: largest difference {worst:.0f} codes")
        return 0 if worst <= 2 else 1
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
