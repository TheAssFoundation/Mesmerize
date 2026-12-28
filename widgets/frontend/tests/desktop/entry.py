#!/usr/bin/env python3
"""The desktop's right-click menu, with the real desktop program. PKG=folder with both packages unpacked, PRE=$PKG/usr/bin AT="X Y" (of the entry) bench.sh OUT run.sh entry"""
import scenario as s
import os, signal, subprocess, time  # noqa: E401

s.PROGRAM[:] = [os.environ['PKG'] + '/usr/bin/mesmerize-widgets']
os.environ['MESMERIZE_WIDGETS_NATIVE'] = os.environ['PKG'] + '/usr/lib/mesmerize-widgets'
os.environ['MESMERIZE_WIDGETS_CONFIG'] = os.environ['PKG'] + '/usr/share/mesmerize/widgets'
desktop = subprocess.Popen([os.environ['PKG'] + '/usr/bin/cosmic-files-applet'], stdout=open(s.OUT / 'applet.log', 'w'), stderr=subprocess.STDOUT)
time.sleep(3)
watch = s.service()
s.do('at 700 400', 'click 3', wait=1)
s.shot('entry')
s.check('not editing before the click', s.run('status'), 'not editing')
if at := os.environ.get('AT'):
    s.do(f'at {at}', 'click', wait=2)
    s.shot('entry-editing')
    s.check('"Edit widgets" starts edit mode', s.run('status'), 'editing')
    s.run('finish')
for one in (watch, desktop):
    one.send_signal(signal.SIGTERM)
    one.wait(10)
s.pointer.terminate()
