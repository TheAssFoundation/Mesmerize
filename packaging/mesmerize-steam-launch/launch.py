#!/usr/bin/python3 -I
"""Skip Valve's command-forwarding probe only for a stale Steam FIFO."""
import errno
import filecmp
import os
from pathlib import Path
import stat
import subprocess
import sys


def cold_client(home, bootstrap):
    config = home / '.steam'
    pipe = config / 'steam.pipe'
    client = config / 'steam' / 'steam.sh'
    try:
        node = pipe.lstat()
        if not stat.S_ISFIFO(node.st_mode) or node.st_uid != os.getuid():
            return None
        # No data is sent. ENXIO means there is no reader. Never remove a FIFO.
        try:
            fd = os.open(pipe, os.O_WRONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
        except OSError as exc:
            if exc.errno != errno.ENXIO:
                return None
        else:
            os.close(fd)
            return None
        # Allow Valve's launcher to repair incomplete installs and update bootstrap files.
        if not client.is_file() or not os.access(client, os.X_OK):
            return None
        if not filecmp.cmp(bootstrap, client.parent / 'bootstrap.tar.xz', shallow=False):
            return None
        return client.resolve(strict=True)
    except OSError:
        return None


def game_env(helper='/usr/lib/cosmic-hdr/mesmerize-game-env'):
    """Displays > Auto FSR > Games as it is now, not as it was at login. The user's own value stays."""
    if 'MESMERIZE_GAME_WAYLAND' in os.environ:
        del os.environ['MESMERIZE_GAME_WAYLAND']
        os.environ.pop('PROTON_ENABLE_WAYLAND', None)
    try:
        lines = subprocess.run([helper], capture_output=True, text=True, timeout=5).stdout.splitlines()
    except (OSError, subprocess.TimeoutExpired):
        return
    os.environ.update(line.split('=', 1) for line in lines if '=' in line)


def launch(home, bootstrap, launcher, args):
    cold = cold_client(home, bootstrap)
    if cold is not None and os.getuid() != 0:
        os.chdir(cold.parent)
        os.environ['STEAMSCRIPT'] = '/usr/lib/steam/steam'
        os.execv(cold, [str(cold), *args])
    os.execv(launcher, [str(launcher), *args])


if __name__ == '__main__':
    game_env()
    launch(Path.home(), Path('/usr/lib/steam/bootstraplinux_ubuntu12_32.tar.xz'),
           Path('/usr/bin/steam'), sys.argv[1:])
