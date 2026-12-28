#!/usr/bin/env python3
"""See full.sh."""
import json, os, signal, subprocess, sys, time  # noqa: E401
from pathlib import Path

M, OUT = Path(os.environ['M']), Path(os.environ['OUT'])
sys.path.insert(0, str(M / 'widgets/frontend'))
from mesmerize_widgets import desk, model  # noqa: E402
from mesmerize_widgets.cli import Session  # noqa: E402

W, H, PANEL, bad = int(os.environ['W']), int(os.environ['H']), 40, 0
FACE = ('org.gnome.desktop.interface', 'text-scaling-factor')
kinds = json.loads((M / 'widgets/eww/catalog.json').read_text())['widgets']
only = os.environ.get('ONLY', '').split() or list(kinds)
file = Path(os.environ['XDG_CONFIG_HOME']) / 'mesmerize/widgets.json'
sizes = []
for kind in only:
    w, h = kinds[kind]['size']
    sizes.append((w + kinds[kind].get('each', [0, 0])[1] * 4, h))
out = [dict(id=f'{kind}-1', kind=kind, screen=0, anchor='top left', x=x, y=y, w=w, h=h, display='', settings={})
       for kind, (x, y, w, h) in zip(only, model.grid(sizes, (W, H - PANEL)))]
file.write_text(json.dumps({'version': 1, 'widgets': out}))


def check(what, good, more=''):
    global bad
    bad += not good
    print(('ok    ' if good else 'WRONG ') + what + (f'  {more}' if more and not good else ''), flush=True)


def shot(name):
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'x11grab', '-video_size', f'{W}x{H}', '-draw_mouse', '0', '-i', ':' + os.environ['XN'],
                    '-frames:v', '1', str(OUT / f'{name}.png')])


def larger(factor):
    os.environ['MESMERIZE_WIDGETS_TEXT'] = str(14 * float(factor))      # for this program; the widgets hear it from the system
    subprocess.run(['gsettings', 'set', *FACE, str(factor)])


def look(name, area):
    session = Session(str(M / 'widgets/eww'), str(file))
    layout, text = session.layout(), desk.text()
    real, needs = place.sizes(), place.needs()
    check(f'{name}: the room without the panel is known', desk.sizes() == [area], (desk.sizes(), area))
    boxes = {widget.id: model.box_of(widget, area) for widget in layout.known()}
    wrong = {one: (box[2:], real.get(one)) for one, box in boxes.items() if real.get(one) != box[2:]}
    check(f'{name}: all {len(boxes)} as large as they should be', not wrong, wrong)
    check(f'{name}: none off the edge', all(box[0] >= 0 and box[1] >= 0 and box[0] + box[2] <= area[0] and box[1] + box[3] <= area[1] for box in boxes.values()), boxes)
    check(f'{name}: none on another', not any(model._overlap(boxes[a], boxes[b]) for a in boxes for b in boxes if a < b), boxes)
    small = [widget.id for widget in layout.known() if round(14 * model.scale(widget, layout.kind(widget)), 1) < round(14 * text, 1)]
    check(f'{name}: no text smaller than the system\'s ({14 * text:.0f} px)', not small, small)
    may = {'controls-1': 1, 'music-1': 2, 'wallpaper-1': 1, 'games-1': 1, 'photo-1': 1}
    print('      cut with dots:', ' '.join(f'{one}:{needs[one][2]}' for one in boxes if needs[one][2] > may.get(one, 0)) or 'only names from outside', flush=True)
    print('      scroll:', ' '.join(one for one, box in boxes.items() if needs[one][0] > box[2] or needs[one][1] > box[3]) or 'none', flush=True)
    return boxes


subprocess.run(['gsettings', 'set', FACE[0], 'font-name', 'Mesmerize Sans Outline 10.5'])       # 14 pixels
larger(1)
panel = subprocess.Popen([sys.executable, '-c', f"""
import time, gi
gi.require_version('Gtk', '3.0'); gi.require_version('GtkLayerShell', '0.1')
from gi.repository import Gtk, GtkLayerShell as L
time.sleep(5)
w = Gtk.Window(); L.init_for_window(w); L.set_exclusive_zone(w, {PANEL}); w.set_size_request(-1, {PANEL}); w.add(Gtk.Label(label='panel'))
[L.set_anchor(w, e, True) for e in (L.Edge.TOP, L.Edge.LEFT, L.Edge.RIGHT)]; w.show_all(); Gtk.main()"""])
watch = subprocess.Popen([sys.executable, '-I', str(M / 'widgets/frontend/mesmerize-widgets'), 'watch'], stdout=open(OUT / 'watch.log', 'w'), stderr=subprocess.STDOUT,
                         env={key: value for key, value in os.environ.items() if key != 'MESMERIZE_WIDGETS_TEXT'})
time.sleep(9)
place = desk.Place(desk.runtime() + '/place')
before = place.sizes()
saved = file.read_bytes()
for factor in os.environ.get('SCALES', '3').split():
    larger(factor)
    time.sleep(3)
    boxes = look(f'text x{factor}', (W, H - PANEL))
    shot(f'x{factor}')
    high = {one: box for one, box in boxes.items() if place.needs()[one][1] > box[3] + 20 and one in ('calendar-1', 'weather-1')}
    for one, (left, top, wide, tall) in list(high.items())[:1]:         # the wheel over it, and back
        grab = ['ffmpeg', '-v', 'error', '-y', '-f', 'x11grab', '-video_size', f'{wide - 40}x{tall - 40}', '-draw_mouse', '0',
                '-i', f':{os.environ["XN"]}+{left + 20},{top + PANEL + 20}', '-frames:v', '1', '-f', 'rawvideo', '-pix_fmt', 'gray', '-']
        still = [subprocess.run(grab, capture_output=True).stdout for _ in (0, 1)]
        subprocess.run([sys.executable, str(Path(__file__).with_name('ptr.py'))], text=True,
                       input=f'at {left + wide / 2} {top + PANEL + tall - 40}\n' + 'click 5\n' * 8 + 'wait 1\n')
        shot(f'x{factor}-wheel')
        moved = subprocess.run(grab, capture_output=True).stdout
        changed = [sum(abs(m - n) > 60 for m, n in zip(still[0], then)) for then in (still[1], moved)]
        check(f'text x{factor}: the wheel brings up the rest of {one}', changed[1] > 20 * max(changed[0], 50), changed)
editor = subprocess.Popen([sys.executable, '-I', str(M / 'widgets/frontend/mesmerize-widgets'), 'edit'])
time.sleep(3)
shot('edit')
check('edit mode moves nothing by itself', place.sizes() == {one: box[2:] for one, box in boxes.items()} and file.read_bytes() == saved)
subprocess.run([sys.executable, '-I', str(M / 'widgets/frontend/mesmerize-widgets'), 'finish'])
editor.wait(10)
larger(1)
time.sleep(3)
check('normal again: as before', place.sizes() == before, (place.sizes(), before))
check('the layout file was not touched', file.read_bytes() == saved)
shot('back')
for one in (watch, panel):
    one.send_signal(signal.SIGTERM)
    one.wait(10)
print(f'{bad} wrong' if bad else 'all good')
sys.exit(bool(bad))
