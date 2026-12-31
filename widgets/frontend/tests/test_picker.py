"""The picker's icons: a program with no icon must still get one (the crates settings failed on it)."""
import unittest
from unittest import mock

from gi.repository import Gio

from mesmerize_widgets import edit


class PickerIcons(unittest.TestCase):
    def test_no_icon_gets_a_plain_one(self):
        self.assertIsInstance(edit.icon_of(None), Gio.ThemedIcon)
        self.assertIsInstance(edit.icon_of(''), Gio.ThemedIcon)

    def test_theme_name_and_file_path(self):
        self.assertIsInstance(edit.icon_of('firefox'), Gio.ThemedIcon)
        self.assertIsInstance(edit.icon_of('/usr/share/pixmaps/x.png'), Gio.FileIcon)

    def test_program_without_icon_gets_its_file_type_icon(self):
        class NoIcon:
            def get_icon(self):
                return None

            def get_supported_types(self):
                return ['application/x-dvi']
        icon = edit.program_icon(NoIcon())
        self.assertIsInstance(icon, Gio.ThemedIcon)
        self.assertIn('application-x-dvi', icon.get_names())

    def test_program_with_no_type_gets_a_plain_program_icon(self):
        class Bare:
            def get_icon(self):
                return None

            def get_supported_types(self):
                return []

            def get_id(self):
                return ''

            def get_generic_name(self):
                return ''

            def get_display_name(self):
                return ''
        self.assertIn('application-x-executable', edit.program_icon(Bare()).get_names())

    def test_xdvi_gets_the_dvi_icon_from_its_own_words(self):
        class XDvi:                                     # xdvi.desktop has no Icon and no MimeType
            def get_icon(self):
                return None

            def get_supported_types(self):
                return []

            def get_id(self):
                return 'xdvi.desktop'

            def get_generic_name(self):
                return 'DVI Viewer'

            def get_display_name(self):
                return 'XDvi'
        class Theme:                                    # the test does not depend on which icon theme is installed
            def has_icon(self, name):
                return name == 'application-x-dvi'
        with mock.patch.object(edit.Gtk.IconTheme, 'get_default', return_value=Theme()):
            self.assertIn('application-x-dvi', edit.program_icon(XDvi()).get_names())

    def test_icon_object_is_kept(self):
        icon = Gio.ThemedIcon.new('firefox')
        self.assertIs(edit.icon_of(icon), icon)


if __name__ == '__main__':
    unittest.main()
