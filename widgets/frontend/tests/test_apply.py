"""Putting the desktop in the state the layout describes: which eww commands that takes, and what gets remembered."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))

from mesmerize_widgets import desk
from mesmerize_widgets.model import Catalog, Kind, Layout, Widget

CLOCK = ('clock-1', 'clock', 0, 'top right', 40, 40, 300, 140, 1600)
NOTES = ('notes-1', 'notes', 1, 'bottom left', 0, 96, 200, 200, 1600)
SCREENS = ['TV', 'Desk']


class Plans(unittest.TestCase):
    def test_a_widget_becomes_one_eww_command(self):
        clock = Kind('clock', 'Clock', '', (300, 140), (200, 100), 'both', True)
        self.assertEqual(desk.spec(Widget(*CLOCK[:8]), clock, 0), CLOCK)
        self.assertEqual(desk.spec(Widget('clock-1', 'clock', 0, 'top right', 40, 40, 600, 280), clock, 0)[-1], 3200, 'twice the text')
        self.assertEqual(desk.arguments(CLOCK), ['open', 'clock', '--id', 'clock-1', '--arg', 'id=clock-1', '--screen', '0',
                                                 '--anchor', 'top right', '--pos', '40x40', '--size', '300x140'])

    def test_a_card_too_small_for_its_text_says_how_large_its_content_is(self):
        clock = Kind('clock', 'Clock', '', (300, 140), (400, 200), 'both', True, need=(200, 100), text=2)
        self.assertEqual(desk.spec(Widget('a', 'clock', 0, 'top left', 0, 0, 300, 220), clock, 0)[-3:], (3200, 400, 200))
        self.assertEqual(len(desk.spec(Widget('a', 'clock', 0, 'top left', 0, 0, 400, 200), clock, 0)), 9, 'it fits')

    def test_on_an_empty_desktop_everything_is_opened_in_order(self):
        self.assertEqual(desk.plan([CLOCK, NOTES], {}, {}), [('open', CLOCK), ('open', NOTES)])

    def test_what_is_already_there_as_wanted_is_left_alone(self):
        applied = {'clock-1': CLOCK, 'notes-1': NOTES}
        self.assertEqual(desk.plan([CLOCK, NOTES], {'clock-1': 'clock', 'notes-1': 'notes'}, applied), [])

    def test_a_widget_too_far_out_for_the_screen_is_pulled_in(self):
        clock = Kind('clock', 'Clock', '', (300, 140), (200, 100), 'both', True)
        self.assertEqual(desk.spec(Widget('a', 'clock', 0, 'top right', 3000, 1000, 300, 140), clock, 0, (1280, 720))[4:6], (980, 580))

    def test_two_screens_of_one_model_are_told_apart_by_where_they_stand(self):
        self.assertEqual(desk.name_screens([('TV', 1920, 0), ('Desk', 0, 900), ('TV', 0, 0)]), ['TV (2)', 'Desk', 'TV (1)'])

    def test_only_the_widget_that_changed_is_moved(self):
        moved = CLOCK[:4] + (96, 40, 300, 140, 1600)
        applied = {'clock-1': CLOCK, 'notes-1': NOTES}
        active = {'clock-1': 'clock', 'notes-1': 'notes'}
        self.assertEqual(desk.plan([moved, NOTES], active, applied), [('move', moved)])

    def test_a_widget_taken_off_the_layout_is_closed(self):
        applied = {'clock-1': CLOCK, 'notes-1': NOTES}
        self.assertEqual(desk.plan([NOTES], {'clock-1': 'clock', 'notes-1': 'notes'}, applied), [('close', 'clock-1')])

    def test_a_widget_taken_off_that_eww_no_longer_shows_needs_no_command(self):
        self.assertEqual(desk.plan([NOTES], {'notes-1': 'notes'}, {'clock-1': CLOCK, 'notes-1': NOTES}), [])

    def test_windows_this_tool_did_not_open_are_not_touched(self):
        self.assertEqual(desk.plan([CLOCK], {'my-bar': 'bar'}, {}), [('open', CLOCK)])

    def test_a_widget_eww_lost_is_opened_again(self):
        self.assertEqual(desk.plan([CLOCK], {}, {'clock-1': CLOCK}), [('open', CLOCK)])

    def test_a_widget_open_from_an_earlier_run_nobody_remembers_is_moved_into_place(self):
        self.assertEqual(desk.plan([CLOCK], {'clock-1': 'clock'}, {}), [('move', CLOCK)])

    def test_a_name_that_is_another_widget_now_is_opened_again(self):
        self.assertEqual(desk.plan([CLOCK], {'clock-1': 'notes'}, {'clock-1': CLOCK}), [('open', CLOCK)])

    def test_force_opens_everything_again(self):
        applied = {'clock-1': CLOCK, 'notes-1': NOTES, 'old-1': ('old-1', 'old', 0, 'top left', 0, 0, 9, 9, 1600)}
        active = {'clock-1': 'clock', 'notes-1': 'notes', 'old-1': 'old'}
        self.assertEqual(desk.plan([CLOCK, NOTES], active, applied, force=True),
                         [('close', 'old-1'), ('open', CLOCK), ('open', NOTES)])


class Recorder:
    """Stands where eww stands: notes what it was asked and answers as told."""

    def __init__(self, active=None, refuse=()):
        self.open_now, self.refuse, self.asked = dict(active or {}), set(refuse), []

    def active(self):
        return dict(self.open_now)

    def run(self, *arguments):
        self.asked.append(list(arguments))
        if arguments[0] == 'open':
            name = arguments[arguments.index('--id') + 1]
            if name in self.refuse:
                return 1, f'failed to open window `{name}`\n\nCaused by:\n    Failed to get monitor 1'
            self.open_now[name] = arguments[1]
        elif arguments[0] == 'close':
            self.open_now.pop(arguments[1], None)
        return 0, ''


class Late(unittest.TestCase):
    """eww's daemon may be too busy to answer in the tenth of a second eww gives it."""

    def eww(self, script):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.log, program = os.path.join(folder.name, 'log'), os.path.join(folder.name, 'eww')
        with open(program, 'w') as file:
            file.write(f'#!/bin/sh\nshift 2\necho "$*" >> {self.log}\nn=$(grep -c " open " {self.log})\n{script}\n')
        os.chmod(program, 0o755)
        eww = desk.Eww(folder.name, program)
        eww.ours = True
        return eww

    def said(self):
        with open(self.log) as file:
            return file.read().splitlines()

    def test_a_late_answer_is_not_a_reason_for_a_second_daemon(self):
        eww = self.eww('case "$*" in *active*) echo "clock-1: clock";; *) echo "Error while forwarding command to server" >&2; exit 1;; esac')
        self.assertEqual(eww.run(*desk.arguments(CLOCK)), (0, ''))
        self.assertEqual([line.split()[:2] for line in self.said()], [['--no-daemonize', 'open'], ['--no-daemonize', 'active-windows']])

    def test_what_never_arrived_is_asked_again(self):
        eww = self.eww('case "$*" in *active*) ;; *) [ $n -ge 3 ] || { echo "Failed to connect to daemon" >&2; exit 1; };; esac')
        self.assertEqual(eww.run(*desk.arguments(CLOCK))[0], 0)
        self.assertEqual(sum(' open ' in line for line in self.said()), 3)
        self.assertNotIn('daemon', self.said())

    def test_a_refusal_is_not_asked_again(self):
        eww = self.eww('echo "Failed to get monitor 1" >&2; exit 1')
        self.assertEqual(eww.run(*desk.arguments(CLOCK)), (1, 'Failed to get monitor 1'))
        self.assertEqual(len(self.said()), 1)


