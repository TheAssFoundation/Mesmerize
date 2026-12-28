#!/usr/bin/env python3
"""inside run.sh: pictures of the text under the pointer: at normal size, over a large widget, with very wide names."""
import signal
import sys

import scenario as s

s.run('move', 'controls-1', '40', '40')
for name in ('clock-1', 'calendar-1', 'weather-1'):
    s.run('remove', name)
s.run('add', 'music', '--at', '10,360' if s.os.environ.get('MESMERIZE_WIDGETS_TEXT') else '500,40')
watch = s.service()


def over(what, across, down, picture):
    x, y, w, h = s.box(what)
    s.do(f'at {s.SW - 5} {s.SH - 5}', wait=0.6)
    s.do(f'at {x + w * across - 3} {y + h * down}', f'glide {x + w * across} {y + h * down} .2', wait=1.6)
    s.shot(picture)


over('controls-1', 0.5, 0.855, 'output')
over('controls-1', 0.17, 0.25, 'button')
over('music-1', 0.7, 0.22, 'song')
if not s.os.environ.get('MESMERIZE_WIDGETS_TEXT'):
    s.run('resize', 'controls-1', '560', '580')
s.time.sleep(1)
over('controls-1', 0.17, 0.25, 'button-large')
watch.send_signal(signal.SIGTERM)
watch.wait(10)
s.pointer.terminate()
sys.exit(0)
