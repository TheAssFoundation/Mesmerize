#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Bring the still materials of Mineral Glass into the compositor.

    import.py MINERAL_GLASS_CHECKOUT          writes the *.glsl files beside this script
    import.py --check MINERAL_GLASS_CHECKOUT  exit 1 if they differ from what would be written

The shaders stay as Mineral Glass has them. Only what GLSL ES 1.00 (the version of smithay's vertex shader,
which a program's fragment shader has to share) lacks is rewritten: `switch` becomes if/else and the one
transpose() of a constant is written out, and the noise comes from a table (noise.glsl),
and the patterns are drawn once into textures and read back (bake.glsl, geo_bake.glsl). Not taken: gem-cut, slime, riptide, retro (AGPL).
"""
import re
import subprocess
import sys
from pathlib import Path

FILES = {
    "opal.glsl": ["fleck-optics.glsl", "gemstone-optics.glsl", "opal-material.glsl"],
    "mineral.glsl": ["fleck-optics.glsl", "gemstone-optics.glsl", "mineral-material.glsl"],
    "geological.glsl": ["geological-material.glsl"],
}


def closing(text, at):
    """Index of the brace that closes the one at `at` (comments hold no braces in these files)."""
    depth = 0
    for i in range(at, len(text)):
        depth += {"{": 1, "}": -1}.get(text[i], 0)
        if depth == 0:
            return i
    raise ValueError("unbalanced braces")


def chain(subject, body):
    """The cases of one switch as an if/else chain."""
    marks, depth = [], 0
    for m in re.finditer(r"[{}]|\bcase\s+(\w+)\s*:|\bdefault\s*:|//[^\n]*", body):
        token = m[0]
        if token in "{}":
            depth += 1 if token == "{" else -1
        elif depth == 0 and not token.startswith("//"):
            marks.append((m.start(), m.end(), m[1]))
    out, labels = [], []
    for n, (_, end, label) in enumerate(marks):
        labels.append(label)
        code = body[end : marks[n + 1][0] if n + 1 < len(marks) else len(body)].strip()
        if not code:
            continue  # falls through to the next label
        if code.startswith("{"):
            stop = closing(code, 0)
            code, rest = code[1:stop].rstrip(), code[stop + 1 :].strip()
            assert not rest or rest.startswith("//"), rest
        code, breaks = re.subn(r"\n?\s*break;\s*$", "", code)
        assert breaks or code.lstrip().startswith("return"), "a case that falls through: " + code[:80]
        code = "    " + code if code.startswith("return") else code.strip("\n")
        if None in labels:
            assert n + 1 == len(marks), "default is not last"
            out.append("{\n" + code + "\n  }")
        else:
            test = " || ".join(f"{subject} == {name}" for name in labels)
            out.append(f"if ({test}) {{\n{code}\n  }}")
        labels = []
    return " else ".join(out)


def es100(text):
    while m := re.search(r"\bswitch\s*\((\w+)\)\s*\{", text):
        end = closing(text, m.end() - 1)
        text = text[: m.start()] + chain(m[1], text[m.end() : end]) + text[end + 1 :]
    text = text.replace("transpose(mat2(.94,.34,-.34,.94))", "mat2(.94,-.34,.34,.94)")
    assert not re.search(r"\btranspose\(|\bswitch\b|#version|\btexture\(", text)
    return text


def looked_up(text):
    """Take the random numbers from noise.glsl's table instead of working them out."""
    grain = "float mineralGrain(vec2 p) {"
    if grain in text:
        at = text.index(grain)
        text = text[:at] + "// mineralGrain: noise.glsl" + text[closing(text, text.index("{", at)) + 1 :]
    for cell in ("id", "c"):
        text = text.replace(f"vec2(mineralHash({cell} + 1.7), mineralHash({cell} + 9.3))", f"mineralSite({cell})")
    return text


# What labradorite's flash needs of the pattern, whatever the view angle (read by matLabradorite in bake.glsl).
LABRADORITE = """#if BAKE == 1
  float bakedStrength = (.07 + .93 * clear) * max(0., .64 + .96 * (band - .42) + .47 * streak + .33 * grain);
  float bakedFleck = smoothstep(.70, .92, chips + .73 * grain + .36 * streak);
  mat_pack0 = vec4(body, broken);
  mat_pack1 = vec4(.5 + .3 * (-1.49 * (tilt - .5) + .37 * (twin - .5) + dot(plate.offset, vec2(.43,-.24))
    + .16 * (zoning - .5)), .5 * bakedStrength, .8 * (.32 * tint + .42 * zoning + .26 * density + .14 * streak),
    .8 * (.34 * tint + .41 * twin + .25 * density + .16 * streak));
  mat_pack2 = vec4(lip, .41 * bakedFleck
    + .21 * (1. - smoothstep(0., .84 + aa, abs(split - 1.))) * lengthMask, 0., 1.);
#endif
"""
AMBER_READ = """#if BAKE == 2 && MATERIAL == 7
  vec4 resin = texture2D(mat_bake0, local / mat_bake_size);
  vec4 more = texture2D(mat_bake1, local / mat_bake_size);
  inclusions = AmberInclusion(resin.rgb, vec3(more.rg, .45 * more.g), (more.ba - .5) * 16.);
#else
"""
AMBER_WRITE = """#if BAKE == 1 && MATERIAL == 7
      mat_pack0 = vec4(inclusions.transmission, swirls);
      mat_pack1 = vec4(inclusions.scatter.rg, .5 + inclusions.bend / 16.);
#endif
#endif
"""
GEM_READ = """#if BAKE == 2 && MATERIAL == 12
      vec4 fleckA = texture2D(mat_bake0, local / mat_bake_size);
      vec4 fleckB = texture2D(mat_bake1, local / mat_bake_size);
      gemRead(fleckA, fleckB, dot(direct, vec3(.2126,.7152,.0722)), gemstone, body, internal);
      veil = fleckA.a;
      sparks = fleckB.ba / 1.8;
#else
"""
GEM_WRITE = """#if BAKE == 1 && MATERIAL == 12
      vec3 base = vec3(.36,.013,.042);
      gemWrite(local, pixelWidth, .38 * zoning + .62 * inclusion,
        lgFleckColor(base, lattice, localCut, 2. * reach, seed.y, inclusion, 0., flecks, true).r * inclusion * fine,
        lgFleckColor(base, lattice, localCut, 2. * reach, seed.y, inclusion, 1., flecks, true).r * inclusion * fine,
        inclusion, seed.y, gemstone);
#endif
#endif
"""
GEM_SPARKS = """#if BAKE == 2 && MATERIAL == 12
    vec3 tint = vec3(.85,.15,.31);
    color = color * veil + tint * sparks.x + (tint.zxy * .67 + tint * .33) * sparks.y;
#else
"""
# Diamond and garnet mirror the backdrop: only their faces are kept.
FACES = """#if BAKE == 1
  mat_pack0 = vec4(.5 + direction / 3., seam, flash);
  mat_pack1 = vec4(colour * flash * (.08 + .3 * fire) / .4, 1.);
#endif
"""
# The opals keep their formation and the sum of their pockets, over a dark and over a bright backdrop: what the
# backdrop changes in the pockets is close to linear in between.
OPAL_READ = """#if BAKE == 2
  vec4 dark = texture2D(mat_bake0, local / mat_bake_size);
  vec4 bright = texture2D(mat_bake1, local / mat_bake_size);
  vec4 more = texture2D(mat_bake2, local / mat_bake_size);
  float structure = dark.a;
  vec2 field = (more.rg - .5) * 3.;
#else
"""
OPAL_FIELD = """  vec2 field = warp * 1.8 + vec2(shallow - .5, middle - .5) * .43;
#endif
"""
OPAL_POCKETS = """#if BAKE == 2
  vec2 lightDirection = vec2(-.53, -.85);
  float shine = mix(illumination, smoothstep(.025, .90, dot(direct, vec3(.2126, .7152, .0722))), .5);
  color = color * more.b + 2. * mix(dark.rgb * dark.rgb, bright.rgb * bright.rgb, clamp(shine, 0., 1.));
#else
#if BAKE == 1
  color = vec3(0.);
  illumination = mat_layer > .5 ? 1. : 0.;
  direct = vec3(illumination);
#endif
"""
OPAL_WRITE = """#if BAKE == 1
  vec3 tones = mix(vec3(.15,.42,.50), vec3(.26,.63,.51), night);
  mat_pack0 = vec4(sqrt(clamp(.5 * color, 0., 1.)), structure);
  mat_pack1 = mat_pack0;
  mat_pack2 = vec4(.5 + field / 3., gemEmbeddedInclusions(vec3(1.), local, pixelWidth, 0., gemstone.w, tones).r
    - gemEmbeddedInclusions(vec3(0.), local, pixelWidth, 0., gemstone.w, tones).r, 1.);
#endif
#endif

"""


def before(text, mark, new):
    assert text.count(mark) == 1, mark
    return text.replace(mark, new + mark)


def baked(text):
    """Hooks for bake.glsl: the dear stones' patterns are drawn once into textures and read back."""
    if "vec3 shadeMineral(" in text:
        for call, hook in (("= jadeBody(", "= matJade("), ("= patinaBody(", "= matPatina("),
                           ("= labradoriteFlash(", "= matLabradorite(")):
            assert text.count(call) == 1, call
            text = text.replace(call, hook)
        text = text.replace("vec3 shadeMineral(", "//_BAKE_\nvec3 shadeMineral(")
        live = "  // The interference peak travels"
        assert text.count(live) == 1
        text = text.replace(live, LABRADORITE + live)
        text = before(text, "  if (profile == AMBER && amberSettings.x > 0.) {\n", AMBER_READ)
        text = before(text, "  float incidence = 1.44 * refractionBand", "#endif\n")
        text = before(text, "      float ribbons = ", "#if BAKE == 2 && MATERIAL == 7\n      float swirls = resin.a;\n#else\n")
        text = before(text, "      body = mix(vec3(.60,.28,.075)", AMBER_WRITE)
        text = before(text, "  vec3 internal = vec3(0.);\n  float fill = optics.fill;", "  float veil = 1.;\n  vec2 sparks = vec2(0.);\n")
        text = before(text, "      vec2 lattice = mat2(", GEM_READ)
        text = before(text, "  } else if (profile == AMBER) {\n#if BAKE == 2", GEM_WRITE)
        text = before(text, "    color = gemEmbeddedInclusions(color, local", GEM_SPARKS)
        text = before(text, "  }\n  if (profile == AMBER) {\n    color = color * inclusions", "#endif\n")
    if "vec3 shadeGeological(" in text:
        text = before(text, "vec3 shadeGeological(", "//_GEO_BAKE_\n")
        text = before(text, "  return mirrored * tint *", FACES)
        text = before(text, "  if (profile == GEO_DIAMOND) {\n", "#if BAKE == 2\n"
                      "  geoRead(local, screen, backdropSize, broad, fine, flow, g, ior);\n#else\n")
        text = before(text, "  // Conchoidal fracture:", "#endif\n#if BAKE == 1 && MATERIAL != 16 && MATERIAL != 21\n"
                      "  geoWrite(g);\n#endif\n\n")
    if "vec3 shadeOpal(" in text:
        text = before(text, "  vec2 p = local / scale;\n", OPAL_READ)
        text = before(text, "  float depth = material.mineral.x *", OPAL_FIELD)
        bend = "(warp * 1.8 + vec2(shallow - .5, middle - .5) * .43)"
        assert text.count(bend) == 1
        text = text.replace(bend, "field")
        text = before(text, "  // Each projected layer has", OPAL_POCKETS)
        text = before(text, "  float f0 = ", OPAL_WRITE)
    return text


def main():
    args = sys.argv[1:]
    check = args[:1] == ["--check"]
    source = Path(args[check]) / "effect/shaders"
    revision = subprocess.run(
        ["git", "-C", source, "log", "-1", "--format=%h", "--", "."], capture_output=True, text=True, check=True
    ).stdout.strip()
    stale = []
    for name, parts in FILES.items():
        text = "".join((source / part).read_text().rstrip("\n") + "\n\n" for part in parts)
        text = re.sub(r'^#include "([^"]+)"$', lambda m: (source / m[1]).read_text().rstrip("\n"), text, flags=re.M)
        head = f"// Written by import.py from Mineral Glass ({', '.join(parts)}, revision {revision}). Do not edit.\n"
        text = head + baked(looked_up(es100(text))).rstrip("\n") + "\n"
        target = Path(__file__).resolve().parent / name
        if check:
            if not target.exists() or target.read_text() != text:
                stale.append(name)
        else:
            target.write_text(text)
    if stale:
        sys.exit("not as Mineral Glass has them: " + ", ".join(stale))


main()
