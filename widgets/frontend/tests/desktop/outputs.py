#!/usr/bin/env python3
"""inside run.sh: a label for a sound output, typed in edit mode; the other output keeps its own name."""
import signal
import subprocess
import sys

import scenario as s


def said():
    """What the widget is told to show."""
    feed = subprocess.Popen([f"{s.os.environ['MESMERIZE_WIDGETS_NATIVE']}/mesmerize-widgets-feed", 'sub', 'controls'], stdout=subprocess.PIPE, text=True)
    line = feed.stdout.readline()
    feed.terminate()
    return s.json.loads(line)['output']


def settings():
    x, y, w, _h = s.box('controls-1')
    s.do(f'at {x + w - 64} {y + 24}', 'click', wait=0.8)


s.run('move', 'controls-1', '500', '60')
watch = s.service()
s.check('without a label: the name the system reports', said(), 'Test speakers')
editor = s.edit()
settings()
s.press(editor, 'Its own name')
s.do('type TV - HDMI', wait=0.8)
s.shot('label')
s.check('kept for this output only', s.layout()['controls-1']['settings'], {'outputs': {'test.speakers': 'TV - HDMI'}})
s.check('shown at once', said(), 'TV - HDMI')
s.do('key Escape')
s.press(editor, 'Undo')
s.check('Undo takes the label back', said(), 'Test speakers')
settings()
s.press(editor, 'Its own name')
s.do('type TV - HDMI', wait=0.8)
s.press(editor, 'Done')
s.run('finish')
editor.wait(5)
s.shot('labelled')
watch.send_signal(signal.SIGTERM)
watch.wait(10)
(s.STAGE / 'headphones').touch()
watch = s.service()
s.check('another output shows its own name', said(), 'Test headphones')
s.shot('other')
(s.STAGE / 'headphones').unlink()
watch.send_signal(signal.SIGTERM)
watch.wait(10)
watch = s.service()
s.check('after a restart the label is still there', said(), 'TV - HDMI')
s.check('nothing was told to the sound system', [one for one in (s.STAGE / 'did').read_text().splitlines() if 'set-' in one], [])
watch.send_signal(signal.SIGTERM)
watch.wait(10)
s.pointer.terminate()
print(f'{len(s.bad)} wrong' if s.bad else 'all good')
sys.exit(bool(s.bad))
