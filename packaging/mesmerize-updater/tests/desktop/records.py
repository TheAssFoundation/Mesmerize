#!/usr/bin/python3
# Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
"""records.py DIR STATE: the records root's half would have written, for pictures of the window. Simulated states."""
import json, os, sys, time
from pathlib import Path
d, state = Path(sys.argv[1]), sys.argv[2]; now = int(time.time())
for s in ("run", "db/local", "log"): (d / s).mkdir(parents=True, exist_ok=True)
for f in ("check", "result", "running"): (d / f"{f}.json").unlink(missing_ok=True)
(d / "history.jsonl").unlink(missing_ok=True)
names = "curl,8.24.0-1,8.24.1-1 firefox,149.0-1,149.0.2-1 python,3.15.2-1,3.15.3-1 openssl,3.7.1-1,3.7.2-1 libssh2,1.11.1-8,1.11.1-9 sysstat,12.8.0-1,12.8.1-1 vim,9.2.0100-1,9.2.0188-1".split()
ch = [dict(zip(("name", "old", "new"), n.split(",")), repo="extra") for n in names]
plan = {"changes": ch * 2, "replaces": [], "download": 210.0, "installed": 900.0}
empty = {"changes": [], "replaces": [], "download": 0.0, "installed": 0.0}
check = {"when": now - 4000, "problem": None, "good": now - 4000, "id": "0123456789abcdef", "plan": plan, "kind": "Routine", "reasons": [], "restart": False, "way_back": True, "downloaded": True, "news_known": True, "again": []}
done = {"when": now - 90000, "id": "ff", "end": "Done", "problem": None, "restart": False, "boot": "x", "changes": ch, "new_settings": [], "log": "/var/lib/mesmerize-updater/log/20261231-091200.log"}
boot = Path("/proc/sys/kernel/random/boot_id").read_text().strip()
nothing = {**check, "plan": empty, "kind": "Nothing"}
last = done
if state == "none": check = nothing
elif state == "restart": check |= {"kind": "Restart", "restart": True}
elif state == "news": check |= {"kind": "Ask", "reasons": [{"News": {"title": "kea >= 1:3.0.3-6 update requires manual intervention", "link": "https://archlinux.org/news/kea/", "when": now, "about": ["kea"]}}]}
elif state == "removes": check |= {"kind": "Ask", "reasons": [{"Removes": [["my-old-player", None]]}]}
elif state == "blocked": check |= {"kind": "Ask", "reasons": [{"Blocked": [["davinci-resolve"], ":: installing icu (80.1-1) breaks dependency 'libicuuc.so=78-64' required by davinci-resolve"]}]}
elif state == "done": check = nothing; last = {**done, "when": now, "boot": boot, "restart": True}
elif state == "failed": last = {**done, "when": now, "id": check["id"], "end": "Untouched", "problem": "Offline"}
elif state == "half": last = {**done, "when": now, "end": "HalfWay", "problem": {"Other": "error: command failed"}}
elif state == "offline": check = {**nothing, "problem": "Offline"}
elif state == "working":
    stat = Path(f"/proc/{os.getppid()}/stat").read_text().rsplit(")", 1)[1].split()[19]
    (d / "running.json").write_text(json.dumps({"when": now, "id": check["id"], "pid": os.getppid(), "born": stat, "plan": plan, "restart": False, "boot": boot, "before": 0}))
    (d / "run/progress.json").write_text(json.dumps({"at": int(sys.argv[3]) if len(sys.argv) > 3 else 420}))
(d / "check.json").write_text(json.dumps(check))
if state != "first": (d / "history.jsonl").write_text(json.dumps(done) + "\n" + ("" if last is done else json.dumps(last) + "\n")); (d / "result.json").write_text(json.dumps(last))
(d / "log/last-lines.txt").write_text("\n".join(f"({i}/14) upgrading something-{i}" for i in range(1, 15)))
