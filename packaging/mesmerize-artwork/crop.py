#!/usr/bin/env python3
"""Cut the paintings to 3840x2160 without frames and paper edges: crop.py PAINTINGS.tsv ORIGINALS_DIR OUT_DIR

Columns of the table: file name, artist, title, year, left and right edge and vertical centre of the cut (fractions of
the picture), licence as stated by the source, source page, SHA-256 of the original.
"""
import csv
import sys
from pathlib import Path

from PIL import Image

Image.MAX_IMAGE_PIXELS = None
table, originals, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
out.mkdir(parents=True, exist_ok=True)
for r in csv.DictReader(table.open(encoding="utf-8"), delimiter="\t"):
    im = Image.open(originals / f"{r['file']}.jpg").convert("RGB")
    w, h = im.size
    x0, x1, cy = float(r["left"]) * w, float(r["right"]) * w, float(r["middle"]) * h
    half = (x1 - x0) * 9 / 32
    assert 0 <= cy - half and cy + half <= h, (r["file"], cy - half, cy + half, h)
    scale = (x1 - x0) / 3840
    im.resize((3840, 2160), Image.LANCZOS, box=(x0, cy - half, x1, cy + half)).save(
        out / f"{r['file']}.jpg", quality=92, subsampling=0, optimize=True)
    print(f"{r['file']}: {w}x{h}, {scale:.2f} source pixels per pixel")
