"""Reminders for the calendar: the file, the checks on what is typed, the days they mark and the timed ones that are due."""
import datetime
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))

from mesmerize_widgets import reminders  # noqa: E402


class Reminders(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file = os.path.join(folder.name, 'sub', 'reminders.json')

    def test_add_writes_one_entry_and_lists_it(self):
        entry = reminders.add('2027-01-15', '  renew   the  passport ', '09:30', file=self.file)
        self.assertEqual(entry['text'], 'renew the passport')
        self.assertEqual(entry['time'], '09:30')
        with open(self.file, encoding='utf-8') as handle:
            self.assertEqual(json.load(handle), [entry])

    def test_no_time_means_no_time_key(self):
        entry = reminders.add('2027-02-01', 'bins', file=self.file)
        self.assertNotIn('time', entry)

    def test_bad_input_is_refused_and_nothing_is_written(self):
        for date, text, time in [('2027-02-31', 'x', None), ('15/01/2027', 'x', None), ('2027-01-15', '   ', None),
                                 ('2027-01-15', 'x', '9am'), ('2027-01-15', 'x', '24:00')]:
            with self.assertRaises(reminders.Problem, msg=(date, text, time)):
                reminders.add(date, text, time, file=self.file)
        self.assertFalse(os.path.exists(self.file))

    def test_a_file_that_is_not_a_list_is_not_overwritten(self):
        os.makedirs(os.path.dirname(self.file), exist_ok=True)
        with open(self.file, 'w', encoding='utf-8') as handle:
            json.dump({'not': 'a list'}, handle)
        with self.assertRaises(reminders.Problem):
            reminders.add('2027-01-15', 'x', file=self.file)
        with open(self.file, encoding='utf-8') as handle:
            self.assertEqual(json.load(handle), {'not': 'a list'})

    def test_remove_by_id(self):
        first = reminders.add('2027-01-15', 'one', file=self.file)
        reminders.add('2027-01-16', 'two', file=self.file)
        self.assertEqual(reminders.remove(first['id'], file=self.file), first)
        self.assertEqual([e['text'] for e in reminders.load(self.file)], ['two'])
        with self.assertRaises(reminders.Problem):
            reminders.remove('nope', file=self.file)

    def test_days_marks_only_that_month_and_skips_bad_entries(self):
        entries = [{'id': 'a', 'date': '2027-01-15', 'text': 'x'}, {'id': 'b', 'date': '2027-01-15', 'text': 'y'},
                   {'id': 'c', 'date': '2027-02-01', 'text': 'z'}, {'id': 'd', 'date': 'soon', 'text': 'bad'},
                   'not a dict']
        marked = reminders.days(entries, 2027, 1)
        self.assertEqual(sorted(marked), [15])
        self.assertEqual(len(marked[15]), 2)

    def test_due_only_for_today_after_the_time_and_once(self):
        now = datetime.datetime(2027, 1, 15, 10, 0)
        entries = [{'id': 'early', 'date': '2027-01-15', 'time': '09:30', 'text': 'early'},
                   {'id': 'late', 'date': '2027-01-15', 'time': '10:30', 'text': 'late'},
                   {'id': 'yesterday', 'date': '2027-01-14', 'time': '09:00', 'text': 'old'},
                   {'id': 'whole-day', 'date': '2027-01-15', 'text': 'no time'}]
        self.assertEqual([e['id'] for e in reminders.due(entries, now)], ['early'])
        self.assertEqual([e['id'] for e in reminders.due(entries, now, shown={'early'})], [])

    def test_describe(self):
        self.assertEqual(reminders.describe({'id': '1a', 'date': '2027-01-15', 'time': '09:30', 'text': 'x'}),
                         '1a  2027-01-15 09:30  x')


class CalendarFeed(unittest.TestCase):
    """The calendar feed: the day with a reminder gets the `event` look; a timed reminder that is due is announced once."""

    def setUp(self):
        from unittest import mock
        from test_feeds import Server
        from mesmerize_widgets import feeds
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file = os.path.join(folder.name, 'reminders.json')
        patcher = mock.patch.dict(os.environ, {'MESMERIZE_REMINDERS': self.file})
        patcher.start()
        self.addCleanup(patcher.stop)
        self.server = Server(folder.name, 'calendar')
        self.feed = feeds.Calendar(self.server)
        self.feed.begin()
        self.feeds = feeds

    def cells(self):
        page = next(iter(self.feed.value().values()))
        return [cell for week in page['weeks'] for cell in week]

    def test_the_reminder_day_gets_event_and_today_stays_today(self):
        today = datetime.date.today()
        reminders.add(today.isoformat(), 'dentist', file=self.file)
        cell = next(c for c in self.cells() if c['day'] == str(today.day) and 'today' in c['look'])
        self.assertIn('event', cell['look'].split())
        other = [c for c in self.cells() if c['day'] != str(today.day) and 'event' in c['look']]
        self.assertEqual(other, [])

    def test_no_reminders_no_event(self):
        self.assertFalse(any('event' in c['look'] for c in self.cells()))

    def test_the_hover_text_lists_the_day_and_a_page_turned_to_next_month_is_marked(self):
        today = datetime.date.today()
        nxt = (today.replace(day=1) + datetime.timedelta(days=40)).replace(day=5)
        reminders.add(nxt.isoformat(), 'dentist', '09:30', file=self.file)
        reminders.add(nxt.isoformat(), 'bins', file=self.file)
        self.feed.do('calendar-1', 'next')
        page = next(iter(self.feed.value().values()))
        cell = next(c for week in page['weeks'] for c in week if c['day'] == '5' and 'other' not in c['look'])
        self.assertIn('event', cell['look'].split())
        self.assertEqual(cell['tip'], '09:30 dentist\nbins')
        empty = next(c for week in page['weeks'] for c in week if c['day'] == '6' and 'other' not in c['look'])
        self.assertEqual(empty['tip'], '')

    def test_a_due_timed_reminder_is_announced_once(self):
        from unittest import mock
        now = datetime.datetime.now()
        reminders.add(now.date().isoformat(), 'stretch', '00:00', file=self.file)
        with mock.patch.object(self.feeds, 'output') as shown:
            self.feed.value()
            self.feed.value()
        shown.assert_called_once()
        self.assertEqual(shown.call_args.args[-1], 'stretch')


if __name__ == '__main__':
    unittest.main()
