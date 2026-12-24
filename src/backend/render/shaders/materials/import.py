#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Bring the still materials of Mineral Glass into the compositor.

    import.py MINERAL_GLASS_CHECKOUT          writes the *.glsl files beside this script
    import.py --check MINERAL_GLASS_CHECKOUT  exit 1 if they differ from what would be written

The shaders stay as Mineral Glass has them. Only what GLSL ES 1.00 (the version of smithay's vertex shader,
which a program's fragment shader has to share) lacks is rewritten: `switch` becomes if/else and the one
transpose() of a constant is written out. Not taken: gem-cut, slime, riptide, retro (AGPL).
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
        text = head + es100(text).rstrip("\n") + "\n"
        target = Path(__file__).resolve().parent / name
        if check:
            if not target.exists() or target.read_text() != text:
                stale.append(name)
        else:
            target.write_text(text)
    if stale:
        sys.exit("not as Mineral Glass has them: " + ", ".join(stale))


main()
