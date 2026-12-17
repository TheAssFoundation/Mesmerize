# SPDX-License-Identifier: MIT
"""Native Steam in a fullscreen desktop window. No session manager operations."""
from __future__ import annotations

import dataclasses
import datetime
import fcntl
import errno
import json
import os
from pathlib import Path
import platform
import re
import shlex
import shutil
import stat
import subprocess
import tempfile
import time
from contextlib import contextmanager

APP = 'gamescope-desktop'
HERE = Path(__file__).resolve().parent
STATE = Path(os.getenv('XDG_STATE_HOME') or Path.home()/'.local/state') / APP
CONFIG = Path(os.getenv('XDG_CONFIG_HOME') or Path.home()/'.config') / APP / 'settings.json'
MODES = {
    'auto': None, '4k120': (3840, 2160, 120), '4k60': (3840, 2160, 60),
    '1440p120': (2560, 1440, 120), '1440p60': (2560, 1440, 60),
    '1080p120': (1920, 1080, 120), '1080p60': (1920, 1080, 60)
}
BACKENDS = ('auto', 'wayland', 'sdl')


class Problem(Exception):
    pass


@dataclasses.dataclass(frozen=True)
class Settings:
    mode: str = '4k120'
    backend: str = 'auto'
    hdr: bool = True
    vrr: bool = True
    grab: bool = True
    restore: bool = False

    def __post_init__(self):
        if self.mode not in MODES or self.backend not in BACKENDS:
            raise ValueError('Unknown mode or backend')
        if any(type(x) is not bool for x in (self.hdr, self.vrr, self.grab, self.restore)):
            raise ValueError('Expected a switch value')

    @classmethod
    def load(cls, path=CONFIG):
        try:
            return cls(**json.loads(path.read_text()))
        except FileNotFoundError:
            return cls()
        except (ValueError, TypeError, OSError) as exc:
            raise Problem(f'Check the settings file at {path}. {exc}') from exc

    def save(self, path=CONFIG):
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(mode='w', dir=path.parent, delete=False) as tmp:
            json.dump(dataclasses.asdict(self), tmp, indent=2)
            tmp.write('\n')
        os.replace(tmp.name, path)


@dataclasses.dataclass(frozen=True)
class Steam:
    main: bool = False
    helpers: bool = False
    flatpak: bool = False
    clients: tuple[int, ...] = ()

    def busy(self):
        return self.main or self.helpers


def steam_state(proc=Path('/proc')):
    main = helpers = flat = False
    clients = []
    for item in proc.iterdir():
        if not item.name.isdecimal():
            continue
        try:
            if item.stat().st_uid != os.getuid():
                continue
            name = (item/'comm').read_text(errors='replace').strip()
            if name not in ('steam', 'steam.sh', 'steamwebhelper'):
                continue
            if (item/'stat').read_text().rsplit(')', 1)[-1].strip().startswith('Z'):
                continue
            if name == 'steamwebhelper':
                helpers = True
            else:
                main = True
                clients.append(int(item.name))
                flat |= (item/'root/.flatpak-info').is_file()
        except (FileNotFoundError, ProcessLookupError):
            continue
        except PermissionError:
            # Processes in another namespace can be deliberately unreadable.
            continue
    return Steam(main, helpers, flat, tuple(clients))


def belongs(pid, parent, proc=Path('/proc')):
    """Steam must belong to our Gamescope process tree or its private POSIX session."""
    seen = set()
    while pid > 1 and pid not in seen:
        if pid == parent:
            return True
        seen.add(pid)
        try:
            fields = (proc/str(pid)/'stat').read_text().rsplit(')', 1)[1].split()
            if int(fields[3]) == parent:
                return True
            pid = int(fields[1])
        except (OSError, IndexError, ValueError):
            return False
    return False


def safe_steam(state):
    if state.flatpak:
        raise Problem('Flatpak Steam is open. Close it yourself and use native Steam.')
    if state.helpers and not state.main:
        raise Problem('Steam helpers are still open. Wait for Steam to finish exiting.')


def tool(program):
    exe = shutil.which(program)
    if not exe:
        raise Problem(f'Missing {program}. Install the native desktop dependencies first.')
    return os.path.abspath(exe)


def seat_backend(choice, env):
    wayland = bool(env.get('WAYLAND_DISPLAY'))
    if not (wayland or env.get('DISPLAY')):
        raise Problem('Open this app inside your graphical desktop.')
    if env.get('GAMESCOPE_WAYLAND_DISPLAY') or 'gamescope' in env.get('XDG_CURRENT_DESKTOP', '').lower():
        raise Problem('Already inside Gamescope. Start from the host desktop.')
    if choice == 'wayland' and not wayland:
        raise Problem('No Wayland display. Use Automatic or SDL.')
    return ('wayland' if wayland else 'sdl') if choice == 'auto' else choice


