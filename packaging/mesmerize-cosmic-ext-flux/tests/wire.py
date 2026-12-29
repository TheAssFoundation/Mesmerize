"""wire.py daemon.log: what the player sent to the compositor around a change of video (from WAYLAND_DEBUG=1)"""
import re, sys
t0 = None; steps = []; draws = {}; callbacks = {}; over = set(); top = {}
for line in open(sys.argv[1], errors="replace"):
    line = re.sub(r"\x1b\[[0-9;]*m", "", line)
    m = re.search(r"\[\s*([0-9.:]+)\].*-> ([a-z_0-9]+)[@#](\d+)\.(\w+)\((.*)\)", line)
    if not m: continue
    # milliseconds, or the time of day from libwayland
    t = float(m[1]) if ":" not in m[1] else sum(float(x) * f for x, f in zip(m[1].split(":"), (3600e3, 60e3, 1e3)))
    kind, n, call, args = m[2], m[3], m[4], m[5]
    if kind == "wp_alpha_modifier_v1" and call == "get_surface":
        over.add(re.findall(r"wl_surface[@#](\d+)", args)[-1])
    if kind == "wp_alpha_modifier_surface_v1" and call == "set_multiplier": steps.append((t, int(args.split(",")[-1]) / 2**32))
    if kind == "wl_surface" and call == "attach": draws.setdefault(n, []).append(t)
    if kind == "wl_surface" and call == "frame": callbacks.setdefault(n, []).append(t)
main = max((n for n in draws if n not in over), key=lambda n: len(draws[n]))
def gap(ts): return max((b - a for a, b in zip(ts, ts[1:])), default=0)
ts = draws[main]
if steps:
    a, b = steps[0][0], steps[-1][0]
    inside = lambda ts: [t for t in ts if a <= t <= b]
    s = (b - a) / 1000
    old = [t for n in over for t in draws.get(n, [])]
    print(f"fade {s:.2f} s, {len(steps)/s:.0f} steps/s; new video {len(inside(ts))/s:.1f} pictures/s, old video {len(inside(sorted(old)))/s:.1f}")
    print(f"longest wait: 1 s before {gap([t for t in ts if a-1000<=t<=a]):.0f} ms, across the change {gap([t for t in ts if a-300<=t<=a+300]):.0f} ms, across the end {gap([t for t in ts if b-300<=t<=b+300]):.0f} ms")
else: print("no fade")
last = ts[-1]
print(f"later: {len([t for t in ts if t>last-3000])/3:.1f} pictures/s, {len([t for t in callbacks.get(main,[]) if t>last-3000])/3:.0f} questions/s")
