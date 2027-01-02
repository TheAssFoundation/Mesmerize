#!/usr/bin/env python3
"""table.py RUNS : average fps and 1 % lows of every run below RUNS (folders NAME.N with MangoHud's frame log).

1 % low: the average fps of the slowest 1 % of the frames. Also the longest frame, which is what a stutter looks like."""
import collections, glob, json, os, statistics, sys, time

rows = collections.defaultdict(list)
for folder in sorted(glob.glob(os.path.join(sys.argv[1], "*.[0-9]*"))):
    logs = [f for f in glob.glob(folder + "/*.csv") if not f.endswith("_summary.csv")]
    if not logs or not os.path.exists(folder + "/to"):
        print("no frame log:", folder); continue
    lines = open(logs[0]).read().split("\n")
    head = lines[2].split(",")
    at = head.index("frametime"); gpu = head.index("gpu_load"); cpu = head.index("cpu_load")
    data = [line.split(",") for line in lines[3:] if line.count(",") == len(head) - 1]
    # only the minute between the marks; the log's clock starts at the time in its name
    start = time.mktime(time.strptime(os.path.basename(logs[0])[-23:-4], "%Y-%m-%d_%H-%M-%S"))
    mark = [float(open(os.path.join(folder, m)).read()) for m in ("from", "to")]
    clock = head.index("elapsed")
    data = [d for d in data if mark[0] <= start + float(d[clock]) / 1e9 <= mark[1]]
    if not data:
        print("no frames between the marks:", folder); continue
    times = sorted(float(d[at]) for d in data)
    slow = times[-max(1, len(times) // 100):]
    files = os.path.join(folder, "compiled")
    rows[os.path.basename(folder).rsplit(".", 1)[0]].append(dict(
        average=1000 * len(times) / sum(times), low=1000 * len(slow) / sum(slow), longest=times[-1],
        gpu=statistics.mean(float(d[gpu]) for d in data), cpu=statistics.mean(float(d[cpu]) for d in data), seconds=sum(times) / 1000,
        files=int(open(files).read()) if os.path.exists(files) else None))
print(f"{'':22}{'average fps':>26}{'1 % low':>26}{'longest frame':>16}{'card busy':>11}{'processor busy':>20}{'files compiled':>16}")
for name, runs in rows.items():
    def show(key, digits=0):
        values = [r[key] for r in runs if r[key] is not None]
        if not values: return "-"
        each = " ".join(f"{v:.{digits}f}" for v in values)
        return f"{statistics.mean(values):.{digits}f} ({each})"
    print(f"{name:22}{show('average'):>26}{show('low'):>26}{max(r['longest'] for r in runs):>13.1f} ms{statistics.mean(r['gpu'] for r in runs):>9.0f} %{show('cpu'):>20}{show('files'):>24}")
json.dump(rows, open(os.path.join(sys.argv[1], "table.json"), "w"), indent=1)
