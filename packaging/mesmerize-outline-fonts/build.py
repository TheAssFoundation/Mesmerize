#!/usr/bin/env python3
"""Outlined copies of a TrueType font, as COLR v1 colour fonts.

Every glyph gets two layers: a widened copy in the outline colour, then the glyph itself in the program's own text
colour (palette index 0xFFFF). Letters are painted one after another, so an outline reaching to the left would cover
the letter before it; it is therefore cut at the letter's own start, and the outline of the letter before fills the gap.
Version 1 on purpose: cosmic-text (every COSMIC program) knows only version 0 and paints 0xFFFF as fixed grey there;
it does not see version 1 and draws the plain letters in the right colour instead.
Usage: build.py SOURCE.ttf OUT.ttf "Family" dark|light [RADIUS_EM]
"""
import sys
from copy import copy
from math import ceil, floor
import pathops
from fontTools.colorLib.builder import buildCOLR, buildCPAL
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables.DefaultTable import DefaultTable
from fontTools.ttLib.tables._g_l_y_f import GlyphCoordinates
from fontTools.ttLib.tables.otTables import PaintFormat

src, out, family, tone = sys.argv[1:5]
radius = float(sys.argv[5]) if len(sys.argv) > 5 else 0.09
font = TTFont(src)
upm, glyphs, glyf, hmtx = font["head"].unitsPerEm, font.getGlyphSet(), font["glyf"], font["hmtx"]
order, layers, new, boxes, replaced = font.getGlyphOrder(), {}, {}, {}, {}
r = radius * upm
for name in order:
    if glyf[name].numberOfContours == 0:
        continue
    shape = pathops.Path()
    glyphs[name].draw(shape.getPen(glyphSet=glyphs))
    shape.simplify(fix_winding=True)
    wide = pathops.Path(shape)
    wide.stroke(2 * r, pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
    wide.convertConicsToQuads()
    halo = pathops.op(wide, shape, pathops.PathOp.UNION, fix_winding=True)
    advance = hmtx[name][0]
    if advance:                                   # combining marks (no width) keep their whole outline
        left = min(0, shape.bounds[0])
        box = pathops.Path()
        pen = box.getPen()
        x0, y0, x1, y1 = left, halo.bounds[1] - 9, halo.bounds[2] + 9, halo.bounds[3] + 9
        pen.moveTo((x0, y0)); pen.lineTo((x1, y0)); pen.lineTo((x1, y1)); pen.lineTo((x0, y1)); pen.closePath()
        halo = pathops.op(halo, box, pathops.PathOp.INTERSECTION, fix_winding=True)
    halo.convertConicsToQuads()
    b = halo.bounds
    boxes[name] = (floor(b[0]) - 2, floor(b[1]) - 2, ceil(b[2]) + 2, ceil(b[3]) + 2)
    pen = TTGlyphPen(None)
    halo.draw(pen)
    new[name + ".halo"] = (pen.glyph(), advance)
    pen = TTGlyphPen(None)
    shape.draw(pen)
    new[name + ".fill"] = (pen.glyph(), advance)
    # Qt makes the picture as large as the plain letter and cuts off the rest, so the plain letter gets two single
    # points at the corners of its outline: no area, nothing to see, but the size is right. (Extra points would
    # misdirect the hinting instructions, which are dropped.)
    plain = copy(new[name + ".fill"][0])
    x0, y0, x1, y1 = boxes[name]
    plain.coordinates = GlyphCoordinates(list(plain.coordinates) + [(x0, y0), (x1, y1)])
    plain.flags = type(plain.flags)("B", list(plain.flags) + [1, 1])
    last = plain.endPtsOfContours[-1]
    plain.endPtsOfContours = list(plain.endPtsOfContours) + [last + 1, last + 2]
    plain.numberOfContours += 2
    replaced[name] = plain
    layers[name] = (PaintFormat.PaintColrLayers, [
        {"Format": PaintFormat.PaintGlyph, "Glyph": glyph,
         "Paint": {"Format": PaintFormat.PaintSolid, "PaletteIndex": index, "Alpha": 1.0}}
        for glyph, index in ((name + ".halo", 0), (name + ".fill", 0xFFFF))])
for name, glyph in replaced.items():
    glyf.glyphs[name] = glyph
    glyph.recalcBounds(glyf)
    hmtx.metrics[name] = (hmtx.metrics[name][0], glyph.xMin)
font.setGlyphOrder(order + list(new))
for name, (glyph, advance) in new.items():
    glyf.glyphs[name] = glyph
    glyph.recalcBounds(glyf)
    hmtx.metrics[name] = (advance, getattr(glyph, "xMin", 0))
glyf.glyphOrder = font.getGlyphOrder()
font["COLR"] = buildCOLR(layers, version=1, clipBoxes=boxes)
font["CPAL"] = buildCPAL([[(0, 0, 0, 1) if tone == "dark" else (1, 1, 1, 1)]])
if len({hmtx[g][0] for g in map(font.getBestCmap().get, range(0x21, 0x7F))}) == 1:
    font["post"].isFixedPitch = 1                 # settings lists a font under "monospace" only with this mark
# For renderers without COLR v1 (Mesmerize's own programs, ../mesmerize-iced/text-outline.py): the outline's colour, then
# for every glyph the number of its outline, 0 for none.
number = {name: i for i, name in enumerate(font.getGlyphOrder())}
table = DefaultTable("MzOl")
table.data = bytes((0, 0, 0, 255) if tone == "dark" else (255, 255, 255, 255)) + b"".join(
    number.get(name + ".halo", 0).to_bytes(2, "big") for name in font.getGlyphOrder())
font["MzOl"] = table
for tag in ("DSIG", "hdmx", "VDMX", "LTSH", "fpgm", "prep", "cvt ", "gasp"):
    if tag in font:
        del font[tag]
names = font["name"]
style = names.getBestSubFamilyName()
old = names.getDebugName(5) or ""
for i in (1, 2, 3, 4, 6, 16, 17, 21, 22, 25):
    names.removeNames(nameID=i)
ribbi = style in ("Regular", "Bold", "Italic", "Bold Italic")
values = {1: family if ribbi else f"{family} {style}", 2: style if ribbi else "Regular", 4: f"{family} {style}",
          3: f"{family} {style} from {old}", 6: f"{family}-{style}".replace(" ", "")}
if not ribbi:
    values |= {16: family, 17: style}
for i, value in values.items():
    names.setName(value, i, 3, 1, 0x409)
font.save(out)
print(f"{out}: {len(layers)} outlined glyphs, {len(font.getGlyphOrder())} in all")