def build_command(settings, screen, gamescope, steam, env):
    backend = seat_backend(settings.backend, env)
    dims = MODES[settings.mode] or screen
    if not dims or len(dims) != 3 or any(type(i) is not int for i in dims):
        raise Problem('Choose a display preset. The current display could not be measured.')
    w, h, hz = dims
    if not (320 <= w <= 16384 and 200 <= h <= 16384 and 1 <= hz <= 1000):
        raise Problem('Unexpected display geometry. Choose a display preset.')
    args = [gamescope, '--backend', backend, '-f', '-e', '-W', str(w), '-H', str(h),
            '-w', str(w), '-h', str(h), '-r', str(hz)]
    if settings.hdr:
        args.append('--hdr-enabled')
    if settings.vrr:
        args.append('--adaptive-sync')
    if settings.grab:
        args.append('--force-grab-cursor')
    args += ['--', steam, '-gamepadui']
    return args


def check_options(help_text, args):
    available = set(re.findall(r'(?<![\w-])--?[a-zA-Z][a-zA-Z0-9-]*(?![\w-])', help_text))
    missing = [s for s in args[1:args.index('--')] if s.startswith('-') and s not in available]
    if missing:
        raise Problem('Unsupported Gamescope flags in --help: ' + ', '.join(missing))
    m = re.search(r'gamescope version\s+([^\r\n]+)', help_text, re.I)
    return m.group(1).strip() if m else 'version unreported'


