#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Mesmerize: the included user pictures. faces.py FOLDER writes them there as SVG (made into PNG by the package)."""
import sys
from pathlib import Path


def eyes(x, y, gap=60, r=22, look=(6, 4), pupil=11, lid=0):
    out = ""
    for ex in (x - gap, x + gap):
        out += f'<circle cx="{ex}" cy="{y}" r="{r}" fill="#fff" stroke="#2a2430" stroke-width="5"/>'
        out += f'<circle cx="{ex + look[0]}" cy="{y + look[1]}" r="{pupil}" fill="#2a2430"/><circle cx="{ex + look[0] + 4}" cy="{y + look[1] - 4}" r="{pupil / 3:.1f}" fill="#fff"/>'
        if lid: out += f'<path d="M{ex - r - 3} {y} a{r + 3} {r + 3} 0 0 1 {2 * r + 6} 0z" fill="{lid}" stroke="#2a2430" stroke-width="5"/>'
    return out


def line(d, w=9, c="#2a2430", fill="none"):
    return f'<path d="{d}" fill="{fill}" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'


def shape(d, fill, w=9):
    return line(d, w, fill=fill)


cheeks = lambda x, y, gap, c="#ff7a8a": "".join(f'<ellipse cx="{x + s * gap}" cy="{y}" rx="24" ry="14" fill="{c}" opacity=".55"/>' for s in (-1, 1))
EGG = "M256 96 C340 96 396 220 396 300 C396 380 334 430 256 430 C178 430 116 380 116 300 C116 220 172 96 256 96z"
FACES = {
    "peach": ("#ffb38a", "#ff6f91", shape("M256 150 C200 96 92 130 92 262 C92 372 180 430 256 408 C332 430 420 372 420 262 C420 130 312 96 256 150z", "#ffa36b")
              + line("M256 150 C232 230 236 320 256 408", 10, "#d9604a") + shape("M256 148 C270 92 330 70 372 92 C352 140 300 156 256 148z", "#7cc46a")
              + eyes(256, 262, 86) + line("M214 338 q42 26 84 0") + cheeks(256, 318, 112, "#ff5a70")),
    "egg": ("#7ad3ff", "#3c7bd9", f'<path d="M120 250 C70 170 170 90 250 130 C330 70 450 140 412 240 C470 320 380 430 290 396 C200 450 70 370 120 250z" fill="#fff" stroke="#2a2430" stroke-width="9"/>'
            '<circle cx="262" cy="262" r="92" fill="#ffc83d" stroke="#e89a1c" stroke-width="7"/>' + eyes(262, 246, 36, 19, (0, 5)) + line("M232 300 q30 -22 60 0", 8)),
    "toast": ("#ffd36e", "#ff9248", shape("M130 210 C70 190 90 96 180 100 L332 100 C422 96 442 190 382 210 L382 400 Q382 420 362 420 L150 420 Q130 420 130 400z", "#c98645")
              + '<path d="M156 206 C112 180 130 126 184 128 L328 128 C382 126 400 180 356 206 L356 392 L156 392z" fill="#f6d59a"/>' + eyes(256, 238, 52, 24, (0, -8))
              + shape("M212 312 h88 q0 54 -44 54 q-44 0 -44 -54z", "#a8323e", 8) + '<rect x="226" y="314" width="26" height="18" fill="#fff"/>'),
    "duck": ("#8be0c8", "#2b9c9a", shape("M256 88 C350 88 392 160 384 240 C430 300 410 424 256 424 C102 424 82 300 128 240 C120 160 162 88 256 88z", "#ffdc4a")
             + eyes(256, 200, 62, 24, (8, 2)) + shape("M176 268 Q256 214 336 268 Q344 300 256 304 Q168 300 176 268z", "#ff8b2e") + line("M182 274 Q256 296 330 274", 6) + line("M240 90 q-10 -44 22 -48 M262 90 q10 -30 34 -26", 8)),
    "ghost": ("#8f7bff", "#3c2a88", shape("M116 420 L116 250 C116 60 396 60 396 250 L396 420 L350 384 L303 420 L256 384 L209 420 L162 384z", "#f4f1ff")
              + '<ellipse cx="206" cy="228" rx="24" ry="34" fill="#2a2430"/><ellipse cx="306" cy="228" rx="24" ry="34" fill="#2a2430"/><circle cx="214" cy="214" r="8" fill="#fff"/><circle cx="314" cy="214" r="8" fill="#fff"/>'
              + shape("M230 296 h52 q0 52 -26 52 q-26 0 -26 -52z", "#ff7a9a", 7) + cheeks(256, 282, 96)),
    "cactus": ("#ffc27a", "#e0607a", shape("M196 340 L196 160 C196 76 316 76 316 160 L316 340z", "#5fb56a") + shape("M196 262 h-30 q-44 0 -44 -48 q0 -28 24 -28 q24 0 24 30 q0 10 26 10z M316 236 h26 q22 0 22 -20 q0 -28 24 -28 q26 0 24 34 q-4 54 -60 50 l-36 -2z", "#5fb56a")
               + shape("M160 340 h192 l-22 94 h-148z", "#c9643b") + eyes(256, 188, 30, 18, (0, 4), 9) + line("M232 244 q24 -18 48 0", 8) + "".join(line(f"M{x} {y} l0 -14", 5, "#e9ffe0") for x, y in ((216, 292), (256, 310), (296, 288), (240, 126), (278, 122)))),
    "frog": ("#c6f06a", "#4aa35a", shape("M96 290 C96 210 150 178 164 176 C140 96 236 88 238 164 h36 C276 88 372 96 348 176 C362 178 416 210 416 290 C416 380 340 416 256 416 C172 416 96 380 96 290z", "#6fcf5b")
             + '<circle cx="196" cy="152" r="30" fill="#fff" stroke="#2a2430" stroke-width="6"/><circle cx="316" cy="152" r="30" fill="#fff" stroke="#2a2430" stroke-width="6"/><circle cx="208" cy="156" r="14" fill="#2a2430"/><circle cx="304" cy="156" r="14" fill="#2a2430"/>'
             + line("M136 292 Q256 372 376 292", 10) + shape("M286 330 q44 -6 40 40 q-6 34 -36 26 q-24 -10 -4 -66z", "#ff6f8d", 7) + cheeks(256, 268, 132, "#ffd24a")),
    "avocado": ("#ffb9d6", "#b55bb5", shape("M256 76 C322 76 330 168 366 236 C420 340 350 436 256 436 C162 436 92 340 146 236 C182 168 190 76 256 76z", "#3f7a3a")
                + '<path d="M256 106 C300 106 306 186 338 248 C384 334 328 406 256 406 C184 406 128 334 174 248 C206 186 212 106 256 106z" fill="#e4ee94"/><circle cx="256" cy="332" r="56" fill="#9a5b34" stroke="#6d3c1f" stroke-width="7"/><ellipse cx="238" cy="312" rx="14" ry="10" fill="#c98a5c"/>'
                + eyes(256, 208, 34, 18, (0, 5), 9) + line("M238 252 q18 14 36 0", 7)),
    "donut": ("#b8f0ff", "#5b8df0", '<circle cx="256" cy="262" r="166" fill="#dca05c" stroke="#2a2430" stroke-width="9"/><path d="M256 112 C360 112 416 200 402 282 C396 324 366 300 352 336 C336 380 300 350 268 384 C236 412 206 366 172 366 C130 364 146 318 118 302 C82 240 150 112 256 112z" fill="#ff86b8"/>'
              '<circle cx="256" cy="282" r="44" fill="#5b8df0" stroke="#2a2430" stroke-width="8"/>' + eyes(256, 192, 58, 23, (4, 8), lid="#ff86b8")
              + "".join(f'<rect x="{x}" y="{y}" width="26" height="10" rx="5" fill="{c}" transform="rotate({a} {x} {y})"/>' for x, y, a, c in ((150, 262, 30, "#ffe66b"), (340, 262, -40, "#7af0c0"), (250, 138, 10, "#fff"), (196, 336, 70, "#7ac8ff"), (326, 322, 20, "#ffe66b"), (130, 214, -50, "#fff")))),
    "alien": ("#3d2f7a", "#10143a", '<circle cx="96" cy="110" r="5" fill="#fff"/><circle cx="420" cy="90" r="7" fill="#fff"/><circle cx="430" cy="360" r="5" fill="#fff"/><circle cx="76" cy="330" r="6" fill="#fff"/>'
              + shape("M256 100 C380 100 420 200 370 300 C340 370 300 420 256 420 C212 420 172 370 142 300 C92 200 132 100 256 100z", "#8df06a")
              + '<ellipse cx="196" cy="250" rx="48" ry="32" fill="#1a1626" transform="rotate(28 196 250)"/><ellipse cx="316" cy="250" rx="48" ry="32" fill="#1a1626" transform="rotate(-28 316 250)"/><circle cx="184" cy="238" r="10" fill="#fff"/><circle cx="304" cy="238" r="10" fill="#fff"/>'
              + line("M226 352 q40 22 62 -8") + line("M256 100 v-44", 8) + '<circle cx="256" cy="48" r="15" fill="#ff5fa0" stroke="#2a2430" stroke-width="6"/>'),
    "loaf": ("#ffcf9e", "#c77f5a", shape("M96 420 C76 280 140 230 150 214 L144 122 L204 164 Q256 150 308 164 L368 122 L362 214 C372 230 436 280 416 420z", "#8a8f9e")
             + line("M196 178 v26 M256 168 v30 M316 178 v26", 9, "#5c6070") + eyes(256, 246, 58, 24, (0, 0), lid="#8a8f9e") + shape("M242 288 h28 l-14 16z", "#ff8fa3", 5) + line("M256 306 q-18 24 -36 6 M256 306 q18 24 36 6", 7)
             + line("M150 292 l-58 -10 M152 312 l-58 10 M362 292 l58 -10 M360 312 l58 10", 5)),
    "potato": ("#a7e07a", "#4a9a7a", shape("M170 130 C240 70 370 110 396 220 C424 340 350 430 250 420 C140 414 88 340 104 250 C112 196 130 160 170 130z", "#c99a62")
               + "".join(f'<ellipse cx="{x}" cy="{y}" rx="10" ry="7" fill="#9c7040"/>' for x, y in ((150, 340), (350, 350), (330, 160), (220, 140), (364, 270)))
               + '<circle cx="204" cy="238" r="34" fill="#fff" stroke="#2a2430" stroke-width="6"/><circle cx="306" cy="232" r="22" fill="#fff" stroke="#2a2430" stroke-width="6"/><circle cx="214" cy="250" r="12" fill="#2a2430"/><circle cx="300" cy="226" r="10" fill="#2a2430"/>' + line("M196 334 C230 304 262 352 316 318", 10)),
}

folder = Path(sys.argv[1])
folder.mkdir(parents=True, exist_ok=True)
for name, (light, dark, body) in FACES.items():
    (folder / f"{name}.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512"><defs><radialGradient id="b" cx=".35" cy=".25" r=".95"><stop offset="0" stop-color="{light}"/><stop offset="1" stop-color="{dark}"/></radialGradient></defs>'
        f'<rect width="512" height="512" fill="url(#b)"/>{body}</svg>\n')
