"""What the widgets say: the sums behind clock, calendar, sky and timer, and the reading of files."""
import datetime
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))

from mesmerize_widgets import feeds
from mesmerize_widgets.model import Catalog, Layout, Widget

SHIPPED = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'eww', 'catalog.json')


class Server:
    def __init__(self, folder, *kinds, **settings):
        self.runtime, self.sent = folder, []
        self.layout = Layout('x', Catalog.load(SHIPPED), [Widget(f'{kind}-1', kind, 0, 'top left', 0, 0, 300, 140, '', settings) for kind in kinds])

    def send(self, name, line):
        self.sent.append((name, line))

    def scratch(self, what, name, end=''):
        return Path(self.runtime) / (what + end)


class Feeds(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def test_a_label_for_a_sound_output(self):
        from mesmerize_widgets import controls
        said = '  * node.description = "Navi 48 HDMI/DP Audio Controller"\n    node.name = "hdmi"\n    device.profile.name = "x"\n'
        with mock.patch.object(controls, 'output', lambda *command, **_: said if 'inspect' in command else 'Volume: 0.40'):
            def shown(labels):
                one = controls.Controls(Server(self.folder, 'controls', outputs=labels))
                one.state, one.stale = {}, {'audio'}
                return one.value()['output']
            self.assertEqual(shown({'hdmi': 'TV - HDMI'}), 'TV - HDMI')
            for labels in ({}, {'usb': 'Headphones'}, {'hdmi': '  '}, {'hdmi': 5}, 'nonsense', None):
                self.assertEqual(shown(labels), 'Navi 48 HDMI/DP Audio Controller')
            self.assertEqual(controls.outputs(), {'hdmi': 'Navi 48 HDMI/DP Audio Controller'})      # pactl said nothing useful
        both = '[{"name": "hdmi", "description": "Navi"}, {"name": "usb", "description": "Headset"}]'
        with mock.patch.object(controls, 'output', lambda *command, **_: both if 'pactl' in command else ''):
            self.assertEqual(controls.outputs(), {'hdmi': 'Navi', 'usb': 'Headset'})

    def test_shortcuts_left_empty_stay_empty(self):
        with mock.patch.object(feeds, 'usual_applications', lambda: ['a', 'b']), \
                mock.patch.object(feeds, 'application', lambda name: {'id': name, 'name': name, 'icon': 'x'}):
            def shown(**settings):
                return [one['id'] for one in feeds.Shortcuts(Server(self.folder, 'shortcuts', **settings)).value()['shortcuts-1']]
            self.assertEqual(shown(), ['a', 'b'])
            self.assertEqual(shown(apps=[]), [])
            self.assertEqual(shown(apps=['c']), ['c'])
        layout = Server(self.folder, 'shortcuts').layout
        layout.set(layout.widgets[0], 'apps', [])
        self.assertEqual(layout.widgets[0].settings, {'apps': []})

    def test_a_started_program_outlives_what_started_it(self):
        """With the real systemd, where there is one: `gio launch` is gone at once, the program must not go with it."""
        started = []
        with mock.patch.dict(os.environ), mock.patch.object(feeds.shutil, 'which', lambda _name: '/usr/bin/systemd-run'), \
                mock.patch.object(feeds.subprocess, 'Popen', lambda command, **_: started.append(command)):
            os.environ.pop('MESMERIZE_WIDGETS_TEST', None)
            feeds.launch('gio', 'launch', 'x.desktop')
        self.assertIn('--scope', started[0][:started[0].index('--')])
        if os.system('systemctl --user is-active --quiet default.target 2>/dev/null'):
            self.skipTest('no systemd session here')
        mark, script = Path(self.folder) / 'mark', Path(self.folder) / 'child'
        script.write_text(f'#!/bin/sh\n(sleep 1; echo yes > {mark}) &\n')
        script.chmod(0o755)
        with mock.patch.dict(os.environ):
            os.environ.pop('MESMERIZE_WIDGETS_TEST', None)
            feeds.launch(str(script))
            time.sleep(2.5)
        self.assertTrue(mark.exists())

    def feed(self, sort, *kinds, **settings):
        one = sort(Server(self.folder, *kinds, **settings))
        one.begin()
        self.addCleanup(one.end)
        return one

    def test_clock(self):
        at = datetime.datetime(2026, 12, 28, 0, 5, 9)
        with mock.patch.object(feeds, 'moment', lambda zone: at):
            face = self.feed(feeds.Clock, 'clock').value()['clock-1']
            self.assertEqual((face['time'], face['half'], face['date'], face['city']), ('00:05', '', 'Monday, December 28', ''))
            face = self.feed(feeds.Clock, 'clock', hours='12', seconds=True, zone='America/New_York').value()['clock-1']
            self.assertEqual((face['time'], face['half'], face['city']), ('12:05:09', 'AM', 'New York'))
        self.assertEqual(feeds.moment('No/Such').hour, datetime.datetime.now().hour, 'an unknown zone is the time here')

    def test_a_turned_hand_keeps_the_middle_in_the_middle(self):
        import math
        for part in (0, .1, .25, .5, .77):
            one, angle = feeds.turned(part), 2 * math.pi * part
            x, y = 50 + float(one['x'][:-1]), 50 + float(one['y'][:-1])       # the middle, moved, then turned as eww does
            self.assertAlmostEqual(x * math.cos(angle) - y * math.sin(angle), 50, places=1)
            self.assertAlmostEqual(x * math.sin(angle) + y * math.cos(angle), 50, places=1)

    def test_calendar(self):
        class Day(datetime.date):
            @classmethod
            def today(cls):
                return cls(2028, 2, 29)
        with mock.patch.object(feeds.datetime, 'date', Day):
            month = self.feed(feeds.Calendar, 'calendar')
            page = month.value()['calendar-1']
            self.assertEqual((page['title'], page['names'][0], len(page['weeks'])), ('February 2028', 'Su', 5))
            self.assertEqual([one['day'] for week in page['weeks'] for one in week if 'today' in one['look']], ['29'])
            month.do('calendar-1', 'next')
            self.assertEqual(month.value()['calendar-1']['title'], 'March 2028')
            for _ in range(3):
                month.do('calendar-1', 'previous')
            self.assertEqual(month.value()['calendar-1']['title'], 'December 2027')
            month.do('calendar-1', 'today')
            self.assertEqual(month.value()['calendar-1']['title'], 'February 2028')
            self.assertEqual(self.feed(feeds.Calendar, 'calendar', monday=True).value()['calendar-1']['names'][0], 'Mo')

    def test_timer(self):
        timer = self.feed(feeds.Timer, 'timer', minutes=5, sound=False)
        self.assertEqual(timer.value()['timer-1']['left'], '5:00')
        now = time.time()
        with mock.patch.object(feeds.time, 'time', lambda: now):
            timer.do('timer-1', 'toggle')
        with mock.patch.object(feeds.time, 'time', lambda: now + 61):
            self.assertEqual((timer.value()['timer-1']['left'], timer.value()['timer-1']['runs']), ('3:59', True))
            again = self.feed(feeds.Timer, 'timer', minutes=5, sound=False)
            self.assertEqual(again.value()['timer-1']['left'], '3:59', 'it runs on when the widgets are restarted')
            timer.do('timer-1', 'toggle')
        with mock.patch.object(feeds.time, 'time', lambda: now + 500):
            self.assertEqual((timer.value()['timer-1']['left'], timer.value()['timer-1']['runs']), ('3:59', False))
            timer.do('timer-1', 'toggle')
        with mock.patch.object(feeds.time, 'time', lambda: now + 5000), mock.patch.object(feeds.subprocess, 'Popen') as told:
            self.assertEqual((timer.value()['timer-1']['left'], timer.value()['timer-1']['runs']), ('5:00', False))
            timer.value()
            self.assertEqual(told.call_count, 1, 'told once')

    def test_the_sun_and_the_moon(self):
        # US Naval Observatory: New York, 21 June 2026: 05:25 and 20:31 EDT; full moons 24 Dec 2026 01:28 and new 9 Dec 2026 00:52 UTC
        rise, down = feeds.sun_times(datetime.date(2026, 6, 21), 40.71, -74.01)
        for got, want in ((rise, datetime.datetime(2026, 6, 21, 9, 25)), (down, datetime.datetime(2026, 6, 22, 0, 31))):
            self.assertLess(abs((got.replace(tzinfo=None) - want).total_seconds()), 180)
        self.assertIsNone(feeds.sun_times(datetime.date(2026, 6, 21), 80, 0), 'no sunset in the far north')
        utc = datetime.timezone.utc
        self.assertEqual(feeds.moon(datetime.datetime(2026, 12, 24, 1, tzinfo=utc))[0], 'Full moon')
        self.assertEqual(feeds.moon(datetime.datetime(2026, 12, 9, 1, tzinfo=utc))[0], 'New moon')

    def test_speed(self):
        self.assertEqual([feeds.speed(rate) for rate in (0, 999, 1500, 12_345_678, 2.5e9)], ['0 B/s', '999 B/s', '1.5 kB/s', '12 MB/s', '2.5 GB/s'])

    def test_games_are_steams_own_list_newest_first(self):
        steam = Path(self.folder) / 'Steam'
        (steam / 'steamapps').mkdir(parents=True)
        for number, name, played in ((1, 'Old', 10), (2, 'New', 20), (3, 'Never', 0), (4, 'Proton 10.0', 30)):
            (steam / f'steamapps/appmanifest_{number}.acf').write_text(f'"appid" "{number}"\n"name" "{name}"\n"LastPlayed" "{played}"')
        with mock.patch.object(feeds, 'DATA', Path(self.folder)):
            self.assertEqual([game['name'] for game in self.feed(feeds.Games, 'games').value()['games']], ['New', 'Old'])

    def test_only_a_number_starts_a_game_and_only_a_known_program_starts(self):
        with mock.patch.object(feeds, 'launch') as started:
            self.feed(feeds.Games, 'games').do('games-1', 'play', '1; rm -rf x')
            self.feed(feeds.Shortcuts, 'shortcuts').do('shortcuts-1', 'start', '/tmp/evil.desktop')
            self.feed(feeds.Drives, 'drives').do('drives-1', 'open', '/not/a/drive')
            self.assertEqual(started.call_count, 0)
            self.feed(feeds.Games, 'games').do('games-1', 'play', '570')
            started.assert_called_once_with('steam', 'steam://rungameid/570')

    def test_an_icon_name_cannot_break_out_of_the_style(self):
        self.assertEqual(feeds.picture_css("a'); evil: url('x"), "-gtk-icontheme('aevilurlx')")
        self.assertEqual(feeds.picture_css("/a'b.png"), "url('file:///a%27b.png')")

    def test_a_feed_that_fails_says_nothing_and_harms_nobody(self):
        class Broken(feeds.Feed):
            name = 'broken'

            def value(self):
                raise ValueError('no')
        one = self.feed(Broken)
        with mock.patch('builtins.print'):
            one.say()
        self.assertEqual(one.server.sent, [])


class Endless(unittest.TestCase):
    def test_a_name_is_one_line_of_at_most_200(self):
        self.assertEqual(feeds.line(' A song\n\tin two lines '), 'A song in two lines')
        self.assertEqual(len(feeds.line('W' * 100_000)), 201)

    def test_long_words_can_break_and_ordinary_ones_do_not(self):
        self.assertEqual(feeds.breakable('Call the dentist yesterday'), 'Call the dentist yesterday')
        for word in ('W' * 9, 'Donaudampfschifffahrt', '東京都特許許可局長今日急遽'):
            self.assertIn('\u200b', feeds.breakable(word))
            self.assertEqual(feeds.breakable(word).replace('\u200b', ''), word)

    def test_one_sign_is_never_taken_apart(self):
        family = '👨\u200d👩\u200d👧\u200d👦'
        self.assertEqual(set(''.join(feeds.breakable(family * 13).split('\u200b')).replace(family, '')), set())
        self.assertTrue(all(len(part) % len(family) == 0 for part in feeds.breakable(family * 13).split('\u200b')))
        self.assertTrue(all(not part.startswith('\u0301') for part in feeds.breakable('e\u0301' * 40).split('\u200b')))


if __name__ == '__main__':
    unittest.main()
