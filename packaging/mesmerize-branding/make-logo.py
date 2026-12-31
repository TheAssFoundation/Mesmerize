#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
# The Mesmerize logo from the owner's picture: make-logo.py source/glass-buns.png OUT_DIR
# Cuts the green glass off its black background and writes
#   mesmerize-logo.png           the cut-out, 1024 x 1024, transparent
#   mesmerize-logo.svg           the icon (the cut-out at 512 px inside an SVG, so every icon lookup finds it)
#   mesmerize-logo-panel.svg     the same from a 96 px picture, for the taskbar button
#   mesmerize-logo-symbolic.svg  the outline as one flat shape, for places that colour their icons themselves
# The colours inside the glass are the picture's own; only the outer edge is cleaned of the black behind it.
# Needs numpy, scipy, Pillow. Written with AI assistance (Claude).
import base64, io, sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage as nd

src, out = Path(sys.argv[1]), Path(sys.argv[2])
rgb = np.asarray(Image.open(src).convert("RGB")).astype(float) / 255

# the background is near black and grey; the glass is light and green
level = nd.gaussian_filter(rgb[..., 1], 1.0)
mask = level > 0.24
labels, n = nd.label(mask)
if not n:
    sys.exit("no glass found")
mask = labels == 1 + np.argmax(nd.sum(mask, labels, range(1, n + 1)))
mask = nd.binary_fill_holes(mask)
mask = nd.binary_opening(nd.binary_closing(np.pad(mask, 20), iterations=6), iterations=6)[20:-20, 20:-20]

# a smooth edge: the signed distance to the outline, evened out, one pixel of ramp, set 1.5 px inside the glass
dist = nd.distance_transform_edt(mask) - nd.distance_transform_edt(~mask)
dist = nd.gaussian_filter(dist, 2.0)
alpha = np.clip(dist - 1.5 + 0.5, 0, 1)

# the outer few pixels still hold some black: they take the colour of the nearest clean glass
solid = dist > 4.5
near = nd.distance_transform_edt(~solid, return_distances=False, return_indices=True)
clean = rgb[near[0], near[1]]
colour = np.where(solid[..., None], rgb, clean)

ys, xs = np.nonzero(alpha > 0)
print(f"glass: x {xs.min()}..{xs.max()}, y {ys.min()}..{ys.max()}, {100 * alpha.mean():.1f} % of the picture")
full = Image.fromarray((np.dstack([colour, alpha]) * 255 + 0.5).astype("uint8"), "RGBA")
box = full.crop((xs.min(), ys.min(), xs.max() + 1, ys.max() + 1))


def fit(size, margin):
    """The glass centred on a square of that size, scaled with premultiplied alpha (no dark fringe)."""
    room = size * (1 - 2 * margin)
    f = room / max(box.size)
    w, h = round(box.width * f), round(box.height * f)
    small = box.convert("RGBa").resize((w, h), Image.LANCZOS).convert("RGBA")
    sq = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sq.paste(small, ((size - w) // 2, (size - h) // 2))
    return sq


out.mkdir(parents=True, exist_ok=True)
fit(1024, 0.02).save(out / "mesmerize-logo.png", optimize=True)
# The desktop's icon renderer shrinks a big picture roughly (jagged edges), so the taskbar gets its own small one.
for name, px in (("mesmerize-logo.svg", 512), ("mesmerize-logo-panel.svg", 96)):
    buf = io.BytesIO()
    fit(px, 0.02).save(buf, "PNG", optimize=True)
    data = base64.b64encode(buf.getvalue()).decode()
    (out / name).write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="128" height="128" viewBox="0 0 128 128">\n'
        "  <title>Mesmerize</title>\n"
        f'  <image width="128" height="128" xlink:href="data:image/png;base64,{data}"/>\n</svg>\n')

# the flat shape: the outline walked by angle from the middle, 180 points, on a 16-unit square
cy, cx = nd.center_of_mass(mask)
pts = []
for a in np.linspace(0, 2 * np.pi, 180, endpoint=False):
    r = np.arange(0, 720, 0.25)
    line = nd.map_coordinates(dist, [cy + r * np.sin(a), cx + r * np.cos(a)], order=1, cval=-99)
    e = r[np.nonzero(line > 1.5)[0].max()]
    pts.append((cx + e * np.cos(a), cy + e * np.sin(a)))
pts = np.array(pts)
lo, hi = pts.min(0), pts.max(0)
pts = (pts - (lo + hi) / 2) * (14.5 / (hi - lo).max()) + 8
path = "M" + "L".join(f"{x:.2f} {y:.2f}" for x, y in pts) + "Z"
(out / "mesmerize-logo-symbolic.svg").write_text(
    '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">\n'
    f'  <title>Mesmerize</title>\n  <path fill="#232323" d="{path}"/>\n</svg>\n')
