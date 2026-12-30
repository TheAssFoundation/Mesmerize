#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-only
# crate check and the first-start approval: no start without an answer; a yes is remembered for the same program
# file; a changed program file asks again. Uses a copy of sleep named cratecheckdummy that exits after 2 s.
# Written with AI assistance (Claude).
set -u
HERE=$(cd "$(dirname "$0")/.." && pwd)
W=$(mktemp -d /tmp/crate-check.XXXXXX)
trap 'rm -rf -- "$W"' EXIT
cp /usr/bin/sleep "$W/cratecheckdummy"
export XDG_CONFIG_HOME="$W/cfg"
python3 -I - "$HERE/crate" "$W" <<'PY'
import os, pty, select, subprocess, sys, time
crate, W = sys.argv[1], sys.argv[2]
dummy = os.path.join(W, "cratecheckdummy")
fails = []
def ok(name, cond, detail=""):
    print(("PASS " if cond else "FAIL ") + name + (f"  [{detail}]" if detail else ""), flush=True)
    if not cond: fails.append(name)
def pty_run(args, answer):
    """Run crate on a pseudo-terminal, answer the question, return (output, exit code)."""
    pid, fd = pty.fork()
    if pid == 0:
        os.execvp("python3", ["python3", "-I", crate, *args])
    out = b""; sent = answer is None; extra_sent = [False]; deadline = time.time() + 30
    while time.time() < deadline:
        r, _, _ = select.select([fd], [], [], 0.5)
        if r:
            try:
                chunk = os.read(fd, 4096)
            except OSError:
                break
            if not chunk: break
            out += chunk
            if not sent and b"[y/N]" in out:
                os.write(fd, answer.encode() + b"\n"); sent = True
            elif sent and b"run this? [y/N]" in out and not extra_sent[0]:
                os.write(fd, b"y\n"); extra_sent[0] = True
    _, st = os.waitpid(pid, 0)
    return out.decode(errors="replace"), os.WEXITSTATUS(st) if os.WIFEXITED(st) else 99
def plain(args):
    r = subprocess.run(["python3", "-I", crate, *args], capture_output=True, text=True, timeout=60)
    return r.stdout + r.stderr, r.returncode
def approved_line():
    p = os.path.join(W, "cfg", "mesmerize", "crates", "cratecheckdummy.toml")
    return open(p).read() if os.path.exists(p) else ""

out, code = plain(["check", "--", dummy, "2"])
ok("check: prints what the program is and what the box gives, and exits 0", code == 0 and "the box gives" in out, out[-200:])
ok("check: does not approve or start anything", "approved" not in approved_line() and "about to run" not in out)

out, code = plain(["run", "--", dummy, "2"])
ok("first start without a terminal is refused until approved", code == 1 and "not been approved" in out, out[-200:])

out, code = pty_run(["run", "--", dummy, "2"], "n")
ok("first start in a terminal, answered no: not started", code == 1 and "not started" in out and "about to run" not in out, out[-160:])

out, code = pty_run(["run", "--", dummy, "2"], "y")
ok("first start in a terminal, answered yes: started and remembered", code == 0 and "about to run" in out and 'approved = "' in approved_line(), approved_line()[-120:])

out, code = plain(["run", "--", dummy, "2"])
ok("approved program starts without a question", code == 0 and "about to run" in out and "[y/N]" not in out, out[-160:])

os.utime(dummy, None)
time.sleep(0.05)
out, code = plain(["run", "--", dummy, "2"])
ok("a changed program file is asked for again", code == 1 and "not been approved" in out, out[-160:])

out, code = plain(["run", "--yes", "--", dummy, "2"])
ok("--yes starts without remembering", code == 0 and "not approved (--yes given" in out, out[-160:])

out, code = plain(["run", "--", "/nonexistent-crate-program-xyz"])
ok("a program that does not exist is refused, not started", code == 1 and "no such program" in out, out[-160:])
print("FAILED: " + ", ".join(fails) if fails else "ALL PASS")
sys.exit(1 if fails else 0)
PY
