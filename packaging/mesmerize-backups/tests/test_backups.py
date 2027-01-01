"""Tests for mesmerize-backups. Run: python3 -I -m unittest discover -s packaging/mesmerize-backups/tests

They use a throwaway config, state folder, source folder and bup repository under /tmp
(a separate mount in the sandbox), never the owner's plans or backups.
"""
import importlib.machinery
import importlib.util
import json
import os
import shutil
import subprocess
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PROG = os.path.join(HERE, "..", "mesmerize-backups")
BUP_PLANS = os.environ.get("BUP_PLANS_BIN", "/home/gamer/.local/bin/bup-plans")


def _load_module():
    loader = importlib.machinery.SourceFileLoader("mb", PROG)
    spec = importlib.util.spec_from_loader("mb", loader)
    mod = importlib.util.module_from_spec(spec)
    loader.exec_module(mod)
    return mod


class Fixture(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="mb-test.", dir="/tmp")
        self.conf = os.path.join(self.root, "conf")
        self.state = os.path.join(self.root, "state")
        self.src = os.path.join(self.root, "src folder")      # a name with a space
        self.repo = os.path.join(self.root, "repo")            # on the test mount (/tmp)
        os.makedirs(self.conf)
        os.makedirs(os.path.join(self.src, "sub"))
        with open(os.path.join(self.src, "note one.txt"), "w") as f:
            f.write("hello\n")
        with open(os.path.join(self.src, "sub", "data.json"), "w") as f:
            f.write('{"a": 1}\n')
        self._write_plan("t", self.repo, [self.src])
        self.env = dict(os.environ, BUP_PLANS_CONF=self.conf, BUP_PLANS_STATE=self.state,
                        BUP_PLANS_BIN=BUP_PLANS)
        self.mb = _load_module()
        self._saved_env = {k: os.environ.get(k) for k in ("BUP_PLANS_CONF", "BUP_PLANS_STATE", "BUP_PLANS_BIN")}
        os.environ.update({"BUP_PLANS_CONF": self.conf, "BUP_PLANS_STATE": self.state,
                           "BUP_PLANS_BIN": BUP_PLANS})
        self.mb.CONF_DIR, self.mb.STATE_DIR, self.mb.BUP_PLANS_BIN = self.conf, self.state, BUP_PLANS

    def tearDown(self):
        for k, v in self._saved_env.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
        shutil.rmtree(self.root, ignore_errors=True)

    def _write_plan(self, name, dest, paths, hours=12):
        with open(os.path.join(self.conf, name + ".conf"), "w") as f:
            f.write(f'DEST={dest}\n')
            f.write("PATHS=(" + " ".join('"%s"' % p for p in paths) + ")\n")
            f.write(f"BRANCH=kup\nHOURS={hours}\nCHECK=0\n")

    def cli(self, *args):
        return subprocess.run(["python3", "-I", PROG, *args], env=self.env,
                              capture_output=True, text=True)


class ParsingAndStatus(Fixture):
    def test_plan_file_is_read_without_running_it(self):
        plans = self.mb.load_plans(self.conf)
        self.assertEqual(len(plans), 1)
        p = plans[0]
        self.assertEqual(p["name"], "t")
        self.assertEqual(p["dest"], self.repo)
        self.assertEqual(p["paths"], [self.src])         # the space survives
        self.assertEqual(p["hours"], 12)
        self.assertEqual(p["branch"], "kup")

    def test_never_ran_before_the_first_save(self):
        rows = self.mb.status()
        self.assertEqual(rows[0]["status"], "Never ran")
        self.assertIsNone(rows[0]["last_save"])

    def test_missing_drive_is_shown_not_hidden(self):
        self._write_plan("t", "/nonexistent-drive/repo", [self.src])
        rows = self.mb.status()
        self.assertEqual(rows[0]["status"], "Drive not connected")

    def test_failed_result_is_shown_with_reason(self):
        os.makedirs(self.state)
        with open(os.path.join(self.state, "t.result"), "w") as f:
            f.write("FAILED 2026-12-31 10:00:00\n")
        rows = self.mb.status()
        self.assertTrue(rows[0]["status"].startswith("Failed: FAILED"), rows[0]["status"])


class RunListRestore(Fixture):
    def test_run_makes_a_save_and_status_matches_the_repository(self):
        r = self.cli("run", "t")
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        rows = json.loads(self.cli("status", "--json").stdout)
        self.assertEqual(rows[0]["status"], "Backed up just now")
        git_time = subprocess.run(["git", "log", "-1", "--format=%ct", "refs/heads/kup"],
                                  env=dict(os.environ, GIT_DIR=self.repo),
                                  capture_output=True, text=True).stdout.strip()
        self.assertEqual(rows[0]["last_save_epoch"], int(git_time))

    def test_list_shows_the_saved_files(self):
        self.assertEqual(self.cli("run", "t").returncode, 0)
        r = self.cli("list", "t", "--json")
        self.assertEqual(r.returncode, 0, r.stderr)
        names = json.loads(r.stdout)
        self.assertIn("note one.txt", names)
        self.assertIn("sub", names)

    def test_restore_gives_identical_files_with_spaces(self):
        self.assertEqual(self.cli("run", "t").returncode, 0)
        dest = os.path.join(self.root, "restored", "copy")
        r = self.cli("restore", "t", self.src, dest)
        self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
        d = subprocess.run(["diff", "-r", self.src, dest], capture_output=True, text=True)
        self.assertEqual(d.returncode, 0, d.stdout)

    def test_restore_refuses_an_existing_folder(self):
        self.assertEqual(self.cli("run", "t").returncode, 0)
        r = self.cli("restore", "t", self.src, self.src)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("already exists", r.stderr)

    def test_restore_refuses_a_path_outside_the_plan(self):
        self.assertEqual(self.cli("run", "t").returncode, 0)
        r = self.cli("restore", "t", "/etc/passwd", os.path.join(self.root, "x"))
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("not inside", r.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.root, "x")))

    def test_restore_with_drive_missing_writes_nothing(self):
        self._write_plan("t", "/nonexistent-drive/repo", [self.src])
        dest = os.path.join(self.root, "never")
        r = self.cli("restore", "t", self.src, dest)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("drive not connected", r.stderr)
        self.assertFalse(os.path.exists(dest))

    def test_due_plan_shows_due_now_after_hours_are_counted(self):
        os.makedirs(self.state, exist_ok=True)
        with open(os.path.join(self.state, "t.usage"), "w") as f:
            f.write(f"{int(time.time())} {13 * 3600}\n")
        rows = self.mb.status()
        self.assertEqual(rows[0]["next_run"], "due now (next timer tick)")


if __name__ == "__main__":
    unittest.main()
