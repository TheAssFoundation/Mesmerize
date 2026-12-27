# SPDX-License-Identifier: GPL-3.0-only
"""Drives the guest of guest.sh: keys in, pictures of the display out."""
import json, os, socket, sys, threading, time
from pathlib import Path

KEYS = {"\n": "ret", " ": "spc", "\t": "tab"}


class Guest:
    def __init__(self):
        self.qmp, self.work, self.out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
        for _ in range(100):
            try:
                self.s = socket.socket(socket.AF_UNIX); self.s.connect(self.qmp); break
            except OSError:
                time.sleep(0.1)
        self.f = self.s.makefile("rw"); self.f.readline(); self.lock = threading.Lock()
        self.do("qmp_capabilities"); self.t0 = time.monotonic(); self.failed = []

    def do(self, command, **args):
        with self.lock:
            self.f.write(json.dumps({"execute": command, "arguments": args}) + "\n"); self.f.flush()
            while True:
                answer = json.loads(self.f.readline())
                if "return" in answer: return answer["return"]
                if "error" in answer: raise RuntimeError(answer["error"])

    def shot(self, name):
        path = self.out / f"{name}.ppm"; self.do("screendump", filename=str(path)); return path

    def film(self, name, seconds, every=0.04):
        """Pictures as fast as `every`; returns [(seconds since the start, file)]."""
        folder = self.out / name; folder.mkdir(); start = time.monotonic(); frames = []
        while (now := time.monotonic() - start) < seconds:
            path = folder / f"{int(now * 1000):06}.ppm"; self.do("screendump", filename=str(path)); frames.append((now, path))
            time.sleep(max(0, every - (time.monotonic() - start - now)))
        return frames

    def key(self, *keys):
        self.do("send-key", keys=[{"type": "qcode", "data": k} for k in keys]); time.sleep(0.12)

    def type(self, text):
        for c in text: self.key(KEYS.get(c, c))

    def login(self, password="test", user="kim", tries=4):
        """Types the password until the session is there; says how often. On a busy computer the form comes later than the
        greeter's process, and keys typed before that go nowhere."""
        for n in range(1, tries + 1):
            self.type(password + "\n")
            if self.until(f"loginctl list-sessions --no-legend | grep -w {user} | grep -w seat0", user, 8):
                print(f"       logged in at try {n}"); return n
        return 0

    def run(self, script, wait=30):
        self.n = getattr(self, "n", 0) + 1; cmd = self.work / f"cmd{self.n}" # a new name each time: the guest caches names
        cmd.with_suffix(".part").write_text(script); cmd.with_suffix(".part").rename(cmd)
        for _ in range(wait * 20):
            if cmd.with_suffix(".done").exists(): return cmd.with_suffix(".out").read_text()
            time.sleep(0.05)
        return "(no answer)"

    def until(self, script, wanted, limit=60):
        end = time.monotonic() + limit
        while time.monotonic() < end:
            if wanted in (answer := self.run(script)): return True
            time.sleep(0.5)
        print("still:", answer); return False

    def check(self, what, good, more=""):
        print(f"{time.monotonic() - self.t0:6.1f} {'ok  ' if good else 'FAIL'} {what} {more}", flush=True)
        if not good: self.failed.append(what)
        return good

    def end(self):
        try: self.do("quit")
        except Exception: pass
        print("PASSED" if not self.failed else f"{len(self.failed)} FAILED"); sys.exit(bool(self.failed))


def pixels(path):
    data = Path(path).read_bytes(); head = data.split(b"\n", 3); w, h = map(int, head[1].split()); return w, h, head[3]


def brightness(path):
    w, h, d = pixels(path); part = d[::997]; return sum(part) / max(1, len(part))


def difference(a, b, box=None):
    """Mean difference of two pictures (0 to 255), within box = x0, y0, x1, y1 as parts of the display."""
    (w, h, da), (_, _, db) = pixels(a), pixels(b)
    if len(da) != len(db): return 255.0
    x0, y0, x1, y1 = box or (0, 0, 1, 1); total = n = 0
    for y in range(int(y0 * h), int(y1 * h), 3):
        for x in range(int(x0 * w), int(x1 * w), 3):
            i = (y * w + x) * 3; total += abs(da[i + 1] - db[i + 1]); n += 1
    return total / max(1, n)