class Module:
    """Stands where the module inside eww stands."""

    def __init__(self, there=True):
        self.there, self.heard = there, []

    def say(self, *words):
        self.heard.append(words)
        return self.there

    def box(self, one):
        return self.say('box', one)


class Applying(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.state = os.path.join(self.folder.name, 'run', 'applied.json')
        kinds = {'clock': {'size': [300, 140]}, 'notes': {'size': [200, 200]}}
        catalog = Catalog.from_data({'version': 1, 'widgets': kinds}, 'catalog.json')
        self.layout = Layout(os.path.join(self.folder.name, 'layout.json'), catalog, [Widget(*CLOCK[:8]), Widget(*NOTES[:8])])
        self.place = Module()
        self.addCleanup(setattr, desk, 'sizes', desk.sizes)
        desk.sizes = lambda: [(1920, 1080), (1920, 1080)]

    def apply(self, eww):
        return desk.apply(eww, self.place, self.layout, self.state, SCREENS)

    def test_the_first_time_opens_both_and_the_second_time_does_nothing(self):
        eww = Recorder()
        self.assertEqual(self.apply(eww), [])
        self.assertEqual(eww.asked, [desk.arguments(CLOCK), desk.arguments(NOTES)])
        eww.asked.clear()
        self.assertEqual(self.apply(eww), [])
        self.assertEqual(eww.asked, [])

    def test_a_move_and_a_removal_are_the_only_commands(self):
        eww = Recorder()
        self.apply(eww)
        eww.asked.clear()
        self.layout.get('notes-1').y = 104
        self.layout.remove('clock-1')
        self.assertEqual(self.apply(eww), [])
        moved = NOTES[:5] + (104, 200, 200, 1600)
        self.assertEqual(eww.asked, [['close', 'clock-1']])
        self.assertEqual(self.place.heard[-2:], [('forget', 'clock-1'), ('box', moved)])
        self.assertEqual(eww.open_now, {'notes-1': 'notes'})

    def test_without_the_module_a_move_opens_the_window_again(self):
        eww, self.place = Recorder(), Module(there=False)
        self.apply(eww)
        eww.asked.clear()
        self.layout.get('notes-1').y = 104
        self.assertEqual(self.apply(eww), [])
        self.assertEqual(eww.asked, [desk.arguments(NOTES[:5] + (104, 200, 200, 1600))])

    def test_a_widget_eww_refuses_is_reported_and_tried_again_next_time(self):
        eww = Recorder(refuse=['notes-1'])
        problems = self.apply(eww)
        self.assertEqual(len(problems), 1)
        self.assertIn('notes-1', problems[0])
        self.assertIn('Failed to get monitor 1', problems[0])
        with open(self.state) as file:
            self.assertEqual(list(json.load(file)), ['clock-1'])
        eww.refuse.clear()
        eww.asked.clear()
        self.assertEqual(self.apply(eww), [])
        self.assertEqual(eww.asked, [desk.arguments(NOTES)])

    def test_a_widget_whose_kind_is_gone_is_closed_and_named(self):
        eww = Recorder()
        self.apply(eww)
        eww.asked.clear()
        del self.layout.catalog.kinds['notes']
        problems = self.apply(eww)
        self.assertEqual(eww.asked, [['close', 'notes-1']])
        self.assertEqual(len(problems), 1)
        self.assertIn('notes-1', problems[0])

    def test_a_remembered_state_that_cannot_be_read_counts_as_none(self):
        os.makedirs(os.path.dirname(self.state))
        with open(self.state, 'w') as file:
            file.write('{"clock-1": [')
        eww = Recorder(active={'clock-1': 'clock'})
        self.assertEqual(self.apply(eww), [])
        self.assertEqual(eww.asked, [desk.arguments(NOTES)])
        self.assertIn(('box', CLOCK), self.place.heard)


if __name__ == '__main__':
    unittest.main()
