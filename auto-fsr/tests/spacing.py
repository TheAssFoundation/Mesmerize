"""How even the pictures shown are: spacing.py OUT. Reads the marks of films.sh and the compositor's trace."""
import re, sys, datetime as d, numpy as np
o = sys.argv[1]; P = lambda s: d.datetime.fromisoformat(s.replace("Z", "+00:00")).replace(tzinfo=None).timestamp()
shown = [P(m[1]) for m in re.finditer(r"(\d{4}-\S+Z).*?Auto FSR: shown", re.sub(r"\x1b\[[0-9;]*m", "", open(o + "/comp.log", errors="replace").read()))]
marks = {(a, b): P(t) for a, b, t in re.findall(r"MARK (\w+) (\w+) (\S+)", open(o + "/script.log").read())}
for on in ("false", "true"):
    if (on, "start") not in marks: continue
    s = np.array([t for t in shown if marks[on, "start"] <= t < marks[on, "end"]])
    if len(s) < 3: print(on, "nothing shown by the helper"); continue
    g = np.diff(s) * 1000; print(f"{on}: {len(s)/(marks[on,'end']-marks[on,'start']):.1f} pictures a second; from one to the next: median {np.median(g):.1f} ms, 1% {np.percentile(g,1):.1f}, 99% {np.percentile(g,99):.1f}, longest {g.max():.1f}")
