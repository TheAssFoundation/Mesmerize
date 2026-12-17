#!/usr/bin/python3
# SPDX-License-Identifier: MIT
"""Gamescope Desktop entry point. The exit path needs only the Python standard library."""
import argparse
import os
import shutil
import subprocess
import sys
from session import Settings, Problem, inspect, report, send_exit


def notify(line):
    if shutil.which("notify-send") and os.environ.get('DBUS_SESSION_BUS_ADDRESS'):
        try:
            subprocess.run(['notify-send', '--app-name=Gamescope Desktop', '--', 'Gamescope Desktop', line],
                           timeout=2, check=False)
        except (OSError, subprocess.TimeoutExpired):
            pass


def main():
    parser = argparse.ArgumentParser(description='Run native Steam on top of the current desktop.')
    action = parser.add_mutually_exclusive_group()
    action.add_argument('--exit', action='store_true', help='Ask this launcher to return to the desktop')
    action.add_argument('--check', '--dry-run', action='store_true', help='Preflight and command preview only')
    action.add_argument('--quick', action='store_true', help='Open the app and start the saved profile')
    action.add_argument('--desktops', action='store_true', help='Open the desktop switcher')
    opts = parser.parse_args()
    try:
        if opts.exit:
            line = send_exit()
            print(line)
            notify(line)
            return 0
        config = Settings.load()
        if opts.check and config.mode != 'auto':
            print(report(*inspect(config, None)))
            return 0
        if not (os.environ.get('DISPLAY') or os.environ.get('WAYLAND_DISPLAY') or
                os.environ.get('QT_QPA_PLATFORM') == 'offscreen'):
            raise Problem('Run from inside a graphical desktop.')
        from window import QApplication, Window, screen_mode, QTimer
        app = QApplication([sys.argv[0]])
        app.setApplicationName('Gamescope Desktop')
        app.setDesktopFileName('gamescope-desktop')
        if opts.check:
            print(report(*inspect(config, screen_mode(app.primaryScreen()))))
            return 0
        w = Window(config)
        w.show()
        if opts.quick:
            QTimer.singleShot(0, w.start)
        if opts.desktops:
            QTimer.singleShot(0, w.desktops)
        return app.exec() if hasattr(app, 'exec') else app.exec_()
    except (Problem, OSError, ImportError) as exc:
        line = str(exc)
        if isinstance(exc, ImportError):
            line += '\nInstall python-pyqt6, qt6-wayland and qt6-svg for the desktop window.'
        print(line, file=sys.stderr)
        if not opts.check:
            notify(line)
        return 1


if __name__ == '__main__':
    sys.exit(main())
