#!/usr/bin/env python3
"""What the widgets cost at rest: processor time and memory of the service, eww and the feeds. bench.sh OUT run.sh load"""
import scenario as s
import json, os, signal, subprocess, time  # noqa: E401
from pathlib import Path


def family(root):
    rows = [line.split() for line in subprocess.run(['ps', '-eo', 'pid=,ppid='], capture_output=True, text=True).stdout.splitlines()]
    found, more = {root}, True
    while more:
        new = {int(p) for p, up in rows if int(up) in found} - found
        found, more = found | new, bool(new)
    return found


def cost(root):
    total, memory = {}, 0
    for pid in family(root):
        try:
            stat = Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split()
            total[Path(f'/proc/{pid}/comm').read_text().strip()] = total.get(Path(f'/proc/{pid}/comm').read_text().strip(), 0) + sum(map(int, stat[11:15]))
            memory += int(next(row.split()[1] for row in Path(f'/proc/{pid}/smaps_rollup').read_text().splitlines() if row.startswith('Pss:')))
        except (FileNotFoundError, ProcessLookupError):
            pass
    return total, memory


def measure(what, seconds=40):
    watch = s.service()
    time.sleep(8)
    before, _ = cost(watch.pid)
    time.sleep(seconds)
    after, memory = cost(watch.pid)
    parts = {name: round((ticks - before.get(name, 0)) / os.sysconf('SC_CLK_TCK') / seconds * 100, 2) for name, ticks in after.items()}
    print(f'{what}: {sum(parts.values()):.2f} % of one processor thread {parts}, {memory / 1024:.0f} MB', flush=True)
    watch.send_signal(signal.SIGTERM)
    watch.wait(10)


measure('the four widgets one starts with')
kinds = json.loads((Path(os.environ['M']) / 'widgets/eww/catalog.json').read_text())['widgets']
for kind in kinds:
    if not any(one.startswith(kind + '-') for one in s.layout() or ['clock-', 'calendar-', 'weather-', 'controls-']):
        s.run('add', kind)
print(len(s.layout()), 'widgets now')
measure('one of every kind')
s.pointer.terminate()
