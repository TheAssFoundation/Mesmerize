"""The part with no screen in it: the two files, where a widget sits, what a pointer does to it."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))

from mesmerize_widgets import model
from mesmerize_widgets.model import Catalog, Kind, Layout, Problem, Widget

AREA = (1920, 1080)

CATALOG = {
    'version': 1,
    'widgets': {
        'clock': {'title': 'Clock', 'about': 'The time and the date', 'size': [300, 140], 'min': [200, 100]},
        'controls': {'title': 'Quick controls', 'size': [300, 420], 'min': [300, 420], 'resize': 'width',
                     'many': False},
    },
    'start': [
        {'kind': 'clock', 'anchor': 'top right', 'x': 40, 'y': 40},
        {'kind': 'controls', 'anchor': 'top right', 'x': 40, 'y': 200, 'w': 320},
    ],
}


def catalog(data=None):
    return Catalog.from_data(CATALOG if data is None else data, 'catalog.json')


def read(path):
    with open(path) as file:
        return file.read()


class Files(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.path = os.path.join(self.folder.name, 'deep', 'widgets.json')

    def write(self, data):
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        with open(self.path, 'w') as file:
            file.write(data if isinstance(data, str) else json.dumps(data))

    def test_a_catalog_names_what_can_be_added(self):
        kinds = catalog().kinds
        self.assertEqual(list(kinds), ['clock', 'controls'])
        self.assertEqual(kinds['clock'],
                         Kind('clock', 'Clock', 'The time and the date', (300, 140), (200, 100), 'both', True, need=(200, 100)))
        self.assertEqual(kinds['controls'].resize, 'width')
        self.assertFalse(kinds['controls'].many)

    def test_a_fixed_widget_keeps_its_size_and_the_system_text(self):
        # a stored size of 1339x823 (from an old resize) must not blow a fixed widget up: it is drawn at the catalog size
        # with the system's text, so its text never grows with the window
        data = {'version': 1, 'widgets': {'crates': {'title': 'Crates', 'size': [320, 140], 'min': [140, 120],
                                                     'fixed': True, 'resize': 'none'}}}
        cat = Catalog.from_data(data, 'catalog.json', 1)
        widget = Widget('crates-1', 'crates', 0, 'bottom right', 648, 247, 1339, 823)
        layout = Layout('x', cat, [widget])
        layout.hold(widget)
        self.assertEqual((widget.w, widget.h), (320, 140))
        self.assertEqual(model.scale(widget, cat.kinds['crates']), 1)
        self.assertTrue(cat.kinds['crates'].fixed)

    def test_a_catalog_entry_needs_only_a_size(self):
        kind = catalog({'version': 1, 'widgets': {'note': {'size': [120, 80]}}}).kinds['note']
        self.assertEqual((kind.title, kind.about, kind.min, kind.resize, kind.many),
                         ('note', '', (120, 80), 'both', True))

    def test_a_catalog_with_a_mistake_says_where(self):
        for data, part in (({'version': 2, 'widgets': {}}, 'version'),
                           ({'version': 1, 'widgets': {'clock': {'size': [300]}}}, 'clock'),
                           ({'version': 1, 'widgets': {'clock': {'size': [300, 140], 'resize': 'diagonal'}}}, 'resize'),
                           ({'version': 1, 'widgets': {'clock': {'size': [100, 100], 'min': [200, 100]}}}, 'min'),
                           ({'version': 1, 'widgets': {'clock': {'size': [300, 140]}},
                             'start': [{'kind': 'calendar', 'anchor': 'top left', 'x': 0, 'y': 0}]}, 'calendar')):
            with self.assertRaises(Problem) as caught:
                catalog(data)
            self.assertIn('catalog.json', str(caught.exception))
            self.assertIn(part, str(caught.exception))

    def test_without_a_catalog_file_every_window_of_eww_can_be_added(self):
        kinds = Catalog.from_windows(['bar', 'clock']).kinds
        self.assertEqual(list(kinds), ['bar', 'clock'])
        self.assertEqual((kinds['bar'].title, kinds['bar'].size, kinds['bar'].min), ('bar', (300, 200), (48, 48)))

    def test_with_no_layout_file_the_desktop_starts_as_the_catalog_says(self):
        layout = Layout.load(self.path, catalog())
        self.assertEqual(layout.widgets, [Widget('clock-1', 'clock', 0, 'top right', 40, 40, 300, 140),
                                          Widget('controls-1', 'controls', 0, 'top right', 40, 200, 320, 420)])
        self.assertFalse(os.path.exists(self.path), 'reading must not write')

    def test_a_saved_layout_reads_back_the_same(self):
        layout = Layout.load(self.path, catalog())
        layout.widgets[0].x = 96
        layout.save()
        self.assertEqual(Layout.load(self.path, catalog()).widgets, layout.widgets)
        self.assertEqual(json.loads(read(self.path))['widgets'][0],
                         {'id': 'clock-1', 'kind': 'clock', 'screen': 0, 'anchor': 'top right', 'x': 96, 'y': 40,
                          'w': 300, 'h': 140, 'display': '', 'settings': {}, 'text': 1})
        self.assertEqual(os.listdir(os.path.dirname(self.path)), ['widgets.json'], 'no half-written file left')

    def test_an_emptied_desktop_stays_empty(self):
        layout = Layout.load(self.path, catalog())
        for widget in list(layout.widgets):
            layout.remove(widget.id)
        layout.save()
        self.assertEqual(Layout.load(self.path, catalog()).widgets, [])

    def test_a_layout_with_a_mistake_is_refused_and_left_alone(self):
        good = {'id': 'clock-1', 'kind': 'clock', 'screen': 0, 'anchor': 'top left', 'x': 0, 'y': 0, 'w': 300, 'h': 140}
        for data, part in (('{"version": 1, "widgets": [', 'widgets.json'),
                           ({'version': 7, 'widgets': []}, 'version'),
                           ({'version': 1, 'widgets': [dict(good, anchor='middle')]}, 'anchor'),
                           ({'version': 1, 'widgets': [dict(good, w='wide')]}, 'clock-1'),
                           ({'version': 1, 'widgets': [dict(good, x=-5)]}, 'clock-1'),
                           ({'version': 1, 'widgets': [good, good]}, 'twice')):
            self.write(data)
            before = read(self.path)
            with self.assertRaises(Problem) as caught:
                Layout.load(self.path, catalog())
            self.assertIn(part, str(caught.exception))
            self.assertEqual(read(self.path), before)

    def test_a_widget_whose_kind_is_gone_is_kept_in_the_file(self):
        self.write({'version': 1, 'widgets': [
            {'id': 'old-1', 'kind': 'old', 'screen': 0, 'anchor': 'top left', 'x': 0, 'y': 0, 'w': 10, 'h': 10}]})
        layout = Layout.load(self.path, catalog())
        self.assertEqual([widget.kind for widget in layout.widgets], ['old'])
        self.assertEqual(layout.known(), [])
        layout.save()
        self.assertEqual(json.loads(read(self.path))['widgets'][0]['id'], 'old-1')


class Changes(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.layout = Layout.load(os.path.join(self.folder.name, 'layout.json'), catalog())

    def test_a_new_widget_gets_the_next_free_name_and_its_usual_size(self):
        self.layout.widgets[0].id = 'clock-2'
        widget = self.layout.add('clock', 1, (96, 200))
        self.assertEqual(widget, Widget('clock-1', 'clock', 1, 'top left', 96, 200, 300, 140))
        self.assertEqual(self.layout.add('clock', 0, (0, 0)).id, 'clock-3')
        self.assertIs(self.layout.widgets[-2], widget)

    def test_a_kind_that_may_be_there_once_is_not_added_twice(self):
        with self.assertRaises(Problem) as caught:
            self.layout.add('controls', 0, (0, 0))
        self.assertIn('Quick controls', str(caught.exception))
        self.assertEqual(self.layout.addable('controls'), False)
        self.assertEqual(self.layout.addable('clock'), True)

    def test_an_unknown_kind_or_name_is_a_problem(self):
        for call in (lambda: self.layout.add('weather', 0, (0, 0)), lambda: self.layout.remove('clock-9'),
                     lambda: self.layout.get('clock-9')):
            with self.assertRaises(Problem):
                call()

    def test_setting_a_box_keeps_the_nearest_corner(self):
        widget = self.layout.get('clock-1')
        self.layout.set_box(widget, (96, 800, 304, 144), AREA)
        self.assertEqual((widget.anchor, widget.x, widget.y, widget.w, widget.h), ('bottom left', 96, 136, 304, 144))
        self.assertEqual(model.box_of(widget, AREA), (96, 800, 304, 144))


class Places(unittest.TestCase):
    def test_a_widget_is_measured_from_its_corner(self):
        def box(anchor):
            return model.box_of(Widget('a', 'clock', 0, anchor, 40, 60, 300, 140), AREA)

        self.assertEqual(box('top left'), (40, 60, 300, 140))
        self.assertEqual(box('top right'), (1580, 60, 300, 140))
        self.assertEqual(box('bottom left'), (40, 880, 300, 140))
        self.assertEqual(box('bottom right'), (1580, 880, 300, 140))

    def test_the_corner_is_the_one_the_middle_of_the_box_is_nearest_to(self):
        self.assertEqual(model.corner_of((100, 100, 300, 140), AREA), ('top left', 100, 100))
        self.assertEqual(model.corner_of((1580, 60, 300, 140), AREA), ('top right', 40, 60))
        self.assertEqual(model.corner_of((40, 880, 300, 140), AREA), ('bottom left', 40, 60))
        self.assertEqual(model.corner_of((1000, 600, 300, 140), AREA), ('bottom right', 620, 340))
        self.assertEqual(model.corner_of((810, 470, 300, 140), AREA), ('top left', 810, 470),
                         'dead centre counts as top left')

    def test_a_box_stays_on_the_screen_and_within_its_sizes(self):
        clock = catalog().kinds['clock']
        self.assertEqual(model.fit((101, 203, 300, 140), AREA, clock), (101, 203, 300, 140))
        self.assertEqual(model.fit((-50, -9, 300, 140), AREA, clock), (0, 0, 300, 140))
        self.assertEqual(model.fit((1900, 1070, 300, 140), AREA, clock), (1620, 940, 300, 140),
                         'flush with the far edges')
        self.assertEqual(model.fit((0, 0, 50, 20), AREA, clock), (0, 0, 200, 100), 'never smaller than the least size')
        self.assertEqual(model.fit((0, 0, 5000, 5000), AREA, clock), (0, 0, 1920, 1080), 'never larger than the screen')
        self.assertEqual(model.fit((10, 10, 300, 140), (160, 90), clock), (0, 0, 160, 90), 'a screen too small for it: the card scrolls')

    def test_a_new_widget_lands_in_the_middle_then_steps_aside(self):
        clock = catalog().kinds['clock']
        first = model.place(clock, AREA, [])
        self.assertEqual(first, (810, 470, 300, 140))
        second = model.place(clock, AREA, [first])
        self.assertEqual(second, (842, 502, 300, 140))
        self.assertEqual(model.place(clock, AREA, [first, second]), (874, 534, 300, 140))

    def test_what_a_press_on_a_box_means(self):
        box, kinds = (100, 100, 300, 200), catalog().kinds
        both, wide = kinds['clock'], kinds['controls']
        for (x, y), want in {(250, 200): 'move', (376, 124): 'remove', (102, 200): 'w', (398, 200): 'e', (250, 101): 'n', (250, 299): 's',
                             (104, 104): 'nw', (396, 296): 'se', (104, 296): 'sw', (120, 299): 'sw', (96, 200): 'w', (90, 200): None,
                             (410, 310): None}.items():
            self.assertEqual(model.zone(box, x, y, both), want, (x, y))
        self.assertEqual(model.zone(box, 336, 124, both), 'move', 'no gear on a widget without settings')
        self.assertEqual(model.zone(box, 336, 124, SETS), 'settings')
        self.assertEqual(model.zone(box, 250, 299, wide), 'move', 'this kind only gets wider')
        self.assertEqual(model.zone(box, 398, 296, wide), 'e')

    def test_the_box_on_top_gets_the_press(self):
        boxes, clock = [('under', (100, 100, 300, 200)), ('over', (300, 200, 300, 200))], catalog().kinds['clock']
        self.assertEqual(model.hit(boxes, 350, 250, lambda name: clock), ('over', 'move'))
        self.assertEqual(model.hit(boxes, 150, 150, lambda name: clock), ('under', 'move'))
        self.assertEqual(model.hit(boxes, 50, 50, lambda name: clock), (None, None))

    def test_a_moved_box_is_pulled_to_edges_the_middle_and_other_widgets(self):
        clock = catalog().kinds['clock']
        drag = model.Drag((600, 400, 300, 140), 'move', 700, 450)

        def to(left, top, *others):
            return drag.to(100 + left, 50 + top, AREA, clock, others)
        self.assertEqual(to(500, 333), ((500, 333, 300, 140), []), 'nothing near: exactly where the pointer has it')
        self.assertEqual(to(4, 333), ((0, 333, 300, 140), [(0, 0)]))
        self.assertEqual(to(20, 333), ((16, 333, 300, 140), [(0, 16)]))
        self.assertEqual(to(1920 - 300 - 13, 333)[0][0], 1920 - 300 - 16)
        self.assertEqual(to(805, 463), ((810, 470, 300, 140), [(0, 960.0), (1, 540.0)]))
        other = (1200, 300, 300, 280)
        self.assertEqual(to(1200 - 316 + 7, 305, other), ((884, 300, 300, 140), [(0, 1184), (1, 300)]), 'beside it, tops in line')
        self.assertEqual(to(1193, 590, other)[0], (1200, 596, 300, 140), 'under it, sides in line')
        self.assertEqual(to(5000, 5000)[0], (1620, 940, 300, 140), 'never off the screen')
        self.assertEqual(to(-900, -900)[0], (0, 0, 300, 140))

    def test_every_edge_and_corner_resizes_and_the_far_side_stays(self):
        kinds, start = catalog().kinds, (500, 400, 300, 200)
        for part, want in {'e': (500, 400, 350, 200), 'w': (550, 400, 250, 200), 's': (500, 400, 300, 230), 'n': (500, 430, 300, 170),
                           'se': (500, 400, 350, 230), 'nw': (550, 430, 250, 170), 'ne': (500, 430, 350, 170), 'sw': (550, 400, 250, 230)}.items():
            self.assertEqual(model.Drag(start, part, 0, 0).to(50, 30, AREA, kinds['clock'])[0], want, part)
        self.assertEqual(model.Drag(start, 'nw', 0, 0).to(900, 900, AREA, kinds['clock'])[0], (600, 500, 200, 100), 'least size')
        self.assertEqual(model.Drag(start, 'nw', 0, 0).to(-900, -900, AREA, kinds['clock'])[0], (0, 0, 800, 600), 'to the screen edge')
        self.assertEqual(model.Drag(start, 'se', 0, 0).to(5000, 5000, AREA, kinds['clock'])[0], (500, 400, 1420, 680))
        self.assertEqual(model.Drag((96, 96, 300, 420), 'e', 0, 0).to(100, 300, AREA, kinds['controls'])[0], (96, 96, 400, 420))
        other = (900, 100, 300, 100)
        self.assertEqual(model.Drag(start, 'e', 0, 0).to(80, 0, AREA, kinds['clock'], [other]), ((500, 400, 384, 200), [(0, 884)]))

    def test_no_text_is_smaller_than_the_systems(self):
        """However it is dragged: at the least size the text is as large as the system's, and that size follows the system."""
        data = {'version': 1, 'widgets': {'clock': {'size': [300, 140], 'min': [200, 100]}}}
        for text in (0.8, 1, 1.3, 2):
            kind = Catalog.from_data(data, 'x', text).kinds['clock']
            box, _ = model.stretch((0, 0, 900, 900), 'se', -5000, -5000, [], (1920, 1080), kind)
            self.assertGreaterEqual(model.scale(Widget('a', 'clock', 0, 'top left', *box), kind), text)
            self.assertGreaterEqual(kind.size, kind.min)

    def test_a_widget_from_before_is_made_readable(self):
        data = {'version': 1, 'widgets': {'clock': {'size': [300, 140], 'min': [200, 100]}}}
        layout = Layout('x', Catalog.from_data(data, 'x', 2), [Widget('a', 'clock', 0, 'top left', 0, 0, 90, 500)])
        layout.hold(layout.widgets[0])
        self.assertEqual((layout.widgets[0].w, layout.widgets[0].h), (400, 500))

    def test_more_crates_take_more_room(self):
        data = {'version': 1, 'widgets': {'keys': {'size': [40, 100], 'min': [30, 90], 'each': ['apps', 70, 4], 'settings': [
            {'key': 'apps', 'title': 'Programs', 'type': 'apps', 'default': []}]}}}
        layout = Layout('x', Catalog.from_data(data, 'x'), [])
        widget = layout.add('keys', 0, (0, 0))
        self.assertEqual((widget.w, widget.h), (320, 100))
        layout.set(widget, 'apps', list('abcdef'))
        self.assertEqual(widget.w, 450)
        layout.set(widget, 'apps', ['a'])
        self.assertEqual((widget.w, layout.kind(widget).min), (450, (100, 90)))

    def test_everything_in_a_widget_grows_with_its_smaller_side(self):
        clock = catalog({'version': 1, 'widgets': {'clock': {'size': [300, 140]}}}).kinds['clock']
        self.assertEqual(model.scale(Widget('a', 'clock', 0, 'top left', 0, 0, 600, 280), clock), 2)
        self.assertEqual(model.scale(Widget('a', 'clock', 0, 'top left', 0, 0, 900, 140), clock), 1)

    def test_settings_keep_only_what_was_changed(self):
        layout = Layout('x', Catalog({'clock': SETS}), [Widget('a', 'clock', 0, 'top left', 0, 0, 300, 140)])
        widget = layout.widgets[0]
        self.assertEqual(layout.settings_of(widget), {'hours': '24'})
        layout.set(widget, 'hours', '12')
        self.assertEqual((widget.settings, layout.settings_of(widget)), ({'hours': '12'}, {'hours': '12'}))
        layout.set(widget, 'hours', '24')
        self.assertEqual(widget.settings, {})

    def test_going_back_is_exact(self):
        layout = Layout('x', Catalog({'clock': SETS}), [Widget('a', 'clock', 0, 'top left', 1, 2, 300, 140)])
        before = layout.picture()
        layout.set(layout.widgets[0], 'hours', '12')
        layout.remove('a')
        layout.go_back(before)
        self.assertEqual(layout.picture(), before)

    def test_a_widget_goes_to_the_screen_it_knows(self):
        def seats(names, *widgets):
            return Layout('x', catalog(), [Widget(name, 'clock', number, 'top left', 0, 0, 300, 140, display)
                                           for name, number, display in widgets]).seat(names)
        tv, desk = ('a', 0, 'TV'), ('b', 1, 'Desk')
        self.assertEqual(seats(['TV', 'Desk'], tv, desk), {'a': 0, 'b': 1})
        self.assertEqual(seats(['Desk', 'TV'], tv, desk), {'a': 1, 'b': 0}, 'whatever order they come in')
        self.assertEqual(seats(['Desk'], tv, desk), {'b': 0}, 'its screen is off: it waits')
        self.assertEqual(seats(['New TV'], tv, desk), {'a': 0, 'b': 0}, 'none of them is there: better here than nowhere')
        self.assertEqual(seats(['TV', 'Desk'], ('c', 1, '')), {'c': 1})
        self.assertEqual(seats([], tv), {})

    def test_the_starting_desktop_wraps_on_a_low_screen(self):
        def start(height):
            layout = Layout.load('/nonexistent/x', catalog())
            layout.wrap(height)
            return [(widget.x, widget.y) for widget in layout.widgets]
        self.assertEqual(start(1080), [(40, 40), (40, 196)])
        self.assertEqual(start(600), [(40, 40), (356, 40)])


