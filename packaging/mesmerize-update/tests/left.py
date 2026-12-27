#!/usr/bin/python3
# Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
"""update-lib/left-alone with a stand-in for pacman and for the AUR."""
import json, os, subprocess, sys, tempfile
from pathlib import Path

here = Path(__file__).resolve().parent.parent
with tempfile.TemporaryDirectory() as t:
    t = Path(t); (t / "bin").mkdir()
    (t / "bin/pacman").write_text("""#!/bin/bash
case "$1" in
-Sup) echo ':: Starting full system upgrade...'; [ -n "$CLEAN" ] || echo 'warning: asscode: local (1.0.37-1) is newer than mesmerize (1.0.36-1)';;
-Qqm) [ -n "$CLEAN" ] || printf '%s\\n' dee byteswarm eww mesmer-x v4l-utils-git;;
-Qi) printf 'Name            : byteswarm\\nURL             : None\\n\\nName            : mesmer-x\\nURL             : https://github.com/TheAssFoundation/Mesmerize\\n';;
esac
"""); (t / "bin/pacman").chmod(0o755)
    (t / "aur").write_text(json.dumps({"results": [{"Name": "dee", "Maintainer": None, "OutOfDate": None}, {"Name": "eww", "Maintainer": "a", "OutOfDate": 1}, {"Name": "v4l-utils-git", "Maintainer": "b", "OutOfDate": None}]}))
    (t / "said").write_text("\x1b[31merror:\x1b[0m failed to look up v4l-utils-git: timed out\nerror: failed to look up v4l-utils-git: timed out\n")
    def run(rpc, **env):
        # urlopen adds the query to the address; a file has none
        code = f"import sys, runpy, urllib.request as u; o=u.urlopen; u.urlopen=lambda a, timeout: o(a.split('?')[0], timeout=timeout); sys.argv=['left-alone','--quiet-check',{str(t / 'said') if not env.get('CLEAN') else '/none'!r}]; runpy.run_path({str(here / 'update-lib/left-alone')!r}, run_name='__main__')"
        return subprocess.run([sys.executable, "-c", code], text=True, capture_output=True, env={"PATH": f"{t / 'bin'}:/usr/bin", "MESMERIZE_AUR_RPC": rpc, **env}).stdout
    out = run(f"file://{t}/aur"); bad = 0
    def ok(what, good):
        global bad
        print("PASS " if good else "FAIL ", what); bad += not good
    ok("newer than the repository", "asscode: you have 1.0.37-1, the mesmerize repository has the older 1.0.36-1. Yours stays." in out)
    ok("a check that timed out, once", out.count("Not found out: failed to look up v4l-utils-git: timed out") == 1)
    ok("not in the AUR", "nothing updates them: byteswarm\n" in out)
    ok("Mesmerize's own apart", "installed from a file: mesmer-x\n" in out)
    ok("out of date", "a newer version is not there yet: eww\n" in out)
    ok("without a maintainer", "any more: dee\n" in out)
    ok("the AUR does not answer: said", "The AUR did not answer" in run("file:///nowhere"))
    ok("nothing to say: silent", run(f"file://{t}/aur", CLEAN="1") == "")
    if bad: print(out)
sys.exit(bool(bad))
