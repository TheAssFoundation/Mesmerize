"""The panel's size cap (mesmerize_widgets/panel.py). Temporary files only: nothing of the owner's panel is read or written."""
import os
import tempfile
import unittest

from mesmerize_widgets import panel


class Cap(unittest.TestCase):
    def test_thresholds(self):
        self.assertEqual(panel.cap(3840), 'XL')
        self.assertEqual(panel.cap(2743), 'XL')     # 4K at 140 %
        self.assertEqual(panel.cap(1920), 'XL')     # 1080p at 100 %, 4K at 200 %
        self.assertEqual(panel.cap(1919), 'M')
        self.assertEqual(panel.cap(1280), 'M')      # 2560x1440 at 200 %
        self.assertEqual(panel.cap(1279), 'XS')
        self.assertEqual(panel.cap(960), 'XS')      # 1080p at 200 %
        self.assertEqual(panel.cap(0), 'XS')


class Apply(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix='panel-test.')
        self.panel = os.path.join(self.dir, 'size')
        self.state = os.path.join(self.dir, 'state.json')

    def size(self):
        with open(self.panel, encoding='utf-8') as handle:
            return handle.read().strip()

    def set(self, value):
        panel.write(value, self.panel)

    def apply(self, width):
        return panel.apply(width, panel=self.panel, state_file=self.state)

    def test_small_screen_takes_a_smaller_size_and_big_screen_gives_it_back(self):
        self.set('M')
        self.assertEqual(self.apply(960), 'XS')
        self.assertEqual(self.size(), 'XS')
        self.assertIsNone(self.apply(960))              # nothing changes twice
        self.assertEqual(self.apply(2743), 'M')         # the owner's M comes back
        self.assertEqual(self.size(), 'M')

    def test_a_size_that_fits_is_not_touched(self):
        self.set('L')
        self.assertIsNone(self.apply(3840))
        self.assertEqual(self.size(), 'L')

    def test_the_owner_changing_the_size_while_capped_is_the_new_choice(self):
        self.set('M')
        self.apply(960)                                 # capped to XS
        self.set('XL')                                  # the owner picks XL in Settings
        self.assertEqual(self.apply(960), 'XS')         # still capped while the screen is small
        self.assertEqual(self.apply(3840), 'XL')        # and the owner's XL once it fits

    def test_a_size_this_module_does_not_know_is_left_alone(self):
        with open(self.panel, 'w', encoding='utf-8') as handle:
            handle.write('Custom(44)\n')
        self.assertIsNone(self.apply(960))
        self.assertEqual(self.size(), 'Custom(44)')

    def test_a_missing_file_counts_as_the_default_M(self):
        self.assertIsNone(self.apply(3840))             # fits: nothing written
        self.assertFalse(os.path.exists(self.panel))
        self.assertEqual(self.apply(960), 'XS')         # too small: written
        self.assertEqual(self.size(), 'XS')


if __name__ == '__main__':
    unittest.main()
