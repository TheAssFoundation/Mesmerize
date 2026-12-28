#!/usr/bin/env python3
"""inside run.sh: programs of one's own in the Shortcuts widget: typed, added, there at once, started, removed, kept."""
import os
import signal
import subprocess
import sys

import scenario as s

folder = s.Path(os.environ['XDG_DATA_HOME']) / 'applications'
folder.mkdir(parents=True, exist_ok=True)
for name in ('Zebra', 'Quokka', 'Aardvark'):
    (folder / f'{name.lower()}.desktop').write_text(f'[Desktop Entry]\nType=Application\nName={name} Test\nExec=touch {s.OUT}/started-{name}\nIcon=applications-games\n')
for old in s.OUT.glob('started-*'):
    old.unlink()


def said():
    """[(id, name)] the widget is told to show."""
    feed = subprocess.Popen([f"{os.environ['MESMERIZE_WIDGETS_NATIVE']}/mesmerize-widgets-feed", 'sub', 'shortcuts'], stdout=subprocess.PIPE, text=True)
    line = feed.stdout.readline()
    feed.terminate()
    return [one['id'] for one in s.json.loads(line).get('shortcuts-1', [])]


def settings():
    x, y, w, _h = s.box('shortcuts-1')
    s.do(f'at {x + w - 64} {y + 24}', 'click', wait=0.8)


for name in ('clock-1', 'calendar-1', 'weather-1', 'controls-1'):
    s.run('move', name, '900', '40') if name == 'clock-1' else s.run('remove', name)
s.run('add', 'shortcuts', '--at', '60,60')
watch = s.service()
usual = said()
print('      it starts with', usual)
before = s.place.sizes()['shortcuts-1'][0]
editor = s.edit()
settings()
s.shot('settings')
s.press(editor, 'Type to search')
s.do('type zebra', wait=0.8)
s.shot('typed')
s.press(editor, 'Zebra Test')
s.shot('added')
s.check('a click adds the program', said(), usual + ['zebra.desktop'])
s.check('  ... and the widget is wide enough for it', s.place.sizes()['shortcuts-1'][0] > before, True)
s.do('type quokka', 'key Return', wait=0.8)
s.shot('return')
s.check('Return adds what was found first', said(), usual + ['zebra.desktop', 'quokka.desktop'])
s.press(editor, 'Remove')
s.check('Remove takes the first one out', said(), usual[1:] + ['zebra.desktop', 'quokka.desktop'])
s.press(editor, 'Aardvark Test')
s.check('one from the list, without typing', said(), usual[1:] + ['zebra.desktop', 'quokka.desktop', 'aardvark.desktop'])
usual = usual[1:]
s.shot('list')
s.do('key Escape')
s.run('finish')
editor.wait(5)
s.time.sleep(1)
s.shot('desktop')
x, y, w, h = s.box('shortcuts-1')
many = len(said())
s.do(f'at {x + w * (len(usual) + 0.5) / many} {y + h * 0.45}', 'click', wait=1.5)
s.check('a click starts it', (s.OUT / 'started-Zebra').exists(), True)
editor = s.edit()
settings()
for _ in range(many):
    s.press(editor, 'Remove')
s.check('all of them can be removed, and none comes back', (said(), s.layout()['shortcuts-1']['settings']), ([], {'apps': []}))
s.shot('empty')
s.do('type zebra', 'key Return', wait=0.8)
s.check('then only the own one is there', said(), ['zebra.desktop'])
s.press(editor, 'Done')
s.run('finish')
editor.wait(5)
s.time.sleep(1)
s.shot('own')
now = said()
watch.send_signal(signal.SIGTERM)
watch.wait(10)
watch = s.service()
s.check('all is kept after a restart', said(), now)
watch.send_signal(signal.SIGTERM)
watch.wait(10)
s.pointer.terminate()
print(f'{len(s.bad)} wrong' if s.bad else 'all good')
sys.exit(bool(s.bad))
