#!/usr/bin/env python3
"""Edit mode on the real compositor, with a real pointer and keyboard. Run inside bench.sh; see README.md.

Every check reads what came of it: the layout file, the sizes the windows really have, or a picture."""
import json
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent))
from mesmerize_widgets.desk import Place  # noqa: E402

OUT, STAGE, W, H = Path(os.environ['OUT']), Path(os.environ['STAGE']), int(os.environ['W']), int(os.environ['H'])
SCALE = float(os.environ.get('SCALE', '1'))
FILE = Path(os.environ['XDG_CONFIG_HOME']) / 'mesmerize/widgets.json'
PROGRAM = [sys.executable, '-I', str(HERE.parent.parent / 'mesmerize-widgets')]
place = Place(os.environ['XDG_RUNTIME_DIR'] + '/mesmerize-widgets/place')
LEAST = tuple(json.loads((HERE.parent.parent.parent / 'eww/catalog.json').read_text())['widgets']['clock']['min'])
bad = []
pointer = subprocess.Popen([sys.executable, str(HERE / 'ptr.py')], stdin=subprocess.PIPE, text=True, bufsize=1)
SW, SH = W / SCALE, H / SCALE       # the screen in the pixels widgets are counted in


def do(*lines, wait=0.35):
    """Pointer and keyboard; places are in widget pixels. Returns when all of it was done."""
    mark = OUT / '.mark'
    mark.unlink(missing_ok=True)
    for line in lines:
        words = line.split()
        if words[0] in ('at', 'glide'):
            words[1:3] = [str(float(words[1]) * SCALE), str(float(words[2]) * SCALE)]
            line = ' '.join(words)
        pointer.stdin.write(line + '\n')
    pointer.stdin.write(f'touch {mark}\n')
    end = time.time() + 30
    while not mark.exists() and time.time() < end:
        time.sleep(0.02)
    time.sleep(wait)


def run(*words):
    done = subprocess.run([*PROGRAM, *words], capture_output=True, text=True, timeout=40)
    return done.stdout.strip() + done.stderr.strip()


def layout():
    try:
        return {one['id']: one for one in json.loads(FILE.read_text())['widgets']}
    except FileNotFoundError:
        return {}


def box(name):
    one = layout()[name]
    x = one['x'] if 'left' in one['anchor'] else SW - one['x'] - one['w']
    y = one['y'] if 'top' in one['anchor'] else SH - one['y'] - one['h']
    return round(x), round(y), one['w'], one['h']


def shot(name):
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-f', 'x11grab', '-video_size', f'{W}x{H}', '-draw_mouse', '0', '-i', ':' + os.environ['XN'],
                    '-frames:v', '1', str(OUT / f'{name}.png')])


def check(what, got, want=True):
    good = want(got) if callable(want) else got == want
    print(('ok    ' if good else 'WRONG ') + what + ('' if good else f': got {got!r}' + ('' if callable(want) else f', wanted {want!r}')), flush=True)
    if not good:
        bad.append(what)


def close_to(*want, by=2):
    return lambda got: all(abs(a - b) <= by for a, b in zip(got, want))


def edit():
    process = subprocess.Popen([sys.executable, str(HERE / 'editor.py')], stdout=open(OUT / 'edit.log', 'a'), stderr=subprocess.STDOUT)
    end = time.time() + 10
    while run('status') != 'editing' and time.time() < end:
        time.sleep(0.1)
    time.sleep(0.8)
    return process


def service():
    process = subprocess.Popen([*PROGRAM, 'watch'], stdout=open(OUT / 'watch.log', 'a'), stderr=subprocess.STDOUT)
    end = time.time() + 15
    while len(place.sizes()) < max(1, len(layout()) or 4) and time.time() < end:
        time.sleep(0.1)
    time.sleep(1)
    return process