def inspect(settings, screen):
    seat_backend(settings.backend, os.environ)
    gs, steam = tool('gamescope'), tool('steam')
    tool('Xwayland')
    args = build_command(settings, screen, gs, steam, os.environ)
    try:
        help_result = subprocess.run([gs, '--help'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                     stdin=subprocess.DEVNULL, timeout=8, text=True, errors='replace')
    except subprocess.TimeoutExpired as exc:
        raise Problem('Gamescope did not return its options within 8 seconds.') from exc
    version = check_options(help_result.stdout, args)
    state = steam_state()
    safe_steam(state)
    return args, version, state


def report(args, version, state):
    desktop = os.getenv('XDG_CURRENT_DESKTOP') or os.getenv('XDG_SESSION_TYPE') or 'Desktop'
    helper = shutil.which('steamos-session-select') or 'not found'
    return (f'{desktop}  ·  Linux {platform.release()}\nGamescope {version}\n'
            f'Steam {"open" if state.main else "closed"}  ·  Xwayland found\n'
            f'System session helper (unused)   {helper}\n'
            f'Requested command\n{shlex.join(args)}')


def nested_env(settings):
    env = os.environ.copy()
    env['GAMESCOPE_DESKTOP_STATE'] = str(STATE.parent)
    env['PATH'] = str(HERE/'hooks') + os.pathsep + env.get('PATH', os.defpath)
    if settings.hdr:
        env.update(ENABLE_HDR_WSI='1', DXVK_HDR='1')
    return env


def control_path(root):
    return root / 'return.fifo'


def safe_fifo(fd):
    data = os.fstat(fd)
    if (not stat.S_ISFIFO(data.st_mode) or data.st_uid != os.getuid()
            or stat.S_IMODE(data.st_mode) & 0o077):
        raise Problem('The return channel is not a private, user-owned pipe.')


@contextmanager
def receive_exit(root):
    path = control_path(root)
    try:
        os.mkfifo(path, 0o600)
    except FileExistsError:
        pass
    fd = os.open(path, os.O_RDWR | os.O_NONBLOCK | os.O_NOFOLLOW)
    try:
        safe_fifo(fd)
        yield fd
    finally:
        os.close(fd)


def send_exit(root=STATE):
    # The kernel discards a pipe's contents on final close. No stale PID or signal.
    try:
        fd = os.open(control_path(root), os.O_WRONLY | os.O_NONBLOCK | os.O_NOFOLLOW)
    except OSError as exc:
        if exc.errno in (errno.ENOENT, errno.ENXIO):
            raise Problem('No Gamescope Desktop session is active. Steam was left alone.') from exc
        raise
    try:
        safe_fifo(fd)
        os.write(fd, b'S' if os.getenv('GAMESCOPE_DESKTOP_EXIT_HOOK') == '1' else b'E')
    finally:
        os.close(fd)
    return 'Return requested. Finish any open game and confirm Steam prompts.'


def check_exit(server, stop, note=None):
    try:
        data = os.read(server, 4096)
        if b'E' in data or b'S' in data:
            if note:
                note('Private steamos-session-select received.' if b'S' in data else 'Return shortcut received.')
            stop.set()
    except BlockingIOError:
        pass


@contextmanager
def exclusive(root):
    root.mkdir(mode=0o700, parents=True, exist_ok=True)
    with (root/'session.lock').open('a') as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as exc:
            raise Problem('Another Gamescope Desktop session is active.') from exc
        yield


class Session:
    def __init__(self, message, stop, root=STATE, poll=0.4, timeout=60):
        self.message = message
        self.stop = stop
        self.root = root
        self.poll = poll
        self.timeout = timeout
        self.log_path = None

    def note(self, string):
        now = datetime.datetime.now().astimezone().isoformat(timespec='seconds')
        print(now, string, file=self.log, flush=True)
        self.message(string)

    def wait_clean(self, timeout):
        # Require two consecutive quiet samples to catch restarting clients.
        end = time.monotonic() + timeout
        quiet = 0
        while time.monotonic() < end:
            quiet = 0 if steam_state().busy() else quiet + 1
            if quiet == 2:
                return True
            time.sleep(self.poll)
        return False

    def request_exit(self, steam, owner=None):
        state = steam_state()
        if not state.main:
            return False
        safe_steam(state)
        if owner is not None and (not state.clients or
                not all(belongs(pid, owner.pid) for pid in state.clients) or owner.poll() is not None):
            self.note('Steam ownership is unclear. Use Exit Steam inside the window.')
            return False
        self.note('Asking Steam to exit…')
        # Never terminate Steam or a game forcibly. A busy game may veto the request.
        self.shutdown = subprocess.Popen([steam, '-shutdown'], stdin=subprocess.DEVNULL,
                                         stdout=self.log, stderr=subprocess.STDOUT)
        try:
            code = self.shutdown.wait(timeout=min(12, self.timeout))
        except subprocess.TimeoutExpired:
            self.note('Steam is still handling the exit request.')
            return True
        if code:
            self.note(f'Steam shutdown command exited with status {code}.')
        return True

    def run(self, settings, screen, allow_restart):
        with exclusive(self.root), receive_exit(self.root) as server:
            self.server = server
            with tempfile.NamedTemporaryFile(mode='w', prefix=time.strftime('%Y%m%d-%H%M%S-'),
                    suffix='.log', dir=self.root, delete=False) as log:
                self.log = log
                self.log_path = Path(log.name)
                try:
                    return self.play(settings, screen, allow_restart)
                except Exception as exc:
                    self.note(str(exc))
                    raise

    def play(self, settings, screen, allow_restart):
        self.note('Checking the display and Gamescope…')
        args, version, before = inspect(settings, screen)
        print(report(args, version, before), file=self.log, flush=True)
        steam = args[-2]
        check_exit(self.server, self.stop)
        if self.stop.is_set():
            return 'Cancelled before launch.'
        if before.main:
            if not allow_restart:
                raise Problem('Steam opened during setup. Launch again to confirm the restart.')
            self.request_exit(steam)
            if not self.wait_clean(self.timeout):
                raise Problem('Steam is still open. No second client started. Check for a game or a prompt.')
        elif not self.wait_clean(max(1.5, self.poll * 3)):
            raise Problem('Steam opened during setup. Try again when it has settled.')
        left_open = False
        try:
            check_exit(self.server, self.stop)
            if self.stop.is_set():
                return 'Launch cancelled.'
            if steam_state().busy():
                raise Problem('Steam restarted outside Gamescope. Check desktop autostart.')
            self.note('Starting Steam in fullscreen…')
            process = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=self.log,
                                       stderr=subprocess.STDOUT, env=nested_env(settings),
                                       start_new_session=True)
            sent = False
            saw_client = False
            deadline = time.monotonic() + 45
            return_deadline = None
            while process.poll() is None:
                check_exit(self.server, self.stop, self.note)
                state = steam_state()
                if state.main and not saw_client:
                    self.note('Steam is open. Choose Exit Steam to return.')
                    saw_client = True
                if self.stop.is_set() and not sent:
                    if state.main and not state.flatpak:
                        self.request_exit(steam, process)
                        return_deadline = time.monotonic() + self.timeout
                        sent = True
                    elif not saw_client and time.monotonic() > deadline:
                        self.note('Steam has not appeared. Close the Gamescope window to return.')
                        sent = True
                if return_deadline and time.monotonic() > return_deadline:
                    self.note('Waiting for Gamescope. Check for a Steam prompt or close its window.')
                    return_deadline = None
                time.sleep(self.poll)
            self.note(f'Gamescope exited with status {process.returncode}.')
            if process.returncode:
                raise Problem(f'Gamescope exited with status {process.returncode}. Check the session log.')
            if not saw_client:
                raise Problem('Gamescope closed before the Steam client was detected. Check the session log.')
        finally:
            if not self.wait_clean(min(self.timeout, 15)):
                self.note('A Steam process remains. Skipped desktop relaunch to avoid a second client.')
                left_open = True
            elif before.main and settings.restore:
                self.note('Reopening desktop Steam…')
                subprocess.Popen([steam], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                 stderr=subprocess.DEVNULL, start_new_session=True)
        if left_open:
            return 'Back on the desktop. A Steam process is still open.'
        return 'Back on the desktop.'
