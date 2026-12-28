#!/usr/bin/env python3
"""A package update replaces eww's files under a running desktop: every widget has to keep its size and place. bench.sh OUT run.sh update"""
import scenario as s
import os, shutil, signal, sys, time  # noqa: E401
from pathlib import Path

config = Path(os.environ['S']) / 'config'
shutil.copytree(Path(os.environ['M']) / 'widgets/eww', config)
os.environ['MESMERIZE_WIDGETS_CONFIG'] = str(config)
s.run('move', 'clock-1', '300', '200')
s.run('resize', 'clock-1', '600', '280')
watch = s.service()
before = s.place.sizes()
s.shot('before')
for name in ('eww.yuck', 'eww.scss'):
    shutil.copy(config / name, config / 'new')
    os.replace(config / 'new', config / name)
time.sleep(4)
s.shot('after')
s.check('eww did reload', (s.OUT / 'watch.log').read_text().count('Reloaded config') > 0)
s.check('the sizes are as before', s.place.sizes(), before)
s.check('the clock is the large one', before.get('clock-1'), (600, 280))
watch.send_signal(signal.SIGTERM)
watch.wait(10)
s.pointer.terminate()
sys.exit(bool(s.bad))
