import os, subprocess, sys, tempfile
from pathlib import Path
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    client = root / '.steam/steam/steam.sh'
    client.parent.mkdir(parents=True)
    pipe = root / '.steam/steam.pipe'
    for app in [client, root/'stock']:
        app.write_text('#!/bin/sh\nprintf "%s\\n" "$0" "$@"\n')
        app.chmod(0o755)
    archive = client.parent/'bootstrap.tar.xz'
    archive.write_bytes(b'v1')
    (root/'bootstrap').write_bytes(b'v1')
    def check(expected):
        args = ['steam://open/friends', 'a b', ';false', '%']
        out = subprocess.check_output([sys.executable, '-B', '-c', 'import launch,sys;from pathlib import Path;p=Path(sys.argv[1]);launch.launch(p,p/"bootstrap",p/"stock",sys.argv[2:])',tmp,*args],text=True)
        assert out.splitlines()==[str(expected),*args],out
    check(root/'stock')
    pipe.touch(); check(root/'stock'); pipe.unlink()
    os.mkfifo(pipe); check(client)
    fd=os.open(pipe,os.O_RDONLY|os.O_NONBLOCK); check(root/'stock'); os.close(fd)
    archive.write_bytes(b'changed');check(root/'stock')
    archive.unlink(); check(root/'stock'); assert pipe.is_fifo()
    print('PASS absent, regular, stale, live, changed and missing bootstrap. Arguments preserved.')

    # Auto FSR > Games: the switch decides, unless the user set the variable
    import launch
    helper = root/'game-env'
    def games(printed, **env):
        helper.write_text(f"#!/bin/sh\nprintf '{printed}'\n"); helper.chmod(0o755)
        for name in ('PROTON_ENABLE_WAYLAND', 'MESMERIZE_GAME_WAYLAND'): os.environ.pop(name, None)
        os.environ.update(env); launch.game_env(str(helper))
        return os.environ.get('PROTON_ENABLE_WAYLAND')
    on = 'PROTON_ENABLE_WAYLAND=1\\nMESMERIZE_GAME_WAYLAND=1\\n'
    assert games(on) == '1' and games('') is None
    assert games('', PROTON_ENABLE_WAYLAND='1', MESMERIZE_GAME_WAYLAND='1') is None
    assert games('', PROTON_ENABLE_WAYLAND='0') == '0'
    launch.game_env(str(root/'missing'))
    print('PASS games switch: on, off, off after login with it on, own value kept, helper missing.')
