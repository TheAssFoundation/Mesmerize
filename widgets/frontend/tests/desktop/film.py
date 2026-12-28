#!/usr/bin/env python3
"""Films a drag, a resize and adding a widget. Run like the scenario: bench.sh OUT run.sh film"""
import scenario as s
import os, signal, subprocess, time  # noqa: E401

watch = s.service()
s.run('move', 'clock-1', str(round(s.SW - 340)), '40')     # so that there is a layout file to read places from
editor = s.edit()
film = subprocess.Popen(['ffmpeg', '-v', 'error', '-y', '-f', 'x11grab', '-framerate', '60', '-video_size', f'{s.W}x{s.H}', '-i', ':' + os.environ['XN'],
                         '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '19', '-pix_fmt', 'yuv420p', str(s.OUT / 'film.mp4')], stdin=subprocess.PIPE)
time.sleep(0.8)
x, y, w, h = s.box('clock-1')
s.do(f'at {x + 40} {y + h - 30}', 'down', f'glide {x - 700} {y + 260} 1.6', f'glide {s.SW / 2 - 105} {y + 320} .8', 'wait .3', 'up', 'wait .3')
x, y, w, h = s.box('clock-1')
s.do(f'at {x + w - 6} {y + h - 6}', 'down', f'glide {x + w + 330} {y + h + 160} 1.6', f'glide {x + w + 180} {y + h + 80} .8', 'wait .3', 'up', 'wait .4')
s.press(editor, 'Add widgets', wait=1.2)
s.press(editor, 'Music', wait=1.5)
name = next(one for one in s.layout() if one.startswith('music'))
x, y, w, h = s.box(name)
s.do(f'at {x + 40} {y + h - 30}', 'down', 'glide 90 800 1.2', 'up', 'wait .4')
s.press(editor, 'Done', wait=1.2)
film.communicate(b'q')
for one in (editor, watch):
    one.poll() is None and one.send_signal(signal.SIGTERM)
    one.wait(10)
s.pointer.terminate()
