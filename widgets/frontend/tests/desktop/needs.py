#!/usr/bin/env python3
"""Every widget at its least size, with the longest words that may come: nothing may be cut and no text may be smaller than the
system's. Prints what the content needs beside what the catalog says ("need"). OUT/least.png is what it looks like."""
import json, os, signal, subprocess, sys, time  # noqa: E401
from pathlib import Path

M, OUT = Path(os.environ['M']), Path(os.environ['OUT'])
sys.path.insert(0, str(M / 'widgets/frontend'))
from mesmerize_widgets.desk import Place  # noqa: E402

kinds = json.loads((M / 'widgets/eww/catalog.json').read_text())['widgets']
more = {'clock': [{'hours': '12', 'seconds': True, 'zone': 'America/Argentina/ComodRivadavia'}, {}], 'analog': [{'zone': 'Asia/Tokyo'}],
        'photo': [{'folder': '/nowhere/with/a/very/long/name/for/a/folder'}],
        'shortcuts': [{'apps': ['com.system76.CosmicFiles.desktop', 'com.system76.CosmicTerm.desktop', 'com.system76.CosmicSettings.desktop', 'steam.desktop']}],
        'note': [{'text': 'W' * 300 if os.environ.get('LONG') == 'W' else 'Donaudampfschifffahrtsgesellschaft and other words that have to break somewhere'}]}
x, y, col, out = 10, 10, 0, []
for kind, one in kinds.items():
    for number, settings in enumerate(more.get(kind, [{}])):
        w, h = (w0 := one['min']) if 'each' not in one else [one['min'][0] + 4 * one['each'][1], one['min'][1]] if not os.environ.get('BIG') else one['size']
        if y + h > int(os.environ['H']) - 10:
            x, y, col = x + col + 60, 10, 0
        out.append(dict(id=f'{kind}-{number + 1}', kind=kind, screen=0, anchor='top left', x=x, y=y, w=w, h=h, display='', settings=settings))
        y, col = y + h + 10, max(col, w)
file = Path(os.environ['XDG_CONFIG_HOME']) / 'mesmerize/widgets.json'
file.write_text(json.dumps({'version': 1, 'widgets': out}))
watch = subprocess.Popen([sys.executable, '-I', str(M / 'widgets/frontend/mesmerize-widgets'), 'watch'], stdout=open(OUT / 'watch.log', 'w'), stderr=subprocess.STDOUT)
time.sleep(9)
place, bad = Place(os.environ['XDG_RUNTIME_DIR'] + '/mesmerize-widgets/place'), 0
needs, sizes = place.needs(), place.sizes()
for one in out:
    need, real, said = needs.get(one['id'], (0, 0, -1)), sizes.get(one['id']), (one['w'], one['h'])
    cut = need[2] if len(need) > 2 else -1
    may = {'controls-1': 1, 'music-1': 2, 'wallpaper-1': 1, 'games-1': 1, 'photo-1': 1}     # names from outside
    grown = float(os.environ.get('MESMERIZE_WIDGETS_TEXT') or 14) > 14      # then it is larger than the file says
    good = real and (real[0] >= said[0] and real[1] >= said[1] if grown else real == said) and 0 <= cut <= may.get(one['id'], 0) and need[0] <= real[0] and need[1] <= real[1]
    bad += not good
    print(('ok    ' if good else 'WRONG ') + f'{one["id"]:<14} needs {need[0]} x {need[1]}, has {said[0]} x {said[1]}, is {real}, {cut} cut', flush=True)
subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'x11grab', '-video_size', f'{os.environ["W"]}x{os.environ["H"]}', '-draw_mouse', '0', '-i', ':' + os.environ['XN'],
                '-frames:v', '1', str(OUT / 'least.png')])
watch.send_signal(signal.SIGTERM)
watch.wait(10)
print(f'{bad} wrong' if bad else 'all good')
sys.exit(bool(bad))
