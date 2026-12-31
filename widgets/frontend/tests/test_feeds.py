"""What the widgets say: the sums behind clock, calendar, sky and timer, and the reading of files."""
import datetime
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock


def flat(rows):
    """The crates grid's rows, as one list of apps."""
    return [one for row in rows for one in row]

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

    def feed(self, sort, *kinds, **settings):
        one = sort(Server(self.folder, *kinds, **settings))
        one.begin()
        self.addCleanup(one.end)
        return one

    def test_crates_left_empty_stay_empty(self):
        boxed = [{'name': 'a', 'label': 'A', 'icon': 'x', 'net': 'off', 'approved': True, 'command': ['/bin/a'], 'running': 0},
                 {'name': 'b', 'label': 'B', 'icon': 'x', 'net': 'on', 'approved': True, 'command': ['/bin/b'], 'running': 0}]
        with mock.patch.object(feeds, 'crate_apps', lambda: boxed):
            def shown(**settings):
                return [one['id'] for one in flat(feeds.Crates(Server(self.folder, 'crates', **settings)).value()['crates-1'])]
            self.assertEqual(shown(), ['a', 'b'])
            self.assertEqual(shown(apps=[], hidden=['a', 'b']), [])   # every crate app taken off: nothing shown
            self.assertEqual(shown(apps=['c'], hidden=['a', 'b']), [])  # not a crate app: nothing shown
            self.assertEqual(shown(apps=['b'], hidden=['a']), ['b'])
        layout = Server(self.folder, 'crates').layout
        layout.set(layout.widgets[0], 'apps', [])

    def test_crate_tile_shows_internet_and_its_switch(self):
        boxed = [{'name': 'b', 'label': 'B', 'icon': '/x.png', 'net': 'on', 'approved': True, 'command': ['/bin/b'], 'running': 0}]
        with mock.patch.object(feeds, 'crate_apps', lambda: boxed):
            tile = flat(feeds.Crates(Server(self.folder, 'crates')).value()['crates-1'])[0]
        self.assertEqual((tile['net'], tile['next']), (True, 'off'))

    def test_crate_names_switch_reaches_the_tile(self):
        boxed = [{'name': 'b', 'label': 'B', 'icon': '/x.png', 'net': 'on', 'approved': True, 'command': ['/bin/b'], 'running': 0}]
        with mock.patch.object(feeds, 'crate_apps', lambda: boxed):
            on = flat(feeds.Crates(Server(self.folder, 'crates')).value()['crates-1'])
            off = flat(feeds.Crates(Server(self.folder, 'crates', names=False)).value()['crates-1'])
        self.assertEqual((on[0]['names'], off[0]['names']), (True, False))

    def test_a_new_crate_app_shows_unless_taken_off(self):
        boxed = [{'name': 'a', 'label': 'A', 'icon': 'x', 'net': 'off', 'approved': True, 'command': ['/bin/a'], 'running': 0},
                 {'name': 'new', 'label': 'New', 'icon': 'x', 'net': 'off', 'approved': True, 'command': ['/bin/n'], 'running': 0}]
        with mock.patch.object(feeds, 'crate_apps', lambda: boxed):
            def shown(**settings):
                return [one['id'] for one in flat(feeds.Crates(Server(self.folder, 'crates', **settings)).value()['crates-1'])]
            self.assertEqual(shown(apps=['a']), ['a', 'new'])               # dropped in after the list was made: shows
            self.assertEqual(shown(apps=['a'], hidden=['new']), ['a'])      # taken off: stays off
            self.assertEqual(shown(hidden=['a']), ['new'])                  # no list yet: all but the hidden ones

    def test_crates_shows_every_app_in_rows_that_fit_the_width(self):
        # no cap on how many apps: the widget scrolls to the rest; the columns follow the width (the test widget is 300 wide:
        # (300 - 40) // 84 = 3 cells of the small size per row)
        boxed = [{'name': f'app{n}', 'label': f'App {n}', 'icon': 'x', 'net': 'off', 'approved': True, 'command': ['/bin/x'], 'running': 0}
                 for n in range(20)]
        with mock.patch.object(feeds, 'crate_apps', lambda: boxed):
            rows = feeds.Crates(Server(self.folder, 'crates', icons='small')).value()['crates-1']
        self.assertEqual(len(flat(rows)), 20)
        self.assertEqual([len(row) for row in rows], [3] * 6 + [2])

    def test_a_drop_on_the_widget_adds_that_file_to_crate(self):
        with mock.patch.object(feeds, 'crate_add', return_value='mesmerterm') as added:
            feeds.Crates(Server(self.folder, 'crates')).do('crates-1', 'drop', 'file:///usr/share/applications/my%20app.desktop')
            feeds.Crates(Server(self.folder, 'crates')).do('crates-1', 'drop', 'https://example.com/x')
        self.assertEqual([call.args for call in added.call_args_list], [('/usr/share/applications/my app.desktop',)])

    def test_crate_add_returns_the_name_crate_app_printed(self):
        done = mock.Mock(returncode=0, stdout='brave-browser\n')
        with mock.patch.object(feeds.subprocess, 'run', lambda *a, **k: done):
            self.assertEqual(feeds.crate_add('/usr/share/applications/brave.desktop'), 'brave-browser')
        done.returncode = 1
        with mock.patch.object(feeds.subprocess, 'run', lambda *a, **k: done):
            self.assertIsNone(feeds.crate_add('/nope.desktop'))

    def test_crate_settings_button_opens_the_crate_window(self):
        boxed = [{'name': 'a', 'label': 'A', 'icon': 'x', 'net': 'off', 'approved': True, 'command': ['/bin/a'], 'running': 0}]
        with mock.patch.object(feeds, 'crate_apps', lambda: boxed), mock.patch.object(feeds, 'launch') as launch, \
                mock.patch.object(feeds.subprocess, 'run') as run:
            feeds.Crates(Server(self.folder, 'crates')).do('crates-1', 'menu')
            self.assertEqual(run.call_args.args[0], ['mesmerize-widgets', 'finish'])
            feeds.Crates(Server(self.folder, 'crates')).do('crates-1', 'menu', 'a')
            feeds.Crates(Server(self.folder, 'crates')).do('crates-1', 'menu', 'not-a-crate-app')
        self.assertEqual([call.args for call in launch.call_args_list],
                         [('crate-app',), ('crate-app', '--settings', 'a'), ('crate-app',)])

    def test_crate_start_and_internet_go_through_crate(self):
        boxed = [{'name': 'a', 'label': 'A', 'icon': 'x', 'net': 'off', 'approved': True, 'command': ['/bin/a', '-x'], 'running': 0},
                 {'name': 'z', 'label': 'Z', 'icon': 'x', 'net': 'off', 'approved': False, 'command': ['/bin/z'], 'running': 0}]
        with mock.patch.object(feeds, 'crate_apps', lambda: boxed), mock.patch.object(feeds, 'launch') as started, \
                mock.patch.object(feeds.subprocess, 'run') as run:
            feed = self.feed(feeds.Crates, 'crates')
            feed.do('crates-1', 'start', 'a')
            self.assertEqual(started.call_args[0][-3:], ('--', '/bin/a', '-x'))
            feed.do('crates-1', 'start', 'z')                      # not approved: the window shows what it asks for first
            self.assertEqual(started.call_args[0], ('crate-app',))
            feed.do('crates-1', 'net', 'a', 'on')
            self.assertEqual(run.call_args[0][0][-3:], ['a', 'net', 'on'])
            feed.do('crates-1', 'net', 'a', 'on; rm -rf x')         # only on or off
            self.assertEqual(run.call_count, 1)
            feed.do('crates-1', 'start', 'not-an-app')
            self.assertEqual(started.call_count, 2)

    def test_only_a_number_starts_a_game_and_only_a_known_program_starts(self):
        with mock.patch.object(feeds, 'launch') as started:
            self.feed(feeds.Games, 'games').do('games-1', 'play', '1; rm -rf x')
            self.feed(feeds.Crates, 'crates').do('crates-1', 'start', '/tmp/evil.desktop')
            self.feed(feeds.Drives, 'drives').do('drives-1', 'open', '/not/a/drive')
            self.assertEqual(started.call_count, 0)
            self.feed(feeds.Games, 'games').do('games-1', 'play', '570')
            started.assert_called_once_with('steam', 'steam://rungameid/570')

    def test_an_icon_name_cannot_break_out_of_the_style(self):
        with mock.patch.object(feeds, 'icon_known', lambda name: True):
            self.assertEqual(feeds.picture_css("a'); evil: url('x"), "-gtk-icontheme('aevilurlx')")
        self.assertEqual(feeds.picture_css("/a'b.png"), "url('file:///a%27b.png')")

    def test_an_icon_the_theme_lacks_draws_the_generic_one(self):
        # the owner's GTK theme has no utilities-terminal: that drew a broken-image mark before
        with mock.patch.object(feeds, 'icon_known', lambda name: name == 'known'):
            self.assertEqual(feeds.picture_css('known'), "-gtk-icontheme('known')")
            missing = feeds.picture_css('utilities-terminal')
        if os.path.exists(feeds.GENERIC_ICON):
            self.assertEqual(missing, "url('file:///usr/share/icons/Cosmic/scalable/apps/application-default.svg')")
        else:
            self.assertEqual(missing, "-gtk-icontheme('utilities-terminal')")

    def test_a_drop_is_added_in_the_background_not_in_the_service(self):
        # the add takes seconds: the widget service must not wait for it (eww's drop timed out while it did)
        with mock.patch.object(feeds.threading, 'Thread') as thread:
            self.feed(feeds.Crates, 'crates').do('crates-1', 'drop', 'file:///usr/share/applications/a.desktop')
        thread.assert_called_once()
        self.assertEqual(thread.call_args.kwargs['args'], ('/usr/share/applications/a.desktop',))
        thread.return_value.start.assert_called_once()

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
