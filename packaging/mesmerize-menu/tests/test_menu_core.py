# SPDX-License-Identifier: GPL-3.0-only
# Tests of the menu's pure logic (no display). Run: python3 -m unittest discover -s packaging/mesmerize-menu/tests -v
# Written with AI assistance (Claude).
import json, os, subprocess, sys, tempfile, time, unittest, unittest.mock
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import menu_core as core  # noqa: E402


def desktop(path, **keys):
    lines = ["[Desktop Entry]"] + [f"{k}={v}" for k, v in keys.items()]
    path.write_text("\n".join(lines) + "\n")


class EntriesTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.d = Path(self.tmp.name)
        desktop(self.d / "com.system76.CosmicSettings.desktop", Type="Application", Name="Mesmerize Settings",
                Exec="cosmic-settings", OnlyShowIn="COSMIC", Icon="preferences-system")
        desktop(self.d / "zed.desktop", Type="Application", Name="Zed", Exec="zed %U", Icon="zed")
        desktop(self.d / "alpha.desktop", Type="Application", Name="Alpha", Exec="alpha")
        desktop(self.d / "hidden.desktop", Type="Application", Name="Hidden one", Exec="x", NoDisplay="true")
        desktop(self.d / "sub.desktop", Type="Application", Name="Sub page", Exec="x", OnlyShowIn="COSMIC")
        desktop(self.d / "gone.desktop", Type="Application", Name="Gone", Exec="x", TryExec="no-such-program-xyz")
        desktop(self.d / "link.desktop", Type="Link", Name="A link", Exec="x")

    def tearDown(self):
        self.tmp.cleanup()

    def test_settings_first_then_by_name_and_filters(self):
        names = [r["name"] for r in core.read_entries([self.d])]
        self.assertEqual(names, ["Mesmerize Settings", "Alpha", "Zed"])

    def test_user_file_overrides_system_file(self):
        sysd, userd = self.d / "sys", self.d / "user"
        sysd.mkdir()
        userd.mkdir()
        desktop(sysd / "alpha.desktop", Type="Application", Name="Alpha", Exec="alpha")
        desktop(userd / "alpha.desktop", Type="Application", Name="Alpha", Exec="alpha", NoDisplay="true")
        self.assertEqual([r["name"] for r in core.read_entries([sysd, userd])], [])

    def test_exec_field_codes_dropped(self):
        self.assertEqual(core.clean_exec("zed %U --new '%f x'"), ["zed", "--new", "%f x"])
        self.assertEqual(core.clean_exec("zed %U"), ["zed"])

    def test_filter(self):
        rows = core.read_entries([self.d])
        self.assertEqual([r["name"] for r in core.filter_entries(rows, "  ZED ")], ["Zed"])
        self.assertEqual(len(core.filter_entries(rows, "")), len(rows))


class SettingsTest(unittest.TestCase):
    def test_defaults_when_missing(self):
        with tempfile.TemporaryDirectory() as t:
            self.assertEqual(core.load_settings(Path(t) / "none.json"), core.DEFAULTS)

    def test_round_trip_and_clamp(self):
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "menu.json"
            saved = core.save_settings(p, {"icon_size": 9999, "width": 1200, "height": 10})
            self.assertEqual(saved, {"icon_size": 160, "width": 1200, "height": 400})
            self.assertEqual(core.load_settings(p), saved)

    def test_bad_file_gives_defaults(self):
        with tempfile.TemporaryDirectory() as t:
            p = Path(t) / "menu.json"
            p.write_text("{not json")
            self.assertEqual(core.load_settings(p), core.DEFAULTS)
            p.write_text(json.dumps({"icon_size": "huge"}))
            self.assertEqual(core.load_settings(p), core.DEFAULTS)


class DragTest(unittest.TestCase):
    def test_edges_and_corners(self):
        at = lambda x, y: core.edge_at(x, y, 1000, 700)
        self.assertEqual([at(2, 350), at(998, 350), at(500, 2), at(500, 698)], [(-1, 0), (1, 0), (0, -1), (0, 1)])
        self.assertEqual([at(3, 20), at(980, 3), at(5, 690), at(995, 695)], [(-1, -1), (1, -1), (-1, 1), (1, 1)])
        self.assertEqual([at(500, 350), at(20, 20), at(-9, 350), at(500, 709)], [(0, 0)] * 4)
        self.assertEqual([at(-5, 350), at(1005, 705)], [(-1, 0), (1, 1)])  # a little outside counts too

    def test_length_follows_the_pointer_on_both_sides(self):
        # a 1000 wide window on a 1920 wide screen, taken 4 inside its border; the pointer then goes 50 outwards
        self.assertEqual(core.drag_length(1456 + 50, 1920, 4), 1100)
        self.assertEqual(core.drag_length(464 - 50, 1920, 4), 1100)
        self.assertEqual(core.drag_length(1456 - 50, 1920, 4), 900)

    def test_never_larger_than_the_screen(self):
        self.assertEqual(core.fit({"width": 5000, "height": 700}, (2743, 1543)), (2743, 700))


