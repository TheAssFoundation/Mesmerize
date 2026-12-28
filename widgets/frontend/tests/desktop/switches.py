#!/usr/bin/env python3
"""Every switch of every widget, seen: a picture as it comes and one with each switch turned over. A switch that changes nothing in the
picture is wrong. OUT/KIND.png has them side by side. bench.sh OUT run.sh switches"""
import scenario as s
import json, os, signal, subprocess, sys, time  # noqa: E401
from pathlib import Path


def picture(name, box):
    x, y, w, h = (round(n * s.SCALE) for n in box)
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'x11grab', '-video_size', f'{s.W}x{s.H}', '-draw_mouse', '0', '-i', ':' + os.environ['XN'],
                    '-frames:v', '1', '-vf', f'crop={w}:{h}:{x}:{y}', str(s.OUT / f'.{name}.png')])
    return s.OUT / f'.{name}.png'


def differ(one, two):
    raw = [subprocess.run(['ffmpeg', '-v', 'error', '-i', str(p), '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], capture_output=True).stdout for p in (one, two)]
    return sum(abs(a - b) > 40 for a, b in zip(*raw))


kinds = json.loads((Path(os.environ['M']) / 'widgets/eww/catalog.json').read_text())['widgets']
s.run('move', 'clock-1', '40', '40')
for name in list(s.layout()):
    s.run('remove', name)
watch = subprocess.Popen([*s.PROGRAM, 'watch'], stdout=open(s.OUT / 'watch.log', 'w'), stderr=subprocess.STDOUT)
time.sleep(3)
for kind, about in kinds.items():
    switches = [one for one in about.get('settings', []) if one['type'] == 'switch' and one['key'] != 'sound']
    if not switches:
        continue
    name = s.run('add', kind, '--at', '60,60').split()[-1]
    time.sleep(3 if kind == 'weather' else 2)
    box = s.box(name)
    plain = [picture('plain', box)]
    time.sleep(1.2)
    noise = differ(plain[0], picture('again', box))
    for one in switches:
        s.run('set', name, one['key'], 'off' if one['default'] else 'on')
        time.sleep(0.8)
        now = picture(one['key'], box)
        d = differ(plain[0], now)
        if (kind, one['key']) == ('analog', 'seconds'):         # the hand moves anyway: without it, two pictures are the same
            time.sleep(1.2)
            still = differ(now, picture('again', box))
            s.check(f'{kind}: {one["title"]} (still without it: {still} pixels)', still < 30)
        else:
            s.check(f'{kind}: {one["title"]} (changes {d} pixels, {noise} by itself)', d > max(30, noise * 2))
        plain.append(now)
        s.run('set', name, one['key'], 'on' if one['default'] else 'off')
        time.sleep(0.4)
    subprocess.run(['ffmpeg', '-v', 'error', '-y', *sum((['-i', str(p)] for p in plain), []), '-filter_complex', f'hstack=inputs={len(plain)}', str(s.OUT / f'{kind}.png')])
    s.run('remove', name)
watch.send_signal(signal.SIGTERM)
watch.wait(10)
s.pointer.terminate()
print(f'{len(s.bad)} wrong' if s.bad else 'all good')
sys.exit(bool(s.bad))