def press(editor, words, which=0, wait=0.6):
    """Click the button with these words; tells when there is none."""
    path = OUT / 'buttons.json'
    for _ in range(12):
        path.unlink(missing_ok=True)
        os.kill(editor.pid, signal.SIGUSR2)
        end = time.time() + 3
        while not path.exists() and time.time() < end:
            time.sleep(0.02)
        there = json.loads(path.read_text()) if path.exists() else []
        found = [one for one in there if one['words'].startswith(words)]
        if not found:
            check(f'a button "{words}"', [one['words'] for one in there], words)
            return
        one = found[which]
        top, end = one['seen']
        if top + 8 < one['y'] < end - 8:
            do(f'at {one["x"]} {one["y"]}', 'click', wait=wait)
            return
        up = one['y'] <= top + 8        # the wheel, as a person would; near the edge, where no list inside the pane takes it
        do(f'at {one["x"]} {top + 10 if up else (top + end) / 2}', 'click 4' if up else 'click 5', wait=0.4)
    check(f'the wheel reaches "{words}"', one['y'], one['seen'])


def green(x, y):
    """Whether the test's green window is what one sees here (a little darker while editing)."""
    shot('.now')
    done = subprocess.run(['ffmpeg', '-v', 'error', '-i', str(OUT / '.now.png'), '-vf', f'crop=1:1:{int(x * SCALE)}:{int(y * SCALE)}',
                           '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], capture_output=True).stdout
    return done[1] > 150 and done[0] < 40 and done[2] < 40


def drag(name, part, across, down, *before_up, up=True):
    x, y, w, h = box(name)
    at = {'move': (x + 40, y + h - 30), 'n': (x + w / 2, y + 3), 's': (x + w / 2, y + h - 3), 'w': (x + 3, y + h / 2), 'e': (x + w - 3, y + h / 2),
          'nw': (x + 6, y + 6), 'ne': (x + w - 6, y + 6), 'sw': (x + 6, y + h - 6), 'se': (x + w - 6, y + h - 6)}[part]
    do(f'at {at[0]} {at[1]}', 'down', f'glide {at[0] + across} {at[1] + down} .35', *before_up, *(['up'] if up else []))


def main():
    watch = service()
    check('the desktop starts with four widgets', sorted(place.sizes()), ['calendar-1', 'clock-1', 'controls-1', 'weather-1'])
    check('nothing is written before something is changed', FILE.exists(), False)
    shot('desktop')
    do(f'at {SW - 300} 90', 'down', f'glide {SW - 900} 300 .3', 'up')
    check('without edit mode nothing can be moved', FILE.exists(), False)
    editor = edit()
    shot('edit')
    run('move', 'clock-1', '400', '300')
    os.kill(editor.pid, signal.SIGTERM)
    editor.wait(5)
    check('"finish" and the like end edit mode', run('status'), 'not editing')
    editor = edit()

    drag('clock-1', 'move', 163, 101)
    check('a drag moves the widget', box('clock-1'), close_to(563, 401, 300, 140))
    drag('clock-1', 'move', 60 - box('clock-1')[0] - 37, 0)
    check('... and pulls it to a line near by (16 from the edge)', box('clock-1')[0], 16)
    drag('clock-1', 'move', -300, -900)
    check('... but never off the screen', box('clock-1')[:2], (0, 0))
    drag('clock-1', 'move', SW / 2 - 150 + 6, 300)
    check('the middle of the screen pulls', box('clock-1')[0], round(SW / 2 - 150))
    x, y, w, h = box('calendar-1')
    drag('clock-1', 'move', x - 300 - 16 - 5 - box('clock-1')[0], y + 6 - box('clock-1')[1], up=False)
    shot('guides')
    do('up')
    check('another widget pulls: 16 beside it, tops in line', box('clock-1')[:2], (x - 316, y))

    run_from = {'n': (0, -60), 's': (0, 60), 'w': (-60, 0), 'e': (60, 0), 'nw': (-50, -30), 'ne': (50, -30), 'sw': (-50, 30), 'se': (50, 30)}
    for part, (across, down) in run_from.items():
        do('key Escape') if run('status') != 'editing' else None
        run('finish')
        editor.wait(5)
        run('move', 'clock-1', '500', '400')
        run('resize', 'clock-1', '307', '143')
        editor = edit()
        drag('clock-1', part, across, down)
        want = [500, 400, 307, 143]
        if 'n' in part:
            want[1], want[3] = want[1] + down, want[3] - down
        if 's' in part:
            want[3] += down
        if 'w' in part:
            want[0], want[2] = want[0] + across, want[2] - across
        if 'e' in part:
            want[2] += across
        check(f'the {part} handle', box('clock-1'), close_to(*want, by=9))
        time.sleep(0.2)
        check('  ... and the widget really is that large', place.sizes().get('clock-1'), box('clock-1')[2:])
    drag('clock-1', 'se', 700, 400, up=False)
    shot('resize')
    do('up')
    big = box('clock-1')
    check('dragged large, everything in it grows', place.sizes()['clock-1'], big[2:])
    drag('clock-1', 'se', -2000, -2000)
    check('dragged small, it stops at its least size', box('clock-1')[2:], LEAST)
    check('  ... which the window can really be', place.sizes()['clock-1'], LEAST)
    check('  ... with no text cut and none smaller than the system\'s', place.needs()['clock-1'][2], 0)

    was = FILE.read_text()
    drag('clock-1', 'move', 300, 200, 'key Escape', 'glide 100 100 .2')
    check('Escape takes the drag back', (FILE.read_text() == was, run('status')), (True, 'editing'))
    drag('clock-1', 'e', 300, 0, 'key Escape')
    check('Escape takes a resize back, too', (FILE.read_text() == was, place.sizes()['clock-1']), (True, LEAST))
    do('hold Control_L', 'key z', 'let Control_L')
    check('Ctrl+Z goes one step back', box('clock-1')[2:], big[2:])
    press(editor, 'Undo')
    check('so does the Undo button', box('clock-1')[2] < big[2], True)

    # settings
    def gear(name):
        x, y, w, _h = box(name)
        do(f'at {x + w - 8 - 32 - 8 - 16} {y + 8 + 16}', 'click', wait=0.7)
    gear('clock-1')
    shot('settings-clock')
    press(editor, '12 hours')
    check('12 hours is one click', layout()['clock-1']['settings'], {'hours': '12'})
    press(editor, 'Seconds')
    check('a switch', layout()['clock-1']['settings'], {'hours': '12', 'seconds': True})
    press(editor, 'Type a large city')
    do('type tokyo', wait=0.5)
    press(editor, 'Tokyo')
    check('a clock for another city', layout()['clock-1']['settings'].get('zone'), 'Asia/Tokyo')
    shot('settings-clock-set')
    do('key Escape')
    check('Escape closes the settings, not edit mode', run('status'), 'editing')
    press(editor, 'Undo')
    check('Undo takes the settings back as one step', layout()['clock-1']['settings'], {})
    gear('weather-1')
    press(editor, '°C')
    press(editor, 'Type a town')
    do('type testville', wait=1.2)
    press(editor, 'Testville')
    shot('settings-weather')
    press(editor, 'Done', which=1)
    check('the weather of another town, in °C', layout()['weather-1']['settings'],
          {'unit': 'c', 'place': {'name': 'Testville', 'lat': 40.0, 'lon': -75.0}})

    # add and remove
    press(editor, 'Add widgets')
    shot('gallery')
    before = set(layout())
    press(editor, 'Quick controls', wait=0.4)
    check('what may be there only once cannot be added twice', set(layout()), before)
    press(editor, 'Note')
    new = set(layout()) - before
    check('Add widgets puts one more on the desktop', new, {'note-1'})
    check('  ... and it is there', 'note-1' in place.sizes())
    gear('note-1')
    do('type Buy milk', wait=0.6)
    check('a note is written in its settings', layout()['note-1']['settings'], {'text': 'Buy milk'})
    do('key Escape')
    shot('note')
    x, y, w, h = box('note-1')
    do(f'at {x + w - 24} {y + 24}', 'click', wait=0.8)
    check('its cross takes it off', ('note-1' in layout(), 'note-1' in place.sizes()), (False, False))
    press(editor, 'Undo')
    check('Undo brings it back, words and all', (layout().get('note-1', {}).get('settings'), 'note-1' in place.sizes()), ({'text': 'Buy milk'}, True))
    x, y, w, h = box('clock-1')
    do(f'at {x + 30} {y + 30}', 'click 3', wait=0.6)
    shot('menu')
    press(editor, 'Remove')
    check('the right click can remove, too', 'clock-1' in layout(), False)
    press(editor, 'Undo')
    do(f'at {SW / 2} {SH / 2 + 200}', 'click 3', wait=0.6)
    shot('menu-desktop')
    press(editor, 'Finish editing')
    check('"Finish editing" in the right click ends edit mode', run('status'), 'not editing')

    # outside edit mode the widgets work
    x, y, w, h = box('controls-1')
    (STAGE / 'did').write_text('')
    do(f'at {x + w / 2} {y + h * 0.545}', 'click', wait=0.8)
    check('outside edit mode the buttons work', (STAGE / 'did').read_text(), lambda text: 'flux Pause' in text)

    # above the windows while editing, behind them otherwise
    window = subprocess.Popen([sys.executable, '-c', '''
import gi; gi.require_version("Gtk", "3.0"); from gi.repository import Gtk
w = Gtk.Window(); w.get_style_context().add_provider(p := Gtk.CssProvider(), 900); p.load_from_data(b"* { background: #00ff00; }"); w.maximize(); w.show_all(); Gtk.main()'''])
    time.sleep(2)
    x, y, w, h = box('clock-1')
    check('a window covers the widgets', green(x + w / 2, y + h - 12), True)
    editor = edit()
    check('editing brings them up above it', (green(x + w / 2, y + h - 12), green(x - 30, y + h / 2)), (False, True))
    shot('over-a-window')
    press(editor, 'Done')
    check('and lets them down again after', green(x + w / 2, y + h - 12), True)
    window.terminate()
    window.wait()
    time.sleep(0.5)

    # a crash in the middle of a drag
    editor = edit()
    drag('clock-1', 'move', 100, 100, up=False)
    os.kill(editor.pid, signal.SIGKILL)
    editor.wait()
    do('up', wait=0.8)
    check('a crash ends edit mode', run('status'), 'not editing')
    was = layout()
    check('... and leaves a whole layout file', sorted(was), sorted(place.sizes()))

    # the next login
    watch.terminate()
    watch.wait(10)
    watch = service()
    check('after the next login all is where it was', (layout(), {name: size for name, size in place.sizes().items()}),
          (was, {name: (one['w'], one['h']) for name, one in was.items()}))
    shot('after-login')

    # nothing is left running for widgets that are gone
    def feeders():
        rows = subprocess.run(['ps', '-eo', 'args'], capture_output=True, text=True).stdout
        return sorted(row.split(' sub ')[1] for row in rows.splitlines() if 'mesmerize-widgets-feed sub ' in row and 'sh -c' not in row)
    for name in list(layout()):
        if not name.startswith('clock'):
            run('remove', name)
    time.sleep(1)
    check('a widget taken off stops what fed it', feeders(), ['clock', 'set'])
    pactl = subprocess.run(['pgrep', '-fc', 'sleep 1000'], capture_output=True, text=True).stdout.strip()
    check('  ... and what listened for it', pactl, '0')
    watch.terminate()
    watch.wait(10)
    print(f'{len(bad)} wrong' if bad else 'all good')
    return bool(bad)


if __name__ == '__main__':
    sys.exit(main())
