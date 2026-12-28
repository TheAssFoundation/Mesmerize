#!/usr/bin/env python3
"""Two screens of different scale, and screens that go away and come back (a TV switched off), on a headless Sway: the
Mesmerize compositor has only one screen when it runs invisibly. SWAY_ROOT: where sway, grim and their libraries are
unpacked, when they are not installed. Usage: screens.py OUT"""
import json
import os
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = Path(sys.argv[1]).resolve()
OUT.mkdir(parents=True, exist_ok=True)
root = Path(tempfile.mkdtemp(prefix='mw-screens.', dir='/dev/shm'))
(root / 'run').mkdir(mode=0o700)
unpacked = os.environ.get('SWAY_ROOT', '')
env = {key: value for key, value in os.environ.items() if key not in ('WAYLAND_DISPLAY', 'DISPLAY', 'SWAYSOCK')}
env.update(HOME=str(root), XDG_CONFIG_HOME=str(root / 'config'), XDG_CACHE_HOME=str(root / 'cache'), XDG_DATA_HOME=str(root / 'data'),
           XDG_RUNTIME_DIR=str(root / 'run'), WLR_BACKENDS='headless', WLR_LIBINPUT_NO_DEVICES='1', WLR_HEADLESS_OUTPUTS='2',
           WLR_RENDER_DRM_DEVICE='/dev/dri/renderD128', MESMERIZE_WIDGETS_TEST='1', OUT=str(OUT), SWAYSOCK=str(root / 'run/sway.sock'),
           GDK_BACKEND='wayland', MESMERIZE_WEATHER_URL='http://127.0.0.1:9/')
tools = dict(env)
if unpacked:
    tools.update(PATH=f'{unpacked}/usr/bin:' + env['PATH'], LD_LIBRARY_PATH=f'{unpacked}/usr/lib')
(root / 'sway.conf').write_text('output HEADLESS-1 resolution 1920x1080 position 0 0 scale 1 bg #305070 solid_color\n'
                                'output HEADLESS-2 resolution 1920x1080 position 1920 0 scale 1.5 bg #503070 solid_color\n')
running, bad = [], []


def start(*command, tool=False, **more):
    process = subprocess.Popen(command, env=tools if tool else env, **more)
    running.append(process)
    return process


def message(*words):
    return subprocess.run(['swaymsg', *words], env=tools, capture_output=True, text=True).stdout


def until(test, seconds=10):
    end = time.time() + seconds
    while time.time() < end:
        if test():
            return True
        time.sleep(0.1)
    return False


def check(what, got, want=True):
    print(('ok    ' if got == want else 'WRONG ') + what + ('' if got == want else f': got {got!r}, wanted {want!r}'), flush=True)
    if got != want:
        bad.append(what)


SCREENS = {'HEADLESS-1': (0, 1920, 1080, 1), 'HEADLESS-2': (1920, 1280, 720, 1.5)}       # left edge, width, height, scale


def picture(name):
    """(width, height, brightness of a pixel) of one screen as it really looks; None while it is off."""
    done = subprocess.run(['grim', '-o', name, '-t', 'ppm', '-'], env=tools, capture_output=True).stdout
    if not done:
        return None
    _kind, size, _most, data = done.split(b'\n', 3)
    wide, high = map(int, size.split())
    return wide, high, lambda x, y: max(data[3 * (y * wide + x):3 * (y * wide + x) + 3])


def cards():
    """How many widgets of the layout each screen really shows: something bright inside the widget's box."""
    try:
        widgets = layout().values()
    except FileNotFoundError:           # not changed yet: where the starting desktop puts them on the small or large screen
        widgets = None
    shown = {}
    for number, (name, (_left, width, height, scale)) in enumerate(SCREENS.items(), 1):
        seen, shown[name] = picture(name), 0
        if not seen:
            continue
        if widgets is None:
            mine = START[width]
        else:
            mine = [(one['x'] if 'left' in one['anchor'] else width - one['x'] - one['w'],
                     one['y'] if 'top' in one['anchor'] else height - one['y'] - one['h'], one['w'], one['h'])
                    for one in widgets if one['display'].endswith(f'({number})')]
        for x, y, w, h in mine:
            shown[name] += any(seen[2](int((x + dx) * scale), int((y + dy) * scale)) > 180 for dx in range(20, w - 20, 2) for dy in range(20, h - 20, 3))
    return shown


