"""The watch's eww state probe (the watchdog that restarts eww when its GUI stops answering)."""
import os
import sys
import time
import unittest
from types import SimpleNamespace

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))

from mesmerize_widgets import watch


def session(program):
    return SimpleNamespace(eww=SimpleNamespace(program=program), config='/nowhere')


def answer(probe, seconds=10):
    end = time.monotonic() + seconds
    while not probe.get('done') and time.monotonic() < end:
        time.sleep(0.02)
    return probe


class StateProbe(unittest.TestCase):
    def test_an_answer_counts_its_bytes(self):
        probe = answer(watch.state_probe(session('/bin/echo')))
        self.assertTrue(probe['done'])
        self.assertGreater(probe['bytes'], 0)

    def test_no_program_is_no_answer(self):
        probe = answer(watch.state_probe(session('/nonexistent/eww-for-test')))
        self.assertEqual((probe['done'], probe['bytes']), (True, 0))

    def test_a_program_that_fails_prints_nothing_and_is_no_answer(self):
        probe = answer(watch.state_probe(session('/bin/false')))
        self.assertEqual((probe['done'], probe['bytes']), (True, 0))

    def test_the_gui_trace_of_a_live_process_is_text(self):
        self.assertIsInstance(watch.gui_trace(os.getpid()), str)

    def test_the_gui_trace_of_a_missing_process_says_why(self):
        self.assertEqual(watch.gui_trace(2 ** 30), 'FileNotFoundError')


if __name__ == '__main__':
    unittest.main()
