# SPDX-License-Identifier: MIT
"""Offline tests. No real Steam, Gamescope or login manager is used."""
import contextlib
from dataclasses import replace
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch, Mock, call

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import session as s
import desktops as d

WAYLAND = {'WAYLAND_DISPLAY': 'wayland-0', 'XDG_CURRENT_DESKTOP': 'KDE'}
HELP = """[gamescope] [Info]  console: gamescope version 3.17.1 (gcc 16.2.1)
-W, --output-width  -H, --output-height  -w, --nested-width  -h, --nested-height
-r, --nested-refresh   --backend     -e, --steam   --hdr-enabled
--adaptive-sync    -f, --fullscreen    --force-grab-cursor"""
ON = s.Steam(main=True, clients=(123,))
OFF = s.Steam()
ARGS = s.build_command(s.Settings(), None, '/dummy/gamescope', '/dummy/steam', WAYLAND)


class Tests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.session = s.Session(lambda _: None, threading.Event(), self.root, poll=.006, timeout=.05)

    def test_profile_matches_3171(self):
        self.assertEqual(ARGS[1:], '--backend wayland -f -e -W 3840 -H 2160 -w 3840 -h 2160 -r 120 --hdr-enabled --adaptive-sync --force-grab-cursor -- /dummy/steam -gamepadui'.split())
        self.assertIn('3.17.1', s.check_options(HELP, ARGS))
        self.assertFalse(s.Settings().restore)

    def test_option_missing_before_shutdown(self):
        with patch.object(s, 'tool', side_effect=lambda x: '/dummy/'+x), patch.dict(os.environ, WAYLAND, clear=True), \
             patch.object(s.subprocess, 'run', return_value=Mock(stdout=HELP.replace('--adaptive-sync', ''))), \
             patch.object(s.subprocess, 'Popen') as popen:
            with self.assertRaisesRegex(s.Problem, 'adaptive-sync'):
                self.session.run(s.Settings(), None, True)
            popen.assert_not_called()

    def test_session_guards(self):
        for env in ({}, dict(WAYLAND, XDG_CURRENT_DESKTOP='gamescope'), dict(WAYLAND, GAMESCOPE_WAYLAND_DISPLAY='x')):
            with self.assertRaises(s.Problem):
                s.seat_backend('auto', env)
        self.assertEqual(s.seat_backend('auto', {'DISPLAY': ':0'}), 'sdl')
        for profile in [s.Steam(helpers=True), s.Steam(main=True, flatpak=True)]:
            with self.assertRaises(s.Problem):
                s.safe_steam(profile)

    def test_sdr_and_automatic(self):
        opt = s.Settings('auto', 'sdl', False, False, False)
        cmd = s.build_command(opt, (2560,1440,165), 'gamescope', 'steam', WAYLAND)
        self.assertIn('165', cmd)
        self.assertNotIn('--adaptive-sync', cmd)
        self.assertNotIn('--hdr-enabled', cmd)
        self.assertNotIn('--force-grab-cursor', cmd)
        self.assertIn('sdl', cmd)

    def test_settings_closed_list(self):
        path = self.root/'settings.json'
        s.Settings().save(path)
        self.assertEqual(s.Settings.load(path), s.Settings())
        self.assertEqual(path.stat().st_mode & 0o777, 0o600)
        for text in ('{"mode":"--bad"}', '{"hdr": "yes"}', '{"backend":"drm"}', '{"args": "foo"}'):
            path.write_text(text)
            with self.assertRaises(s.Problem):
                s.Settings.load(path)

    def test_private_path(self):
        orig = os.environ.copy()
        env = s.nested_env(s.Settings())
        self.assertEqual(env['PATH'].split(':')[0], str(ROOT/'hooks'))
        self.assertEqual(env['DXVK_HDR'], '1')
        self.assertEqual(orig, os.environ.copy())

    def test_no_idle_exit_and_no_stale_request(self):
        with self.assertRaises(s.Problem):
            s.send_exit(self.root)
        with s.receive_exit(self.root) as fd:
            s.send_exit(self.root)
            s.check_exit(fd, self.session.stop)
            self.assertTrue(self.session.stop.is_set())
        with self.assertRaises(s.Problem):
            s.send_exit(self.root)
        self.session.stop.clear()
        with s.receive_exit(self.root) as fd:
            s.check_exit(fd, self.session.stop)
            self.assertFalse(self.session.stop.is_set())

    def test_no_regular_file_as_channel(self):
        path = s.control_path(self.root)
        path.write_text('kept')
        with self.assertRaises(s.Problem):
            s.send_exit(self.root)
        self.assertEqual(path.read_text(), 'kept')

    def test_exclusive(self):
        with s.exclusive(self.root):
            with self.assertRaises(s.Problem):
                with s.exclusive(self.root):
                    self.fail('two active launchers')

    def test_wait_for_steam_and_helpers(self):
        sequence = [ON, OFF, s.Steam(helpers=True), OFF, OFF]
        with patch.object(s, 'steam_state', side_effect=sequence) as read:
            self.assertTrue(self.session.wait_clean(1))
            self.assertEqual(read.call_count, 5)

    def test_refused_shutdown_does_not_launch(self):
        with patch.object(s, 'inspect', return_value=(ARGS, 'test', ON)), \
             patch.object(s, 'steam_state', return_value=ON), patch.object(s.subprocess, 'Popen') as popen:
            popen.return_value.wait.return_value = 0
            with self.assertRaisesRegex(s.Problem, 'still open'):
                self.session.run(s.Settings(), None, True)
            self.assertEqual([c.args[0] for c in popen.call_args_list], [['/dummy/steam', '-shutdown']])

    def test_concurrent_steam_needs_confirmation(self):
        with patch.object(s, 'inspect', return_value=(ARGS, 'test', ON)), patch.object(s.subprocess, 'Popen') as popen:
            with self.assertRaisesRegex(s.Problem,'confirm'):
                self.session.run(s.Settings(), None, False)
            popen.assert_not_called()

    def test_unrelated_process_never_gets_exit(self):
        self.session.log = io.StringIO()
        with patch.object(s, 'steam_state', return_value=ON), patch.object(s, 'belongs', return_value=False), \
             patch.object(s.subprocess, 'Popen') as popen:
            self.assertFalse(self.session.request_exit('/dummy/steam', Mock(pid=234)))
            popen.assert_not_called()

    def test_failed_launch_restore_only_when_enabled(self):
        for restore in (True, False):
            with patch.object(s, 'inspect', return_value=(ARGS, 'test', ON)), \
                 patch.object(s, 'steam_state', side_effect=[ON] + [OFF]*12), \
                 patch.object(s.subprocess, 'Popen') as popen:
                popen.return_value.wait.return_value = 0
                popen.return_value.poll.return_value = 3
                popen.return_value.returncode = 3
                with self.assertRaisesRegex(s.Problem,'status 3'):
                    self.session.run(s.Settings(restore=restore), None, True)
                commands = [c.args[0] for c in popen.call_args_list]
                self.assertEqual(commands, [['/dummy/steam', '-shutdown'], ARGS]+([['/dummy/steam']] if restore else []))

    def test_installed_entries(self):
        (self.root/'rustoleum.desktop').write_text('[Desktop Entry]\nName=Rustoleum\n')
        (self.root/'hidden.desktop').write_text('[Desktop Entry]\nName=Other\nHidden=true\n')
        self.assertEqual(d.inventory([self.root]), {'rustoleum.desktop':'Rustoleum'})

    def source(self, idx='2'):
        return dict(Id=idx, User=str(os.getuid()), Seat='seat0', State='active', Active='yes',
                    Type='wayland', Class='user', Remote='no', LockedHint='no', Leader='400'+idx)

    def test_local_only(self):
        data = {'2':self.source(), '3':self.source('3'), '4':dict(self.source('4'), Remote='yes'),
                '5':dict(self.source('5'), User='1234567'), '6':dict(self.source('6'), Seat='seat1'),
                '7':dict(self.source('7'), Class='greeter')}
        with patch.object(d,'current',return_value=data['2']), patch.object(d,'greeter',return_value=''), \
             patch.object(d,'properties',side_effect=data.get), patch.object(d,'command',return_value='\n'.join(data)):
            self.assertEqual([o.target[0] for o in d.choices()], ['3'])

    def test_no_lock_no_switch(self):
        src, target = self.source(), self.source('3')
        opt = d.Destination('test', d.identity(src), d.identity(target))
        with patch.object(d,'current',return_value=src), patch.object(d,'command') as run, \
             patch.object(d,'properties',side_effect=[target]+[src]*25), patch.object(d.time,'sleep'):
            with self.assertRaisesRegex(s.Problem, 'lock'):
                d.switch(opt)
            run.assert_called_once_with('loginctl', 'lock-session', '2')

    def test_lock_then_activate(self):
        src, target = self.source(), self.source('3')
        opt = d.Destination('test', d.identity(src), d.identity(target))
        with patch.object(d,'current',return_value=src), patch.object(d,'command') as run, \
             patch.object(d,'properties',side_effect=[target,dict(src, LockedHint='yes'),target]):
            d.switch(opt)
            self.assertEqual(run.call_args_list, [call('loginctl','lock-session','2'),call('loginctl','activate','3')])

    def test_greeter(self):
        src = self.source()
        opt = d.Destination('test', d.identity(src), greeter_path='/seat')
        with patch.object(d,'current',return_value=src), patch.object(d,'command') as run, \
             patch.object(d,'properties',return_value=dict(src,LockedHint='yes')), \
             patch.object(d,'greeter',return_value='/seat'):
            d.switch(opt)
            self.assertEqual(run.call_args_list[0],call('loginctl','lock-session','2'))
            self.assertEqual(run.call_args_list[1].args[-1],'SwitchToGreeter')


if __name__ == '__main__':
    unittest.main()
