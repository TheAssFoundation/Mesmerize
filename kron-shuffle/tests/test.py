#!/usr/bin/env python3
"""Kron Shuffle with a made-up home, Flux and ffprobe: what it plays, and how long."""
import json, os, subprocess, sys, tempfile, time
from pathlib import Path
KRON = Path(__file__).resolve().parents[1] / "kron-shuffle"
with tempfile.TemporaryDirectory() as d:
    d = Path(d); (d / "bin").mkdir(); (d / "v").mkdir(); (d / "home/.config/kron-shuffle").mkdir(parents=True); cfg = d / "home/.config/kron-shuffle/config.json"
    for n in ("a b.mp4", "c.mp4", "note.txt"): (d / "v" / n).write_text("x")
    (d / "bin/ffprobe").write_text(f"#!/bin/sh\ncat {d}/long\n"); (d / "bin/busctl").write_text(f'#!/bin/sh\nfor l; do :; done; [ "$l" = Crossfade ] && {{ cat {d}/fade || exit 1; exit; }}; echo "$(date +%s.%N) $l" >> {d}/log\n')
    for f in (d / "bin").iterdir(): f.chmod(0o755)
    env = {"HOME": str(d / "home"), "PATH": f"{d}/bin:/usr/bin"}; run = lambda *a: subprocess.run([sys.executable, KRON, *a], env=env, capture_output=True, text=True)
    cfg.write_text(json.dumps({"folder": str(d / "v"), "recursive": True}))
    assert run("plays").stdout == "   1x  a b.mp4\n   1x  c.mp4\n"
    (d / "v/plays.json").write_text('{"*": 2, "c.mp4": 5}'); assert run("plays").stdout == "   2x  a b.mp4\n   5x  c.mp4\n"
    assert run("plays", "c.mp4", "1").returncode == 0 and run("plays").stdout == "   2x  a b.mp4\n   1x  c.mp4\n"
    assert json.loads(cfg.read_text()) == {"folder": str(d / "v"), "recursive": True, "plays": {"c.mp4": 1}}, "the rest stays"
    for bad in (("nothing.mp4", "2"), ("c.mp4", "0"), ("c.mp4", "x"), ("c.mp4",)): assert run("plays", *bad).returncode != 0
    (d / "long").write_text("2.0")
    p = subprocess.Popen([sys.executable, KRON], env=env, stdout=subprocess.DEVNULL); time.sleep(13); p.terminate(); p.wait()
    log = [l.split(" ", 1) for l in (d / "log").read_text().splitlines()]; t = {}
    for (a, n), (b, _) in zip(log, log[1:]): t.setdefault(Path(n).name, []).append(float(b) - float(a))
    print(t); assert all(3.9 < x < 4.6 for x in t["a b.mp4"]) and all(1.9 < x < 2.6 for x in t["c.mp4"]), "2 x 2 s and 1 x 2 s"
    # with a cross-fade of 1.5 s the next one comes that much, and the time it needs to get ready, before the end
    (d / "long").write_text("4.0"); (d / "fade").write_text("u 1500\n"); (d / "log").unlink()
    p = subprocess.Popen([sys.executable, KRON], env=env, stdout=subprocess.DEVNULL); time.sleep(17); p.terminate(); p.wait()
    log = [l.split(" ", 1) for l in (d / "log").read_text().splitlines()]; t = {}
    for (a, n), (b, _) in zip(log, log[1:]): t.setdefault(Path(n).name, []).append(float(b) - float(a))
    print(t); assert all(6.3 < x < 6.8 for x in t["a b.mp4"]) and all(2.3 < x < 2.8 for x in t["c.mp4"]), "8 - 1.6 s and 4 - 1.6 s"
    cfg.write_text("{broken"); assert run("plays", "*", "3").returncode == 1 and cfg.read_text() == "{broken"
print("ok")
