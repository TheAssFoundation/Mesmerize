#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Drive a fresh interactive bash login shell through a pseudo-terminal, the way a terminal does,
and report what readline did with the keys. Prints one JSON object.

    readline-pty.py HOME_DIR

The shell is started as `env -i HOME=… TERM=xterm-256color bash -l -i`, so it reads /etc/profile
and /etc/profile.d like a fresh login. Run it inside a private root (see readline-test.sh) to test
a package's files; it never touches the caller's own shell setup.

Cases (each byte sequence is what a terminal sends):
  ctrl_v_then_paste  ^V, then a bracketed paste "echo PASTE-A", then Enter (the old bug: quoted-insert
                     takes the paste's ESC literally and the line becomes "^[[200~echo PASTE-A")
  multiline_paste    bracketed paste of two lines: nothing may run before Enter, both run after it
  sigint             `sleep 30`, then ^C: the sleep must end at once with status 130
  bindings           readline's own view: Ctrl+V binding, bracketed paste, INPUTRC
  user_inputrc       a setting from ~/.inputrc (completion-ignore-case) is still applied
"""
import json, os, pty, re, select, sys, time

home = sys.argv[1]
# CSI sequences, and OSC sequences ending in BEL or ST (systemd's OSC 3008 shell context carries
# machine and boot ids: stripped so they never reach a report)
ANSI = re.compile(rb"\x1b\[[0-9;?]*[A-Za-z]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\r")

pid, fd = pty.fork()
if pid == 0:
    os.execve("/usr/bin/env", ["env", "-i", f"HOME={home}", "TERM=xterm-256color", "LANG=C.UTF-8",
                               "PATH=/usr/bin:/bin", "USER=mz", "bash", "-l", "-i"], {})

buf = b""


def pump(seconds):
    global buf
    end = time.time() + seconds
    while time.time() < end:
        r, _, _ = select.select([fd], [], [], 0.05)
        if r:
            try:
                buf += os.read(fd, 65536)
            except OSError:
                return


def lines():
    return [l.strip() for l in ANSI.sub(b"", buf).decode("utf-8", "replace").split("\n")]


marker_n = 0


def sync(timeout=5.0):
    """Wait until the shell has run everything sent so far (a marker the typed text can't contain)."""
    global marker_n
    marker_n += 1
    os.write(fd, f"echo __MZ_$(({marker_n}+0))__\r".encode())
    end = time.time() + timeout
    while time.time() < end:
        pump(0.05)
        if f"__MZ_{marker_n}__" in lines():
            return True
    return False


def since(mark):
    return lines()[mark:]


results = {}
pump(1.5)
sync()

mark = len(lines())
os.write(fd, b"\x16\x1b[200~echo PASTE-A\x1b[201~\r")
ok = sync()
out = since(mark)
results["ctrl_v_then_paste"] = {"ran": "PASTE-A" in out, "garbage": any("200~" in l for l in out),
                                "synced": ok, "transcript": out[:6]}

mark = len(lines())
os.write(fd, b"\x1b[200~echo ML-1\necho ML-2\x1b[201~")
pump(0.8)
before_enter = since(mark)
os.write(fd, b"\r")
ok = sync()
out = since(mark)
results["multiline_paste"] = {"ran_before_enter": "ML-1" in before_enter or "ML-2" in before_enter,
                              "both_ran": "ML-1" in out and "ML-2" in out, "synced": ok,
                              "transcript": out[:8]}

mark = len(lines())
os.write(fd, b"sleep 30\r")
pump(0.6)
t0 = time.time()
os.write(fd, b"\x03")
os.write(fd, b"echo rc=$?\r")
ok = sync(8)
out = since(mark)
results["sigint"] = {"rc_130": "rc=130" in out, "seconds": round(time.time() - t0, 2), "synced": ok}

mark = len(lines())
os.write(fd, b"bind -s | grep -F '\"\\C-v\"'; bind -v | grep -E 'bracketed-paste|completion-ignore-case'; "
             b"echo \"INPUTRC=${INPUTRC-unset}\"\r")
sync()
out = since(mark)
results["bindings"] = {"ctrl_v_macro": [l for l in out if l.startswith('"\\C-v"')],
                       "bracketed_paste_on": "set enable-bracketed-paste on" in out,
                       "inputrc": next((l for l in out if l.startswith("INPUTRC=")), None)}
results["user_inputrc"] = {"completion_ignore_case_on": "set completion-ignore-case on" in out}

os.write(fd, b"exit\r")
pump(0.5)
try:
    os.waitpid(pid, 0)
except ChildProcessError:
    pass
print(json.dumps(results, indent=1))