START = {1920: [(1580, 40, 300, 140), (1580, 196, 300, 280), (1580, 492, 300, 240), (1580, 748, 300, 300)],
         1280: [(940, 40, 300, 140), (940, 196, 300, 280), (624, 40, 300, 240), (624, 296, 300, 300)]}


def layout():
    return {one['id']: one for one in json.loads((root / 'config/mesmerize/widgets.json').read_text())['widgets']}


def shot(name):
    subprocess.run(['grim', str(OUT / f'{name}.png')], env=tools)


def main():
    start('sway', '-c', str(root / 'sway.conf'), tool=True, stdout=open(OUT / 'sway.log', 'w'), stderr=subprocess.STDOUT)
    until(lambda: message('-t', 'get_outputs'))
    env['WAYLAND_DISPLAY'] = tools['WAYLAND_DISPLAY'] = next(path.name for path in (root / 'run').glob('wayland-?'))
    protocol = HERE.parent / 'pointer/wlr-virtual-pointer-unstable-v1.xml'
    subprocess.run(['wayland-scanner', 'client-header', protocol, root / 'wlr-virtual-pointer-unstable-v1-client-protocol.h'], check=True)
    subprocess.run(['wayland-scanner', 'private-code', protocol, root / 'protocol.c'], check=True)
    subprocess.run(['cc', '-o', root / 'pointer', HERE.parent / 'pointer/pointer.c', root / 'protocol.c', f'-I{root}', '-lwayland-client'], check=True)
    pointer = start(str(root / 'pointer'), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    pointer.stdout.readline()

    def play(line):
        pointer.stdin.write(line + '\n')
        pointer.stdout.readline()

    def move(x, y):
        play(f'm {round(x)} {round(y)} {1920 + 1280} 1080')

    program = [sys.executable, '-I', str(HERE.parent.parent / 'mesmerize-widgets')]
    log = open(OUT / 'watch.log', 'w')
    start(*program, 'watch', stdout=log, stderr=log)
    check('four widgets, all on one screen', until(lambda: sorted(cards().values()) == [0, 4]))
    first = max(cards(), key=cards().get)       # GTK's first screen can be either
    second = ({'HEADLESS-1', 'HEADLESS-2'} - {first}).pop()
    place = SCREENS
    x, y = place[first][0] + place[first][1] - 40 - 300 + 70, 150       # the clock, 40 from the top right
    to_x, to_y = place[second][0] + 500, 400
    time.sleep(1)
    editor = start(sys.executable, str(HERE / 'editor.py'), stdout=log, stderr=log)
    time.sleep(2)
    shot('1-edit')
    move(x, y)
    time.sleep(0.2)
    play('d')
    for step in range(41):
        move(x + (to_x - x) * step / 40, y + (to_y - y) * step / 40)
        time.sleep(0.012)
    time.sleep(0.3)
    scale, seen = SCREENS[second][3], picture(second)[2]
    check('the widget is on the second screen while it is still held',
          any(seen(int((430 + dx) * scale), int((290 + dy) * scale)) > 180 for dx in range(20, 280, 2) for dy in range(20, 120, 3)))
    shot('2-over-the-border')
    play('u')
    time.sleep(0.7)
    clock = layout()['clock-1']
    check('... and stays there', (clock['display'][-3:], clock['w'], clock['h']), ('(1)' if second == 'HEADLESS-1' else '(2)', 300, 140))
    check('... under the pointer', 'left' in clock['anchor'] and abs(clock['x'] - (500 - 70)) <= 11)
    editor.send_signal(signal.SIGTERM)
    editor.wait()
    before = layout()

    for name, both in (('HEADLESS-2', False), ('HEADLESS-1', False), (None, True)):
        gone = [name] if name else ['HEADLESS-1', 'HEADLESS-2']
        for one in gone:
            message('output', one, 'disable')
        time.sleep(2)
        check(f'{name or "both screens"} off', all(picture(one) is None for one in gone))
        for one in gone:
            message('output', one, 'enable')
        good = until(lambda: cards() == {first: 3, second: 1}, 12)
        check(f'{"both screens" if both else name} off and on: every widget back in its place', cards() if not good else True)
        check('... and the layout is untouched', layout() == before)
    time.sleep(1)
    shot('3-after')


try:
    main()
finally:
    for process in reversed(running):
        if process.poll() is None:
            process.terminate()
    for process in running:
        try:
            process.wait(8)
        except subprocess.TimeoutExpired:
            process.kill()
    subprocess.run(['rm', '-rf', '--', str(root)])
print(f'{len(bad)} wrong' if bad else 'all good')
sys.exit(bool(bad))
