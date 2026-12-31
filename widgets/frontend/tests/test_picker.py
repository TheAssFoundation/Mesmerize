"""The picker's icons: a program with no icon must still get one (the crates settings failed on it)."""
import unittest

from gi.repository import Gio

from mesmerize_widgets import edit


class PickerIcons(unittest.TestCase):
    def test_no_icon_gets_a_plain_one(self):
        self.assertIsInstance(edit.icon_of(None), Gio.ThemedIcon)
        self.assertIsInstance(edit.icon_of(''), Gio.ThemedIcon)

    def test_theme_name_and_file_path(self):
        self.assertIsInstance(edit.icon_of('firefox'), Gio.ThemedIcon)
        self.assertIsInstance(edit.icon_of('/usr/share/pixmaps/x.png'), Gio.FileIcon)

    def test_icon_object_is_kept(self):
        icon = Gio.ThemedIcon.new('firefox')
        self.assertIs(edit.icon_of(icon), icon)


if __name__ == '__main__':
    unittest.main()
