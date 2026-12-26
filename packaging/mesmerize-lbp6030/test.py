#!/usr/bin/python3
"""Prints nothing. Sends documents through CUPS's own pdftopdf and this filter, decodes the jobs back into pictures and
compares them with the document. Usage: test.py FILTER PPD LIB"""
import os
import subprocess
import sys
import tempfile

import numpy as np

FILTER, PPD, LIB = map(os.path.abspath, sys.argv[1:4])
sys.path.insert(0, LIB)
from lbp6030 import decode, device  # noqa: E402

W = tempfile.mkdtemp()
ENV = {"PATH": "/usr/bin", "PPD": PPD, "LBP6030_LIB": LIB, "TMPDIR": W, "PRINTER": "test", "LANG": "C.UTF-8",
       "CONTENT_TYPE": "application/pdf", "CUPS_SERVERBIN": "/usr/lib/cups"}


def pdf(name, pages, w=612, h=792):
    """a small PDF by hand: every page has text, rules, gray boxes and a mark of its own"""
    objs, kids = [], []
    font = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"
    for n in range(pages):
        s = (f"BT /F 40 Tf 60 {h - 120} Td (Page {n + 1} of {pages}) Tj ET "
             f"1 w 60 {h - 140} m {w - 60} {h - 140} l S 0.25 w 60 {h - 150} m {w - 60} {h - 150} l S "
             f"0 g 60 {h - 300} 100 100 re f 0.5 g 180 {h - 300} 100 100 re f 0 g {60 + 30 * n} 60 20 20 re f")
        objs.append(f"<< /Length {len(s)} >>\nstream\n{s}\nendstream")
        objs.append(f"<< /Type /Page /Parent 1 0 R /MediaBox [0 0 {w} {h}] /Contents {2 * n + 3} 0 R "
                    f"/Resources << /Font << /F {font} >> >> >>")
        kids.append(f"{2 * n + 4} 0 R")
    objs = [f"<< /Type /Pages /Kids [{' '.join(kids)}] /Count {pages} >>", "<< /Type /Catalog /Pages 1 0 R >>"] + objs
    out, at = b"%PDF-1.4\n", []
    for i, o in enumerate(objs, 1):
        at.append(len(out))
        out += f"{i} 0 obj\n{o}\nendobj\n".encode()
    x = len(out)
    out += f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode() + b"".join(b"%010d 00000 n \n" % a for a in at)
    out += f"trailer << /Size {len(objs) + 1} /Root 2 0 R >>\nstartxref\n{x}\n%%EOF\n".encode()
    path = os.path.join(W, name)
    open(path, "wb").write(out)
    return path


def run(path, opts="", copies=1, title="A title"):
    args = ["7", "user", title, str(copies), opts]
    a = subprocess.run(["/usr/lib/cups/filter/pdftopdf", *args, path], env=ENV, capture_output=True)
    assert a.returncode == 0 and a.stdout, a.stderr[-500:]
    b = subprocess.run([sys.executable, "-I", FILTER, *args], env=ENV, input=a.stdout, capture_output=True)
    assert b.returncode == 0, b.stderr[-800:]
    return a.stdout, b.stdout, b.stderr.decode()


def ink(page):
    """the decoded page as black share on a coarse grid"""
    a = np.minimum(decode.to_array(page), 14 if page["bpp"] == 4 else 3) / (14 if page["bpp"] == 4 else 3)
    return grid(a)


def grid(a, n=40):
    ys, xs = np.linspace(0, a.shape[0], n + 1).astype(int), np.linspace(0, a.shape[1], n + 1).astype(int)
    return np.array([[a[y0:y1, x0:x1].mean() for x0, x1 in zip(xs, xs[1:])] for y0, y1 in zip(ys, ys[1:])])


def expected(document, number, shape):
    prefix = os.path.join(W, "want")
    subprocess.run(["pdftoppm", "-r", "150", "-gray", "-f", str(number), "-l", str(number), "-singlefile", document,
                    prefix], check=True)
    d = open(prefix + ".pgm", "rb").read()
    w, h = map(int, d.split(None, 4)[1:3])
    a = 1 - np.frombuffer(d[-w * h:], np.uint8).reshape(h, w) / 255
    return grid(np.rot90(a) if w > h else a)


def check(what, path, pages, opts="", copies=1, title="A title", size=None):
    between, job, log = run(path, opts, copies, title)
    problems, info = device.validate(job)
    assert not problems and info["pages"] == pages, (what, problems, info)
    got, doc = decode.decode_job_bytes(job), os.path.join(W, "between.pdf")
    open(doc, "wb").write(between)
    worst = 0
    for i, page in enumerate(got):
        if size:
            assert (page["w"], page["bpp"]) == size, (what, page["w"], page["bpp"])
        worst = max(worst, np.abs(ink(page) - expected(doc, i + 1, None)).max())
        assert ink(page).sum() > 5, (what, "empty page")
    assert worst < 0.16, (what, "differs from the document", worst)
    assert log.count("PAGE:") == pages, log
    print(f"ok  {what}: {pages} page(s), {len(job)} bytes, largest difference {worst:.2f}")


letter = pdf("letter.pdf", 1)
check("Letter", letter, 1, "media=Letter", size=(5100, 4))
check("no options at all", letter, 1, "", size=(5100, 4))
check("as Brave sends it", letter, 1, "media=Letter Resolution=300dpi ColorModel=Grayscale Duplex=None "
      "print-color-mode=color finishings=3 number-up=1", size=(5100, 4))
check("three pages", pdf("three.pdf", 3), 3, "media=Letter")
check("two copies", pdf("two.pdf", 2), 4, "media=Letter collate=true", copies=2)
check("only page 2", pdf("range.pdf", 3), 1, "media=Letter page-ranges=2")
check("two pages on a sheet", pdf("nup.pdf", 4), 2, "media=Letter number-up=2")
check("landscape", pdf("wide.pdf", 1, 792, 612), 1, "media=Letter")
check("A4", pdf("a4.pdf", 1, 595, 842), 1, "PageSize=A4", size=(4958, 4))
check("A4, asked for as media", pdf("a4m.pdf", 1, 595, 842), 1, "media=A4", size=(4958, 4))
check("A4, by its standard name", pdf("a4n.pdf", 1, 595, 842), 1, "media=iso_a4_210x297mm", size=(4958, 4))
check("envelope", pdf("env.pdf", 1, 297, 684), 1, "PageSize=Env10", size=(2483, 2))
check("heavy paper", letter, 1, "media=Letter MediaType=Heavy", size=(5100, 2))
check("a title in every script, very long", letter, 1, "media=Letter", title="Ünï 日本語 🖨\n" * 60)
_, normal, _ = run(letter, "media=Letter")
_, saved, _ = run(letter, "media=Letter TonerSave=True")
assert ink(decode.decode_job_bytes(saved)[0]).sum() < ink(decode.decode_job_bytes(normal)[0]).sum(), "toner save"
print("ok  toner save uses less")
r = subprocess.run([sys.executable, "-I", FILTER, "1", "u", "t", "1", ""], env=ENV, input=b"rubbish", capture_output=True)
assert r.returncode == 1 and r.stdout == b"" and b"ERROR:" in r.stderr, r
print("ok  a broken document is an error and sends nothing")
subprocess.run(["rm", "-rf", "--", W], check=True)
print("ALL OK")
