#!/usr/bin/env python3
"""Put the Mesmerize name on a COSMIC component's source tree (run from a PKGBUILD's prepare()).

    rebrand.py SOURCE_DIR            change the names in place, print what changed
    rebrand.py --check SOURCE_DIR    list what still says COSMIC to the user; exit 1 if anything does

Changed: what a person reads. Translations (*.ftl), desktop entries, AppStream metadata, window titles and
About pages (whose repository and support links go to Mesmerize, so System76 does not get our bugs).
Kept: everything programs read (com.system76.* ids, cosmic-* commands, config names, Categories=,
OnlyShowIn=), every copyright and licence notice, and System76 as the developers on the About pages.
"""
import re
import sys
from pathlib import Path

NAME, REPO = "Mesmerize", "https://github.com/TheAssFoundation/Mesmerize"
MARK = re.compile(r"\bCOSMIC\b")
STRING = re.compile(r'"(?:[^"\\\n]|\\.)*"')
KEEP = re.compile(r"COSMIC Flatpak")  # the real name of System76's own Flatpak remote
SKIP = {".git", "target", "debian", "vendor", "tests", "examples"}


def mark(text):
    held = KEEP.sub("\0", text)
    return MARK.sub(NAME, held).replace("\0", "COSMIC Flatpak")


def words(text):
    """Translations glue endings to the name (COSMICin, COSMICu, COSMIC設定), and some write it Cosmic."""
    held = KEEP.sub("\0", text)
    return re.sub(r"COSMIC(?![A-Z_])|\bCosmic\b", NAME, held).replace("\0", "COSMIC Flatpak")


def ftl(text):
    out = []
    for line in text.split("\n"):
        head, eq, value = line.partition("=")
        if line.startswith("#"):
            out.append(line)
        elif eq and re.fullmatch(r"\s*\.?[A-Za-z][\w-]*\s*", head):
            out.append(head + eq + words(value))
        else:
            out.append(words(line))
    return "\n".join(out)


def desktop(text):
    return "\n".join(
        mark(l) if re.match(r"(Name|GenericName|Comment|Keywords)(\[[^]]*\])?=", l) else l for l in text.split("\n"))


def metainfo(text):
    text = re.sub(r"<!--.*?-->|>[^<]*<", lambda m: m[0] if m[0].startswith("<!") else mark(m[0]), text, flags=re.S)
    text = re.sub(r"(<url type=\"(homepage|bugtracker)\">)[^<]*",
                  lambda m: m[1] + REPO + ("/issues" if m[2] == "bugtracker" else ""), text)
    text = re.sub(r"\n[^\n]*<update_contact>[^\n]*</update_contact>", "", text)
    text = re.sub(r"<developer_name>[^<]*<", "<developer_name>The Ass Foundation, from work by System76<", text)
    return re.sub(r"(<developer id=\")[^\"]*(\">\s*<name[^>]*>)[^<]*",
                  r"\1net.mesmerize\2The Ass Foundation, from work by System76", text)


def rust(text):
    def literal(m):
        s = m[0].replace("Cosmic theme bundle", NAME + " theme bundle")
        return re.sub(r"\bCOSMIC(?= [A-Za-z{])(?! Flatpak)", NAME, s)
    text = "\n".join(l if l.lstrip().startswith("//") else STRING.sub(literal, l) for l in text.split("\n"))
    text = re.sub(r'(\(\s*fl!\("repository"\),\s*)"https://github\.com/pop-os/[^"]*"', rf'\1"{REPO}"', text)
    text = re.sub(r'(\(\s*fl!\("support"\),\s*)"https://github\.com/pop-os/[^"]*"', rf'\1"{REPO}/issues"', text)
    return re.sub(r'\.author\("((?:Bryan Hyland and )?System76)"\)',
                  r'.author("The Ass Foundation, from work by \1")', text)


def kind(path):
    n = path.name
    if n.endswith(".ftl"):
        return ftl
    if n.endswith((".desktop", ".desktop.in")):
        return desktop
    if n.endswith((".metainfo.xml", ".appdata.xml")):
        return metainfo
    return rust if n.endswith(".rs") and n != "build.rs" else None


def files(root):
    for p in sorted(root.rglob("*")):
        if p.is_file() and not p.is_symlink() and not SKIP & set(p.relative_to(root).parts) and kind(p):
            yield p


def main():
    check = "--check" in sys.argv
    root = Path([a for a in sys.argv[1:] if a != "--check"][0])
    changed = 0
    for p in files(root):
        old = p.read_text(encoding="utf-8")
        new = kind(p)(old)
        if new == old:
            continue
        lines = sum(a != b for a, b in zip(old.split("\n"), new.split("\n")))
        print(f"{'left' if check else 'changed'}: {p.relative_to(root)} ({lines} lines)")
        changed += 1
        if not check:
            p.write_text(new, encoding="utf-8")
            assert kind(p)(new) == new, f"not stable: {p}"
    print(f"{changed} files")
    if check and changed:
        sys.exit(1)
    if not check and not changed:
        sys.exit("nothing to rebrand: did upstream move the names?")


main()
