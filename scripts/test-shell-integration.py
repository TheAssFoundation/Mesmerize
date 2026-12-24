#!/usr/bin/env python3 -I
# SPDX-License-Identifier: GPL-3.0-only
# Drives bash and zsh through a real pty with the Mesmerize shell-integration files and a
# throwaway HOME. Checks: the user's own rc file still runs, and the OSC 133 marks come out
# in the expected order with the right exit status. Usage: test-shell-integration.py [REPO_DIR]
import os
import pty
import re
import select
import shutil
import subprocess
import sys
import tempfile
import time

repo = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), ".."))
integ = os.path.join(repo, "res", "shell-integration")

MARK = re.compile(rb"\x1b\]133;([ABCD])(?:;(-?\d+))?\x07")


def run(argv, env, lines):
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(env["HOME"])
        os.execvpe(argv[0], argv, env)
    out = b""
    for line in lines:
        os.write(fd, line.encode() + b"\n")
        time.sleep(0.4)
        out += drain(fd)
    os.write(fd, b"exit\n")
    deadline = time.time() + 5
    while time.time() < deadline:
        out += drain(fd)
        done, _ = os.waitpid(pid, os.WNOHANG)
        if done:
            break
    out += drain(fd)
    return out


def drain(fd):
    data = b""
    while True:
        r, _, _ = select.select([fd], [], [], 0.3)
        if not r:
            return data
        try:
            chunk = os.read(fd, 65536)
        except OSError:
            return data
        if not chunk:
            return data
        data += chunk


def marks(out):
    return [(m.group(1).decode(), m.group(2).decode() if m.group(2) else None) for m in MARK.finditer(out)]


def check(name, cond, detail=""):
    print(("PASS " if cond else "FAIL ") + name + (("  " + detail) if detail and not cond else ""))
    return cond


def main():
    ok = True
    base = tempfile.mkdtemp(prefix="mesmerize-shint.")
    try:
        # bash: user's .bashrc must run, marks must follow command boundaries.
        home = os.path.join(base, "bash-home")
        os.makedirs(home)
        with open(os.path.join(home, ".bashrc"), "w") as f:
            f.write("export USER_RC_RAN=bash-yes\nPS1='$ '\n")
        env = {"HOME": home, "PATH": os.environ["PATH"], "TERM": "xterm-256color", "LANG": "C"}
        out = run(["bash", "--init-file", os.path.join(integ, "bash.sh"), "-i"], env,
                  ["echo \"rc=$USER_RC_RAN\"", "false", "true"])
        seq = marks(out)
        ok &= check("bash: user .bashrc ran", b"rc=bash-yes" in out)
        kinds = [k for k, _ in seq]
        ok &= check("bash: marks present", len(seq) >= 6, repr(seq))
        ok &= check("bash: C follows each command", kinds.count("C") >= 3, repr(kinds))
        statuses = [v for k, v in seq if k == "D"]
        ok &= check("bash: exit status 1 recorded for 'false'", "1" in statuses, repr(statuses))
        ok &= check("bash: exit status 0 recorded for 'true'", statuses[-1:] == ["0"], repr(statuses))
        print("  bash marks:", " ".join(k + (";" + v if v is not None else "") for k, v in seq))

        # zsh: same checks with ZDOTDIR pointing at the shim, user files via MESMERIZE_USER_ZDOTDIR.
        if shutil.which("zsh"):
            zhome = os.path.join(base, "zsh-home")
            os.makedirs(zhome)
            with open(os.path.join(zhome, ".zshrc"), "w") as f:
                f.write("export USER_RC_RAN=zsh-yes\nPROMPT='%# '\n")
            env = {"HOME": zhome, "PATH": os.environ["PATH"], "TERM": "xterm-256color", "LANG": "C",
                   "ZDOTDIR": os.path.join(integ, "zsh"), "MESMERIZE_USER_ZDOTDIR": zhome}
            out = run(["zsh", "-i"], env, ["echo \"rc=$USER_RC_RAN\"", "false", "true"])
            seq = marks(out)
            ok &= check("zsh: user .zshrc ran", b"rc=zsh-yes" in out)
            kinds = [k for k, _ in seq]
            ok &= check("zsh: marks present", len(seq) >= 6, repr(seq))
            statuses = [v for k, v in seq if k == "D"]
            ok &= check("zsh: exit status 1 recorded for 'false'", "1" in statuses, repr(statuses))
            ok &= check("zsh: exit status 0 recorded for 'true'", statuses[-1:] == ["0"], repr(statuses))
            print("  zsh marks:", " ".join(k + (";" + v if v is not None else "") for k, v in seq))
        else:
            print("SKIP zsh: not installed")
    finally:
        shutil.rmtree(base, ignore_errors=True)
    print("RESULT", "PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
