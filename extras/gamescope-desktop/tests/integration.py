#!/usr/bin/python3
# SPDX-License-Identifier: MIT
"""Use a temporary HOME and executable stand-ins. Never start a real client."""
from pathlib import Path
import os
import subprocess
import tempfile
import sys
import time
import shutil

ROOT = Path(__file__).resolve().parents[1]
SYS = '/usr/bin/python3'
STEAM = r'''#!/usr/bin/python3
import os,sys,time
from pathlib import Path
h = Path.home()
def log(line):
    with (h/'events').open('a') as f:
        print(line,file=f)
if '-shutdown' in sys.argv:
    log('asked')
    (h/'leave').touch()
    sys.exit(0)
mode = 'nested' if '-gamepadui' in sys.argv else 'ordinary'
assert Path('/proc/self/comm').read_text().strip() == 'steam'
log(mode+' up')
for n in range(700):
    if (h/'leave').exists():
        (h/'leave').unlink()
        time.sleep(.35)
        log(mode+' gone')
        sys.exit(0)
    time.sleep(.02)
sys.exit(8)
'''
GAMESCOPE = r'''#!/usr/bin/python3
import os,sys,subprocess,shutil
from pathlib import Path
if '--help' in sys.argv:
    print("""[gamescope] [Info]  console: gamescope version 3.17.1 (gcc 16.2.1)
-W, --output-width -H, --output-height -w, --nested-width -h, --nested-height
-r, --nested-refresh --backend -e, --steam --hdr-enabled --adaptive-sync
-f, --fullscreen --force-grab-cursor""")
    sys.exit(1)
h=Path.home()
assert shutil.which('steamos-session-select') == str(h/'.local/lib/gamescope-desktop/hooks/steamos-session-select')
assert os.environ.get('DXVK_HDR') == '1'
with (h/'events').open('a') as log:
    print('gamescope up', file=log)
rc=subprocess.call(sys.argv[sys.argv.index('--')+1:])
with (h/'events').open('a') as log:
    print('gamescope gone',file=log)
sys.exit(rc)
'''


def exec_file(path, data):
    path.write_text(data)
    path.chmod(0o755)


def main():
    with tempfile.TemporaryDirectory(prefix='gamescope desktop ') as tmp:
        home = Path(tmp)
        bins = home/'.local/bin'
        lib = home/'.local/lib/gamescope-desktop'
        env = dict(HOME=tmp, WAYLAND_DISPLAY='fake-test-0', XDG_CURRENT_DESKTOP='KDE',
                   QT_QPA_PLATFORM='offscreen', PATH=tmp+':/usr/bin:/bin', XDG_RUNTIME_DIR=tmp,
                   XDG_STATE_HOME=tmp+'/.local/state')
        for name, script in [('gamescope',GAMESCOPE),('steam',STEAM),('Xwayland','#!/bin/sh\nexit 2\n'),
                             ('steamos-session-select','#!/bin/sh\ntouch "$HOME/unexpected"\nexit 19\n')]:
            exec_file(home/name, script)

        def run(*args, ok=True):
            return subprocess.run(args, check=ok, env=env, text=True, capture_output=True, timeout=18)

        run(SYS,'-B',ROOT/'install.py')
        run(SYS,'-B',ROOT/'install.py')
        if shutil.which('desktop-file-validate'):
            for path in (home/'.local/share/applications').glob('*.desktop'):
                run('desktop-file-validate',path)
        print('PASS  User install, reinstall and desktop files under a path with spaces')
        run(SYS, '-B', '-c', f'import sys; sys.path.insert(0,{str(lib)!r}); from window import *; app=QApplication([]); w=Window(Settings()); w.show(); app.processEvents(); assert w.values()==Settings(); w.close()')
        print('PASS  Offscreen UI with saved controls')
        assert '3840' in run(bins/'gamescope-desktop','--check').stdout
        assert run(bins/'gamescope-desktop-exit',ok=False).returncode == 1
        print('PASS  Real option parser and safe idle exit')
        # All live fixture clients are temporary scripts. Refuse to compete with a genuine client.
        quiet = run(SYS,'-B','-c',f'import sys; sys.path.insert(0,{str(lib)!r}); import session; print(session.steam_state().busy())')
        if quiet.stdout.strip() != 'False':
            raise SystemExit('Skip the live fixture while a real Steam client is open.')
        runner = f'''import sys, threading
sys.path.insert(0,{str(lib)!r})
import session
from pathlib import Path
assert session.tool('steam') == str(Path.home()/'steam')
assert session.tool('gamescope') == str(Path.home()/'gamescope')
print(session.Session(print,threading.Event(),poll=.09,timeout=4).run(session.Settings(),None,True))
'''
        events = home/'events'

        def wait_for(line, proc):
            for _ in range(240):
                if events.exists() and line in events.read_text().splitlines():
                    return
                if proc.poll() is not None:
                    raise AssertionError((proc.communicate(),events.read_text() if events.exists() else None))
                time.sleep(.025)
            raise AssertionError(line)

        for existing in (True,False):
            events.write_text('')
            old = None
            if existing:
                old = subprocess.Popen([home/'steam'],env=env)
                wait_for('ordinary up', old)
            play = subprocess.Popen([SYS,'-B','-c',runner],env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
            wait_for('nested up',play)
            if old is not None:
                assert old.wait(timeout=1) == 0
            if existing:
                hook=lib/'hooks/steamos-session-select'
                assert run(hook,'gamescope',ok=False).returncode == 2
                assert not (home/'leave').exists()
                run(hook,'plasma')
            else:
                run(bins/'gamescope-desktop-exit')
            output = play.communicate(timeout=9)[0]
            assert play.returncode==0,output
            expected = (['ordinary up','asked','ordinary gone'] if existing else []) + [
                'gamescope up','nested up','asked','nested gone','gamescope gone']
            assert expected == events.read_text().splitlines(),events.read_text()
            assert not (home/'unexpected').exists()
            print('PASS ', ' → '.join(expected))
        assert run(bins/'gamescope-desktop-exit',ok=False).returncode == 1
        run(SYS,'-B',lib/'install.py','--uninstall')
        assert not (bins/'gamescope-desktop').exists()
        assert not (lib/'hooks/steamos-session-select').exists()
        assert (home/'steamos-session-select').exists()
        logs = list((home/'.local/state/gamescope-desktop').glob('*.log'))
        assert len(logs)==2
        assert sum('Private steamos-session-select received.' in p.read_text() for p in logs) == 1
        assert sum('Return shortcut received.' in p.read_text() for p in logs) == 1
        print('PASS  Host helper untouched, private logs preserved on uninstall')


if __name__ == '__main__':
    main()