class ThemeTest(unittest.TestCase):
    def test_dark_theme_colours_read(self):
        with tempfile.TemporaryDirectory() as t:
            root = Path(t)
            (root / "com.system76.CosmicTheme.Mode/v1").mkdir(parents=True)
            (root / "com.system76.CosmicTheme.Mode/v1/is_dark").write_text("true")
            dark = root / "com.system76.CosmicTheme.Dark/v2"
            dark.mkdir(parents=True)
            (dark / "background").write_text('(\n    base: "#2A2826FF",\n    component: (\n        hover: "#53514FFF",\n    ),\n    on: "#FFFFFFFF",\n)')
            (dark / "accent").write_text('(\n    base: "#D2B297FF",\n)')
            c = core.theme_colours(root)
            self.assertEqual((c["base"], c["on"], c["accent"], c["hover"]), ("#2A2826", "#FFFFFF", "#D2B297", "#53514F"))

    def test_missing_theme_falls_back(self):
        with tempfile.TemporaryDirectory() as t:
            c = core.theme_colours(Path(t))
            self.assertEqual(c["base"], "#2A2826")


class PidTest(unittest.TestCase):
    def test_stale_or_foreign_pid_is_not_stopped(self):
        with tempfile.TemporaryDirectory() as t:
            pf = Path(t) / "pid"
            # a process that is not our menu: a sleep started here
            sleeper = subprocess.Popen(["sleep", "30"])
            try:
                pf.write_text(str(sleeper.pid))
                self.assertFalse(core.stop_open_menu(pf, os.getpid()))
                self.assertIsNone(sleeper.poll())  # still running: nothing was stopped
                self.assertFalse(pf.exists())  # the stale number is removed
            finally:
                sleeper.kill()
                sleeper.wait()

    def test_own_pid_is_not_stopped(self):
        with tempfile.TemporaryDirectory() as t:
            pf = Path(t) / "pid"
            pf.write_text(str(os.getpid()))
            self.assertFalse(core.stop_open_menu(pf, os.getpid()))

    def test_our_menu_is_stopped(self):
        with tempfile.TemporaryDirectory() as t:
            pf = Path(t) / "pid"
            script = Path(t) / "mesmerize-menu"
            script.write_text("import time\ntime.sleep(30)\n")
            p = subprocess.Popen([sys.executable, str(script)])
            try:
                pf.write_text(str(p.pid))
                for _ in range(200):  # the new process shows our name only once it has started the script
                    if core.pid_is_our_menu(p.pid):
                        break
                    time.sleep(0.01)
                self.assertTrue(core.stop_open_menu(pf, os.getpid()))
                p.wait(timeout=10)
                self.assertEqual(p.returncode, -15)
            finally:
                if p.poll() is None:
                    p.kill()


class BoxTest(unittest.TestCase):
    ROW = {"id": "brave-browser", "exec": "brave --new-window %U", "path": "/x/brave-browser.desktop"}

    def test_the_boxed_app_is_the_one_with_the_same_command(self):
        apps = [{"name": "a", "command": ["brave"]}, {"name": "b", "command": ["brave", "--new-window"]}]
        self.assertEqual(core.boxed_app(self.ROW, apps)["name"], "b")
        self.assertIsNone(core.boxed_app(self.ROW, apps[:1]))
        self.assertIsNone(core.boxed_app(self.ROW, []))

    def test_only_with_crate_and_not_for_crate_itself(self):
        with tempfile.TemporaryDirectory() as t, unittest.mock.patch.dict(os.environ, PATH=t):
            self.assertFalse(core.can_box(self.ROW))
            self.assertEqual(core.crate_apps(), [])
            tool = Path(t) / "crate-app"
            tool.write_text("#!/bin/sh\n")
            tool.chmod(0o755)
            self.assertTrue(core.can_box(self.ROW))
            self.assertFalse(core.can_box({"id": core.CRATE_YARD}))


class ProgramEnvTest(unittest.TestCase):
    def test_programs_do_not_get_the_menus_libraries(self):
        env = {"HOME": "/h", "LD_PRELOAD": "/usr/lib/libgtk4-layer-shell.so", "MZ_MENU_PRELOADED": "1"}
        self.assertEqual(core.program_env(env), {"HOME": "/h"})
        self.assertIn("LD_PRELOAD", env)


if __name__ == "__main__":
    unittest.main()