SETS = Kind('clock', 'Clock', '', (300, 140), (200, 100), 'both', True, settings=({'key': 'hours', 'title': 'Hours', 'type': 'choice', 'default': '24'},))


class Shipped(unittest.TestCase):
    """The catalog that ships and the eww windows it names."""
    FOLDER = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'eww')

    def test_every_kind_has_a_window_and_every_setting_a_type_edit_mode_knows(self):
        shipped, windows = Catalog.load(os.path.join(self.FOLDER, 'catalog.json')), read(os.path.join(self.FOLDER, 'eww.yuck'))
        for kind in shipped.kinds.values():
            self.assertIn(f'(defwindow {kind.name} [id]', windows)
            for one in kind.settings:
                self.assertIn(one['type'], ('switch', 'choice', 'text', 'place', 'zone', 'folder', 'apps', 'outputs'), kind.name)
                if one['type'] == 'choice':
                    self.assertIn(one['default'], [value for value, _words in one['options']], (kind.name, one['key']))


class Room(unittest.TestCase):
    """Text made larger makes widgets grow; they then make room for each other."""

    def layout(self, text, *boxes):
        catalog = Catalog.from_data({'version': 1, 'widgets': {'card': {'size': [200, 100], 'min': [200, 100]}}}, 'catalog.json', text)
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, 'widgets.json')
            with open(path, 'w') as file:
                json.dump({'version': 1, 'widgets': [dict(id=f'card-{n}', kind='card', screen=0, anchor=anchor, x=x, y=y, w=w, h=h)
                                                     for n, (anchor, x, y, w, h) in enumerate(boxes)]}, file)
            layout = Layout.load(path, catalog)
        layout.make_room({widget.id: 0 for widget in layout.widgets}, [(1920, 1080)])
        return layout, [model.box_of(widget, (1920, 1080)) for widget in layout.widgets]

    def apart(self, boxes):
        return not any(model._overlap(one, other) for n, one in enumerate(boxes) for other in boxes[:n])

    def test_a_column_that_grows_stays_free_of_itself(self):
        column = [('top right', 28, 36 + n * 116, 200, 100) for n in range(4)]
        self.assertEqual(self.layout(1, *column)[1], [(1692, 36 + n * 116, 200, 100) for n in range(4)], 'nothing grew, nothing moved')
        _layout, boxes = self.layout(1.5, *column)
        self.assertEqual({box[2:] for box in boxes}, {(300, 150)})
        self.assertTrue(self.apart(boxes), boxes)
        self.assertEqual([box[1] for box in boxes], [36, 202, 368, 534])

    def test_a_full_screen_of_widgets_finds_places(self):
        _layout, boxes = self.layout(2, *(('top left', 16 + n % 4 * 216, 16 + n // 4 * 116, 200, 100) for n in range(12)))
        self.assertTrue(self.apart(boxes), boxes)
        self.assertTrue(all(box == model.fit(box, (1920, 1080)) for box in boxes))

    def test_when_there_is_no_room_for_all_they_get_smaller_and_none_leaves_the_screen(self):
        for text in (2.5, 3, 4, 8):
            for many in (1, 5, 12, 40):
                layout, boxes = self.layout(text, *(('top left', 16 + n % 8 * 216, 16 + n // 8 * 116, 200, 100) for n in range(many)))
                self.assertTrue(self.apart(boxes), (text, many, boxes))
                self.assertTrue(all(box == model.fit(box, (1920, 1080)) for box in boxes), (text, many, boxes))
                for widget in layout.widgets:
                    self.assertGreaterEqual(model.scale(widget, layout.kind(widget)), text, 'the text is never smaller')

    def test_one_larger_than_the_screen_is_as_large_as_the_screen(self):
        _layout, boxes = self.layout(12, ('bottom right', 28, 36, 200, 100))
        self.assertEqual(boxes, [(0, 0, 1920, 1080)])

    def test_an_arrangement_made_at_this_text_size_is_kept_as_it_is(self):
        layout, boxes = self.layout(4, *(('top left', 16 + n % 8 * 216, 16 + n // 8 * 116, 200, 100) for n in range(12)))
        with tempfile.TemporaryDirectory() as folder:
            layout.path = os.path.join(folder, 'widgets.json')
            layout.save()
            again = Layout.load(layout.path, layout.catalog)
            again.make_room({widget.id: 0 for widget in again.widgets}, [(1920, 1080)])
        self.assertEqual([model.box_of(widget, (1920, 1080)) for widget in again.widgets], boxes)

    def test_what_was_put_on_another_on_purpose_stays_there(self):
        _layout, boxes = self.layout(1.5, ('top left', 100, 100, 200, 100), ('top left', 150, 150, 200, 100))
        self.assertEqual([box[:2] for box in boxes], [(100, 100), (150, 150)])


if __name__ == '__main__':
    unittest.main()
