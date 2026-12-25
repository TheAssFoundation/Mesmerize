#!/usr/bin/env python3
"""Write the Assle icons (vector, redrawn from the Assle logo) into OUT_DIR: make-icons.py OUT_DIR"""
import sys
from pathlib import Path

# The shape on the logo's own 512 grid: two lobes, the cleft, the bite. No word: it is unreadable at panel size.
SHAPE = ("M255 120C238 103 215 94 190 94C122 94 70 160 70 235C70 308 118 364 182 364C236 364 262 305 265 262"
         "C265 250 264 242 261 233C268 270 262 305 250 328C270 352 297 366 330 366C392 366 439 310 439 240"
         "C439 214 434 189 424 169C412 177 395 174 387 155C371 158 357 146 358 125C343 121 336 104 348 89"
         "C315 90 280 102 255 120Z")
ICON = f'''<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <title>Assle</title>
  <defs>
    <linearGradient id="t" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#7a3cff"/><stop offset=".55" stop-color="#3a1f8f"/><stop offset="1" stop-color="#0c6f86"/></linearGradient>
    <linearGradient id="r" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".45"/><stop offset=".5" stop-color="#fff" stop-opacity=".06"/><stop offset="1" stop-color="#fff" stop-opacity=".2"/></linearGradient>
    <linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset=".7" stop-color="#f4f2fa"/><stop offset="1" stop-color="#cfc9e2"/></linearGradient>
  </defs>
  <rect x="6" y="6" width="116" height="116" rx="28" fill="url(#t)"/>
  <rect x="7" y="7" width="114" height="114" rx="27" fill="none" stroke="url(#r)" stroke-width="2"/>
  <path transform="translate(64 66.5) scale(.246) translate(-254.5 -228)" fill="#0a0524" fill-opacity=".35" d="{SHAPE}"/>
  <path transform="translate(64 64) scale(.246) translate(-254.5 -228)" fill="url(#s)" d="{SHAPE}"/>
</svg>
'''
SYMBOLIC = f'''<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <title>Assle</title>
  <path transform="translate(8 8) scale(.0395) translate(-254.5 -228)" fill="#232323" d="{SHAPE}"/>
</svg>
'''
out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
(out / "assle.svg").write_text(ICON)
(out / "assle-symbolic.svg").write_text(SYMBOLIC)
