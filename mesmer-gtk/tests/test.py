#!/usr/bin/python3
"""The scan on a small made-up system, the D-Bus clean-up and Flatpak parts on a made-up home, and the launcher. Nothing real is touched."""
import contextlib, importlib.machinery, importlib.util, io, json, os, pathlib, shutil, subprocess, tempfile, textwrap, unittest

HERE = pathlib.Path(__file__).resolve().parent.parent
TMP = pathlib.Path(tempfile.mkdtemp(prefix="mesmer-gtk-"))
ROOT, HOME = TMP / "root", TMP / "home"


def tool():
    os.environ.update(MESMER_GTK_ROOT=str(ROOT), XDG_CONFIG_HOME=str(HOME / "config"), XDG_DATA_HOME=str(HOME / "data"),
                      XDG_RUNTIME_DIR=str(HOME / "run"), DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent",
                      PATH=f"{HOME / 'bin'}:/usr/bin")
    loader = importlib.machinery.SourceFileLoader("mesmer_gtk", str(HERE / "system/mesmer-gtk"))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader("mesmer_gtk", loader))
    loader.exec_module(module)
    return module


def put(path, text, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(textwrap.dedent(text))
    path.chmod(mode)


def entry(name, exec_):
    put(ROOT / f"usr/share/applications/{name}.desktop", f"[Desktop Entry]\nName={name}\nExec={exec_}\n\n[Desktop Action x]\nExec=other\n")


def compile_(out, libs, code="int main(void){return 0;}"):
    out.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cc", "-x", "c", "-", "-o", out, f"-L{ROOT}/usr/lib", *libs, "-Wl,--no-as-needed", "-Wl,--unresolved-symbols=ignore-all"],
                   input=code.encode(), check=True)


class Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        lib = ROOT / "usr/lib"
        lib.mkdir(parents=True)
        for name, real in (("gtk-4", "libgtk-4.so.1"), ("gtk-x11-2.0", "libgtk-x11-2.0.so.0"), ("inner", "libinner.so.0")):
            subprocess.run(["cc", "-shared", "-x", "c", "/dev/null", "-o", lib / real, f"-Wl,-soname,{real}",
                            *(["-Wl,--no-as-needed", f"-L{lib}", "-lgtk-4"] if name == "inner" else [])], check=True)
            (lib / f"lib{name}.so").symlink_to(real)
        no = "-Wl,--no-as-needed"
        compile_(ROOT / "usr/bin/linked", [no, "-lgtk-4"])
        compile_(ROOT / "usr/bin/indirect", [no, "-linner"])
        compile_(ROOT / "usr/bin/mentions", [], 'const char *s = "libgtk-3.so.0"; int main(void){return !s;}')
        compile_(ROOT / "usr/bin/two", [no, "-lgtk-x11-2.0"])
        compile_(ROOT / "usr/bin/skipped", [no, "-lgtk-4"])
        compile_(ROOT / "usr/bin/hidden", [no, "-lgtk-4"])
        put(ROOT / "usr/bin/script", "#!/usr/bin/python3\nimport gi\ngi.require_version('Gtk', '4.0')\n")
        put(ROOT / "usr/bin/starter", "#!/bin/sh\np=/usr\nexec ${p}/share/starter/main.py \"$@\"\n")
        put(ROOT / "usr/share/starter/main.py", "#!/usr/bin/python3\nfrom gi.repository import Gtk\n")
        put(ROOT / "usr/bin/plain", "#!/bin/sh\necho Gtk\n")
        for name, exec_ in dict(linked="/usr/bin/linked %U", two="two", indirect="indirect", mentions="mentions", skipped="skipped",
                                script="env A=1 script", starter="starter", plain="plain", gone="gone").items():
            entry(name, exec_)
        put(ROOT / "usr/share/mesmer-gtk/skip", "# no\nskipped\n")
        for name in ("indirect", "plain"):  # one of ours and one that is not
            with (ROOT / f"usr/share/applications/{name}.desktop").open("a") as f:
                f.write("DBusActivatable=true\n")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(TMP)

    def setUp(self):
        shutil.rmtree(HOME, ignore_errors=True)
        (HOME / "run").mkdir(parents=True)
        (HOME / "bin").mkdir()

    def test_scan(self):
        t = tool()
        t.scan()
        t.scan()  # again over itself
        state = ROOT / "var/lib/mesmer-gtk"
        self.assertEqual(sorted(p.name for p in (state / "bin").iterdir()), ["indirect", "linked", "script", "starter", "two"])
        self.assertEqual((state / "gtk2").read_text(), "two\n")
        self.assertFalse((state / "services").exists())
        self.assertEqual(sorted(p.name for p in (state / "share/applications").iterdir()), ["indirect.desktop", "linked.desktop"])
        text = (state / "share/applications/indirect.desktop").read_text()
        self.assertNotIn("DBusActivatable", text)
        self.assertIn("\nExec=indirect\n", text)
        self.assertIn("\nExec=/var/lib/mesmer-gtk/bin/linked %U\n", (state / "share/applications/linked.desktop").read_text())
        self.assertEqual(sorted(p.name for p in state.parent.iterdir()), ["mesmer-gtk"])

    def test_no_dbus_services_of_our_own(self):
        """Those that 0.1.0 put there go; a second file for a name is an error in the journal at every login."""
        t = tool()
        t.scan()
        folder = HOME / "run/dbus-1/services"
        t.session()
        self.assertFalse(folder.exists())
        put(folder / "mine.service", "someone else's\n")
        put(folder / "a.Linked.service", "ours\n")
        put(folder / ".mesmer-gtk", "a.Linked.service\n")
        t.session()
        self.assertEqual([p.name for p in folder.iterdir()], ["mine.service"])

    def test_flatpaks(self):
        t = tool()
        put(HOME / "bin/flatpak", """\
            #!/bin/sh
            printf 'org.a.One\\torg.gnome.Platform/x86_64/51\\norg.a.Own\\torg.gnome.Platform/x86_64/51\\norg.k.App\\torg.kde.Platform/x86_64/6\\n'
            """, 0o755)
        over = HOME / "data/flatpak/overrides"
        one = "[Context]\nfilesystems=~/Games;\n\n[Environment]\nA=b=c\n\n"
        own = "[Environment]\nLD_PRELOAD=/x.so\n\n"
        put(over / "org.a.One", one)
        put(over / "org.a.Own", own)
        t.session()
        t.session()
        text = (over / "org.a.One").read_text()
        self.assertIn("filesystems=~/Games;/opt/mesmer-gtk:ro;\n", text)
        self.assertIn("LD_PRELOAD=/opt/mesmer-gtk/libgtk-nocsd.so:/opt/mesmer-gtk/libmesmer-gtk.so\n", text)
        self.assertIn("A=b=c\n", text)
        self.assertEqual((over / "org.a.Own").read_text(), own)
        self.assertFalse((over / "org.k.App").exists())
        t.switch(False, ["org.a.One"])
        self.assertEqual((over / "org.a.One").read_text(), one)
        t.switch(True, ["org.a.One"])
        t.switch(False, [])
        self.assertEqual((over / "org.a.One").read_text(), one)
        (over / "org.a.One").unlink()
        t.switch(True, [])
        self.assertTrue((over / "org.a.One").exists())
        t.switch(False, [])
        self.assertFalse((over / "org.a.One").exists())

    def test_browsers(self):
        t = tool()
        brave, chrome, electron, fox = (ROOT / p for p in ("opt/brave-bin", "opt/google/chrome", "usr/lib/electron", "usr/lib/firefox"))
        for folder in (brave, chrome, electron):
            put(folder / "icudtl.dat", "")
        put(fox / "browser/omni.ja", "")
        put(fox / "browser/defaults/preferences/vendor.js", "theirs")
        put(chrome / "initial_preferences", "someone else's")
        (ROOT / "usr/lib64").symlink_to("lib")
        ours = [brave / "initial_preferences", fox / "browser/defaults/preferences/mesmerize.js"]
        t.scan()
        # 0.1.3 wrote one file down twice
        with (ROOT / "var/lib/mesmer-gtk/browsers").open("a") as f:
            f.write(f"{ROOT}/usr/lib64/firefox/browser/defaults/preferences/mesmerize.js\n")
        t.scan()
        self.assertIs(json.loads(ours[0].read_text())["browser"]["custom_chrome_frame"], False)
        self.assertIn('pref("browser.tabs.inTitlebar", 0);', ours[1].read_text())
        self.assertEqual((chrome / "initial_preferences").read_text(), "someone else's")
        self.assertFalse((electron / "initial_preferences").exists())
        self.assertEqual((ROOT / "var/lib/mesmer-gtk/browsers").read_text(), "".join(f"{p}\n" for p in ours))
        put(ROOT / "etc/mesmer-gtk/skip", "firefox\n")
        t.scan()
        self.assertEqual([p.name for p in ours[1].parent.iterdir()], ["vendor.js"])
        (ROOT / "etc/mesmer-gtk/skip").unlink()
        t.scan()
        self.assertTrue(ours[1].exists())
        # both uninstalled: the package manager takes its own files only
        for path in (brave / "icudtl.dat", fox / "browser/omni.ja", fox / "browser/defaults/preferences/vendor.js"):
            path.unlink()
        t.scan()
        self.assertFalse(brave.exists() or fox.exists())
        self.assertTrue((ROOT / "usr/lib").exists())
        shutil.rmtree(chrome.parent)
        (ROOT / "usr/lib64").unlink()

    def test_gtk2_colours(self):
        t, out = tool(), io.StringIO()
        with contextlib.redirect_stdout(out):
            t.gtk2()  # no colours there: nothing is changed
        self.assertEqual(out.getvalue(), "")
        put(HOME / "config/cosmic/com.system76.CosmicTheme.Mode/v1/is_dark", "true")
        put(HOME / "config/gtk-4.0/cosmic/dark.css", "".join(f"@define-color {n}_color rgba(1, 2, 255, 0.50);\n" for n in (
            "window_bg", "window_fg", "view_bg", "view_fg", "accent_bg", "accent_fg", "card_bg")))
        with contextlib.redirect_stdout(out):
            t.gtk2()
        self.assertTrue(out.getvalue().endswith(f"/.gtkrc-2.0:{HOME}/run/mesmer-gtk2.rc\n"))
        self.assertIn('bg[NORMAL] = "#0102ff"', (HOME / "run/mesmer-gtk2.rc").read_text())

    def test_launcher(self):
        (HOME / "bin/env").symlink_to(HERE / "system/launch")  # starts /usr/bin/env, which prints what it got
        lib = pathlib.Path("/usr/lib/mesmer-gtk/libgtk-nocsd.so")

        def run(**extra):
            env = {"HOME": str(HOME), "XDG_CURRENT_DESKTOP": "COSMIC", "PATH": "/usr/bin", **extra}
            return subprocess.run([HOME / "bin/env"], env=env, capture_output=True, text=True).stdout
        if lib.exists():
            self.assertIn("LD_PRELOAD=/usr/lib/mesmer-gtk/libgtk-nocsd.so:", run())
        self.assertNotIn("LD_PRELOAD", run(XDG_CURRENT_DESKTOP="KDE"))
        put(HOME / ".config/mesmer-gtk/skip", "env\n")
        self.assertNotIn("LD_PRELOAD", run())
        put(HOME / ".config/mesmer-gtk/skip", "")
        put(HOME / ".config/mesmer-gtk/off", "")
        self.assertNotIn("LD_PRELOAD", run())


if __name__ == "__main__":
    unittest.main()
