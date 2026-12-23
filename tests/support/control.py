#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Control comparison for the recovery work: run one cosmic-session binary in
the same private world as tests/recovery_session.rs (private bus without
activation, stand-in compositor and components) and measure only what can be
seen from outside, so that an unmodified upstream build and the Mesmerize
build are judged the same way. Default timings, no policy file.

    control.py SESSION_BINARY FAKE_BINARY LABEL

The session binary must be built with --no-default-features (no systemd).
Prints one JSON object.
"""
import json, os, shutil, signal, subprocess, sys, tempfile, time

COMPONENTS = ["cosmic-settings-daemon", "cosmic-notifications", "cosmic-panel", "cosmic-app-library",
              "cosmic-launcher", "cosmic-workspaces", "cosmic-osd", "cosmic-osk", "cosmic-bg",
              "cosmic-greeter", "cosmic-files-applet", "cosmic-idle"]
BUS_CONF = """<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig><type>session</type><listen>unix:dir={run}</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/>
<allow own="*"/></policy></busconfig>"""


class World:
    def __init__(self, session, fake):
        self.dir = tempfile.mkdtemp(prefix="mz-recovery-control-")
        for sub in ("bin", "behave", "state", "home", "run"):
            os.mkdir(os.path.join(self.dir, sub))
        for name in COMPONENTS + ["fake-comp"]:
            os.symlink(fake, os.path.join(self.dir, "bin", name))
        conf = os.path.join(self.dir, "bus.conf")
        # Short and apart from TMPDIR: a socket path may be at most 107 bytes.
        self.bus_dir = tempfile.mkdtemp(prefix="mzr-", dir="/tmp")
        open(conf, "w").write(BUS_CONF.format(run=self.bus_dir))
        self.bus = subprocess.Popen(["dbus-daemon", f"--config-file={conf}", "--nofork", "--print-address=1"],
                                    stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        address = self.bus.stdout.readline().strip()
        env = {"PATH": os.path.join(self.dir, "bin"), "HOME": os.path.join(self.dir, "home"),
               "XDG_STATE_HOME": os.path.join(self.dir, "state"), "XDG_RUNTIME_DIR": os.path.join(self.dir, "run"),
               "DBUS_SESSION_BUS_ADDRESS": address, "FAULT_DIR": self.dir, "NO_COLOR": "1"}
        self.session_binary, self.env = session, env

    def launch(self):
        self.log = open(os.path.join(self.dir, "session.log"), "w")
        self.session = subprocess.Popen([self.session_binary, "fake-comp"], env=self.env, stdin=subprocess.DEVNULL,
                                        stdout=self.log, stderr=self.log)

    def behave(self, name, text):
        open(os.path.join(self.dir, "behave", name), "w").write(text)

    def starts(self, name):
        try:
            lines = open(os.path.join(self.dir, "starts.log")).read().splitlines()
        except FileNotFoundError:
            return []
        return [int(line.split()[1]) for line in lines if line.split()[:1] == [name]]

    def wait(self, done, timeout):
        begin = time.monotonic()
        while time.monotonic() - begin < timeout:
            if done():
                return round((time.monotonic() - begin) * 1000)
            time.sleep(0.005)
        return None

    def close(self):
        self.session.send_signal(signal.SIGTERM)
        try:
            self.session.wait(15)
        except subprocess.TimeoutExpired:
            self.session.kill()
            self.session.wait()
        self.bus.kill()
        self.bus.wait()
        shutil.rmtree(self.bus_dir, ignore_errors=True)
        shutil.rmtree(self.dir, ignore_errors=True)


def up(world):
    assert world.wait(lambda: all(len(world.starts(c)) >= 1 for c in COMPONENTS), 15) is not None, "start"
    time.sleep(1.0)


def main():
    session, fake, label = sys.argv[1:4]
    result = {"label": label}

    # 1. One component is killed (SIGKILL): how long until a new one runs?
    w = World(session, fake); w.launch(); up(w)
    os.kill(w.starts("cosmic-osd")[0], signal.SIGKILL)
    result["sigkill_restart_ms"] = w.wait(lambda: len(w.starts("cosmic-osd")) == 2, 10)
    w.close()

    # 2. A component leaves with exit status 0 by itself: is it started again within 10 s?
    w = World(session, fake); w.behave("cosmic-launcher", "exit 0 after 1500"); w.launch(); up(w)
    os.remove(os.path.join(w.dir, "behave", "cosmic-launcher"))
    result["clean_exit_restart_ms"] = w.wait(lambda: len(w.starts("cosmic-launcher")) == 2, 10)
    w.close()

    # 3. A component that fails at every start: how often is it started in 90 s?
    w = World(session, fake); w.behave("cosmic-workspaces", "exit 1"); w.launch()
    marks = {}
    begin = time.monotonic()
    for mark in (10, 30, 90):
        time.sleep(max(0, begin + mark - time.monotonic()))
        marks[f"{mark}s"] = len(w.starts("cosmic-workspaces"))
    result["crash_loop_starts"] = marks
    result["crash_loop_others_started_once"] = all(len(w.starts(c)) == 1 for c in COMPONENTS if c != "cosmic-workspaces")
    w.close()

    # 4. The compositor is killed: how many compositors are started, and are the components back?
    w = World(session, fake); w.launch(); up(w)
    os.kill(w.starts("fake-comp")[0], signal.SIGKILL)
    result["compositor_components_back_ms"] = w.wait(lambda: all(len(w.starts(c)) >= 2 for c in COMPONENTS), 20)
    time.sleep(3)
    result["compositor_starts_after_one_crash"] = len(w.starts("fake-comp"))
    result["component_starts_after_compositor_crash"] = sorted({len(w.starts(c)) for c in COMPONENTS})
    w.close()

    # 5. Session end (SIGTERM) with one component that ignores SIGTERM: time to end, survivors.
    w = World(session, fake); w.behave("cosmic-osk", "ignore-term"); w.launch(); up(w)
    pids = [w.starts(c)[-1] for c in COMPONENTS]
    begin = time.monotonic()
    w.session.send_signal(signal.SIGTERM)
    w.session.wait(20)
    result["session_end_ms"] = round((time.monotonic() - begin) * 1000)
    time.sleep(0.3)
    def running(pid):
        try:
            return ") Z " not in open(f"/proc/{pid}/stat").read()
        except OSError:
            return False
    survivors = [pid for pid in pids if running(pid)]
    result["session_end_survivors"] = len(survivors)
    for pid in survivors:  # ours: started by this script's session
        os.kill(pid, signal.SIGKILL)
    w.bus.kill(); w.bus.wait(); shutil.rmtree(w.bus_dir, ignore_errors=True); shutil.rmtree(w.dir, ignore_errors=True)

    print(json.dumps(result))


if __name__ == "__main__":
    main()
