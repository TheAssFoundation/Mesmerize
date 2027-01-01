#!/usr/bin/python3
# Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
"""Every kind of update and every reason to ask, with the real pacman, real packages and the real system-upgrade, in a folder.

  scenarios.py UPDATERD        needs pacman, repo-add, fakeroot, bsdtar; touches nothing outside a temporary folder"""
import json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path

BIN = Path(sys.argv[1]).resolve(); HERE = Path(__file__).resolve().parent; UPDATE = HERE.parents[1] / "mesmerize-update"
passed, failed = 0, 0


def say(ok, text, seen=""):
    global passed, failed
    passed, failed = passed + bool(ok), failed + (not ok)
    print(("ok    " if ok else "FAIL  ") + text + ("" if ok else f"\n      {seen}"))


class World:
    def __init__(s, name):
        s.t = Path(tempfile.mkdtemp(prefix="upd-")); print(f"-- {name}")
        for d in ("root/var/lib/pacman/sync", "root/var/lib/pacman/local", "root/var/cache/pacman/pkg", "build", "core", "chaotic", "hooks", "log", "bin", "run"): (s.t / d).mkdir(parents=True)
        (s.t / "run/started").touch()
        (s.t / "root/var/lib/pacman/local/ALPM_DB_VERSION").write_text("9\n")
        (s.t / "news.xml").write_text("<rss></rss>")
        (s.t / "pacman.conf").write_text(f"[options]\nRootDir={s.t}/root\nDBPath={s.t}/root/var/lib/pacman\nCacheDir={s.t}/root/var/cache/pacman/pkg\nLogFile={s.t}/root/pacman.log\n"
            f"HookDir={s.t}/hooks\nArchitecture=auto\nSigLevel=Never\nVerbosePkgLists\nDisableSandbox\n[core]\nServer=file://{s.t}/core\n[chaotic]\nServer=file://{s.t}/chaotic\n")
        # the real wrapper and the real root script; only the logs and the mirrors of this computer are kept out of it
        (s.t / "step").write_text(f'#!/bin/bash\n[ "$1" = --new-log ] && {{ echo {s.t}/log/step.log; exit; }}\nexec {UPDATE}/mesmerize-step "$@"\n')
        (s.t / "upgrade").write_text(f'#!/bin/bash\nexport PATH={s.t}/bin:$PATH MESMERIZE_STEP={s.t}/step\nexec {s.t}/system-upgrade "$@"\n')
        real = (UPDATE / "update-lib/system-upgrade").read_text()
        for a, b in (("list=/etc/pacman.d/mirrorlist", "list=/nonexistent"), ("/etc/xdg/reflector/reflector.conf", "/nonexistent"), ("/etc/snapper/configs/root", "/nonexistent")):
            assert a in real; real = real.replace(a, b)
        (s.t / "system-upgrade").write_text(real)
        for f in ("step", "upgrade", "system-upgrade"): (s.t / f).chmod(0o755)
        for r in ("core", "chaotic"): s.repo(r)

    def pkg(s, repo, name, ver, *extra, script="", packager="A Person <a@archlinux.org>", files=()):
        d = s.t / "build" / name; shutil.rmtree(d, ignore_errors=True)
        for f in (f"usr/share/{name}/v", *files): (d / f).parent.mkdir(parents=True, exist_ok=True); (d / f).write_text(ver)
        (d / ".PKGINFO").write_text("\n".join([f"pkgname = {name}", f"pkgbase = {name}", f"pkgver = {ver}", "pkgdesc = t", "size = 4096", "arch = any", "builddate = 1", f"packager = {packager}", *extra]) + "\n")
        for old in (s.t / repo).glob(f"{name}-*.zst"): old.unlink()
        out = s.t / repo / f"{name}-{ver}-any.pkg.tar.zst"
        subprocess.run(["bsdtar", "--uid", "0", "--gid", "0", "--zstd", "-cf", out, ".PKGINFO", *sorted({f.split("/")[0] for f in ("usr/", *files)})], cwd=d, check=True)
        return out

    def drop(s, repo, name):
        for old in (s.t / repo).glob(f"{name}-*.zst"): old.unlink()

    n = 1000000000
    def repo(s, r):
        for f in (s.t / r).glob(f"{r}.*"): f.unlink()
        subprocess.run(["repo-add", "-q", s.t / r / f"{r}.db.tar.gz", *sorted((s.t / r).glob("*.zst"))], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        World.n += 100
        for f in (s.t / r).glob(f"{r}.*.tar.gz"): os.utime(f, (World.n, World.n))

    def pacman(s, *a, ok=True):
        r = subprocess.run(["fakeroot", "pacman", "--config", s.t / "pacman.conf", "--noconfirm", *a], capture_output=True, text=True)
        assert r.returncode == 0 or not ok, r.stdout + r.stderr
        return r

    def start(s, *names, deps=()):
        for r in ("core", "chaotic"): s.repo(r)
        s.pacman("-Sy", *names)
        if deps: s.pacman("-D", "--asdeps", *deps)

    def d(s, *a, **k): return subprocess.run(["fakeroot", BIN, "--test", s.t, *a], capture_output=True, text=True, timeout=120, **k)
    def json(s, f): p = s.t / "state" / f; return json.loads(p.read_text()) if p.exists() else None
    def check(s):
        for r in ("core", "chaotic"): s.repo(r)
        before = s.have(); r = s.d("check"); c = s.json("check.json")
        assert before == s.have(), "a check changed the system"
        return c if c else r
    def install(s): return s.d("install", s.json("check.json")["id"])
    def have(s): return sorted(p.name for p in (s.t / "root/var/lib/pacman/local").iterdir() if p.is_dir())
    def end(s): return (s.json("result.json") or {}).get("end")


def reason(c): return [next(iter(r)) for r in c["reasons"]]


w = World("routine"); w.pkg("core", "foo", "1-1"); w.pkg("core", "bar", "1-1"); w.start("foo", "bar")
c = w.check(); say(c["kind"] == "Nothing" and c["problem"] is None, "nothing to do is found out", c)
w.pkg("core", "foo", "2-1"); w.pkg("core", "bar", "2-1"); c = w.check()
say(c["kind"] == "Routine" and c["downloaded"] and len(c["plan"]["changes"]) == 2, "two ordinary updates: routine, downloaded ahead", c)
say(not any((w.t / "root/var/lib/pacman/sync").glob("*.new")) and w.pacman("-Qu", ok=False).stdout == "", "the check leaves pacman's own lists alone (no partial upgrade is possible)", w.pacman("-Qu", ok=False).stdout)
w.drop("core", "foo"); w.drop("core", "bar")   # the source is gone: what was checked and fetched must be enough
r = w.install(); say(w.end() == "Done" and w.have() == ["bar-2-1", "foo-2-1"], "installed without the network, and verified", (r.stdout, r.stderr, w.json("result.json")))
say(w.json("check.json")["kind"] == "Nothing" or w.json("check.json")["problem"], "afterwards nothing is left", w.json("check.json"))
say(w.json("running.json") is None and w.json("result.json")["restart"] is False, "the record is closed")
r = w.d("install", "0123456789abcdef"); say(r.returncode != 0 and w.have() == ["bar-2-1", "foo-2-1"], "a fingerprint nobody checked installs nothing", r.stderr)

w = World("restart"); w.pkg("core", "mesa", "1-1"); w.pkg("core", "linux-x", "1-1", files=("usr/lib/modules/7/vmlinuz",)); w.start("mesa", "linux-x")
w.pkg("core", "mesa", "2-1"); c = w.check(); say(c["kind"] == "Restart", "graphics driver: restart", c)
w.drop("core", "mesa"); w.pkg("core", "mesa", "1-1"); w.pkg("core", "linux-x", "2-1", files=("usr/lib/modules/8/vmlinuz",)); c = w.check(); say(c["kind"] == "Restart", "any kernel, known by its files: restart", c)
w.install(); say(w.json("result.json")["restart"] is True, "the restart is remembered")

w = World("rename"); w.pkg("core", "old", "1-1"); w.start("old"); w.drop("core", "old"); w.pkg("core", "new", "1-1", "replaces = old", "conflict = old"); c = w.check()
say(c["kind"] == "Routine", "Arch renames a program: routine", c); w.install(); say(w.have() == ["new-1-1"] and w.end() == "Done", "and it is renamed", w.json("result.json"))

w = World("replaces a stranger's"); w.pkg("core", "old", "1-1", packager="me <me@example.org>"); w.start("old"); w.drop("core", "old"); w.pkg("core", "new", "1-1", "replaces = old", "conflict = old"); c = w.check()
say(c["kind"] == "Ask" and reason(c) == ["Removes"], "a program Arch never made would be replaced: ask", c)

w = World("removes"); w.pkg("core", "app", "1-1"); w.pkg("core", "lib", "1-1"); w.pkg("core", "foo", "1-1"); w.start("app", "lib", "foo", deps=("lib",)); w.pkg("core", "foo", "2-1", "conflict = app"); c = w.check()
say(c["kind"] == "Ask" and reason(c) == ["Removes"] and c["reasons"][0]["Removes"] == [["app", None]], "a chosen program would go: ask", c)
w.install(); say(w.have() == ["foo-2-1", "lib-1-1"] and w.end() == "Done", "after a yes exactly that goes", (w.have(), w.json("result.json")))
w.pkg("core", "foo", "3-1", "conflict = lib"); c = w.check(); say(c["kind"] == "Routine", "a helper nobody chose may go", c)

w = World("other source"); w.pkg("chaotic", "foo", "1-1"); w.start("foo"); w.pkg("chaotic", "foo", "2-1"); c = w.check()
say(c["kind"] == "Ask" and reason(c) == ["Other"], "not from Arch: ask", c)

w = World("blocked"); w.pkg("core", "lib", "1-1", "provides = so=1"); w.pkg("chaotic", "aurapp", "1-1", "depend = so=1"); w.start("aurapp"); w.drop("chaotic", "aurapp"); w.pkg("core", "lib", "2-1", "provides = so=2"); c = w.check()
say(c["kind"] == "Ask" and reason(c) == ["Blocked"] and c["reasons"][0]["Blocked"][0] == ["aurapp"], "a program in the way is named", c)
r = w.install(); say(r.returncode != 0 and w.have() == ["aurapp-1-1", "lib-1-1"], "and cannot be forced")

w = World("a question nobody foresaw"); w.pkg("core", "foo", "1-1"); w.start("foo"); w.pkg("core", "foo", "2-1", "depend = virt"); w.pkg("core", "va", "1-1", "provides = virt"); w.pkg("core", "vb", "1-1", "provides = virt"); c = w.check()
say(c["kind"] == "Ask" and "Question" in reason(c), "pacman's choice between providers: ask", c)
say("virt" in json.dumps(c["reasons"]), "the question is kept for Details", c["reasons"])
r = w.install(); say(r.returncode != 0 and w.have() == ["foo-1-1"], "nothing was changed")

w = World("changed meanwhile"); w.pkg("core", "foo", "1-1"); w.pkg("core", "bar", "1-1"); w.start("foo", "bar"); w.pkg("core", "foo", "2-1"); w.check()
w.pacman("-R", "foo"); r = w.install(); say(w.end() == "Untouched" and w.have() == ["bar-1-1"], "the system is not what was checked any more: nothing happens", (w.json("result.json"), w.have()))
say(w.pacman("-Qu", ok=False).stdout == "" and w.json("result.json")["problem"] is not None, "pacman's lists are put back", w.json("result.json"))

w = World("another program at work"); w.pkg("core", "foo", "1-1"); w.start("foo"); w.pkg("core", "foo", "2-1"); w.check(); lock = w.t / "root/var/lib/pacman/db.lck"; lock.touch()
w.install(); say(w.end() == "Untouched" and w.json("result.json")["problem"] == "Busy" and lock.exists(), "pacman's lock is respected and never deleted", w.json("result.json"))
os.utime(lock, (1e9, 1e9)); w.check(); w.install(); say(w.end() == "Done" and not lock.exists(), "a lock from before the computer was switched on is cleared", w.json("result.json"))
w.pkg("core", "foo", "3-1"); w.check(); lock.touch(); w.install(); say(w.end() == "Untouched" and lock.exists(), "a new one is not"); lock.unlink(); w.check(); w.install(); say(w.end() == "Done", "and it works when the other one is done", w.json("result.json"))

w = World("no network"); w.pkg("core", "foo", "1-1"); w.start("foo"); w.pkg("core", "foo", "2-1"); w.check(); shutil.rmtree(w.t / "core"); w.d("check"); c = w.json("check.json")
say(c["problem"] and c["kind"] == "Routine", "the source cannot be reached: said so, and the last answer is kept", c)

w = World("damaged download"); w.pkg("core", "foo", "1-1"); w.start("foo"); p = w.pkg("core", "foo", "2-1"); w.repo("core"); b = bytearray(p.read_bytes()); b[len(b) // 2] ^= 255; p.write_bytes(b)
w.repo = lambda r: None; c = w.check(); say(not c["downloaded"], "a damaged download is noticed", c)
w.install(); say(w.end() == "Untouched" and w.have() == ["foo-1-1"], "and never installed", w.json("result.json"))

NEWS = '<rss><channel><item><title>{}</title><link>https://archlinux.org/news/x/</link><description>d</description><pubDate>{}</pubDate></item></channel></rss>'
w = World("news"); w.pkg("core", "kea", "1-1"); w.pkg("core", "foo", "1-1"); w.start("kea"); w.pkg("core", "kea", "2-1"); date = time.strftime("%a, %d %b %Y %H:%M:%S +0000", time.gmtime())
(w.t / "news.xml").write_text(NEWS.format("kea &gt;= 2 update requires manual intervention", date)); c = w.check()
say(c["kind"] == "Ask" and reason(c) == ["News"] and c["reasons"][0]["News"]["about"] == ["kea"], "the news ask for something by hand, about something here", c)
w.install(); w.pkg("core", "kea", "3-1"); c = w.check(); say(c["kind"] == "Routine", "asked once, not again", c)
(w.t / "news.xml").write_text(NEWS.format("foo &gt;= 2 requires manual intervention", date)); c = w.check(); say(c["kind"] == "Routine", "news about something that is not installed: nothing said", c)
(w.t / "news.xml").unlink(); c = w.check(); say(c["news_known"] is False, "news that could not be read are not taken for good news", c)

w = World("cut off"); [w.pkg("core", n, "1-1") for n in ("aa", "bb", "cc")]; w.start("aa", "bb", "cc"); [w.pkg("core", n, "2-1") for n in ("aa", "bb", "cc")]; w.check()
(w.t / "hooks/done.hook").write_text("[Trigger]\nOperation=Upgrade\nOperation=Install\nType=Package\nTarget=*\n[Action]\nDescription=Closing step\nWhen=PostTransaction\nExec=/usr/bin/true\nNeedsTargets\n")
# as after a power cut: the record says "running", its program is gone, one of three is in
c = w.json("check.json"); w.pacman("-U", str(w.t / "root/var/cache/pacman/pkg/aa-2-1-any.pkg.tar.zst"))
(w.t / "state/running.json").write_text(json.dumps({"when": 1, "id": c["id"], "pid": 999999, "born": "1", "plan": c["plan"], "restart": False, "boot": "another start", "before": 0}))
c = w.check(); say(w.end() == "HalfWay", "the truth is told: half way", w.json("result.json"))
say(c["again"] == ["core/aa"] and sorted(x["name"] for x in c["plan"]["changes"]) == ["aa", "bb", "cc"], "finishing includes what was in already, for its closing steps", c)
r = w.install(); say(w.end() == "Done" and w.have() == ["aa-2-1", "bb-2-1", "cc-2-1"], "and it is finished", (r.stdout, r.stderr, w.json("result.json")))
say("reinstalled aa" in (w.t / "root/pacman.log").read_text() and w.json("check.json")["again"] == [], "the program that was in went through it again", (w.t / "root/pacman.log").read_text()[-600:])

w = World("cut off in the middle of one program"); [w.pkg("core", n, "1-1") for n in ("aa", "bb", "cc")]; w.start("aa", "bb", "cc", deps=("bb",)); [w.pkg("core", n, "2-1") for n in ("aa", "bb", "cc")]; w.check()
c = w.json("check.json"); w.d("check"); [w.pacman("-U", str(w.t / f"root/var/cache/pacman/pkg/{n}-2-1-any.pkg.tar.zst")) for n in ("aa", "bb")]
(w.t / "root/var/lib/pacman/local/bb-2-1/desc").write_text(""); (w.t / "root/var/lib/pacman/local/bb-2-1/files").unlink(); (w.t / "state/chosen.json").write_text('["aa", "cc"]')
only = w.t / "root/var/lib/pacman/local/aa-2-1"; (only / "files").write_text(""); (only / "desc").write_text((only / "desc").read_text().replace("%SIZE%\n4096\n\n", "")); assert "%SIZE%" not in (only / "desc").read_text()   # aa only brings others along
# bb's record: half written
(w.t / "state/running.json").write_text(json.dumps({"when": 1, "id": c["id"], "pid": 999999, "born": "1", "plan": c["plan"], "restart": False, "boot": "another start", "before": 0}))
shutil.rmtree(w.t / "core"); lock = w.t / "root/var/lib/pacman/db.lck"; lock.touch(); os.utime(lock, (1e9, 1e9))
r = w.d("finish"); say(w.end() == "Done" and w.have() == ["aa-2-1", "bb-2-1", "cc-2-1"], "finished at the next start, without a click and without the network", (r.stdout, r.stderr, w.json("result.json"), w.json("check.json")))
say((w.t / "root/var/lib/pacman/local/bb-2-1/desc").stat().st_size > 100 and w.pacman("-Dk", ok=False).returncode == 0, "the lost record is whole again", w.pacman("-Dk", ok=False).stderr)
say("bb" in w.pacman("-Qdq").stdout.split() and "aa" in w.pacman("-Qeq").stdout.split(), "and who chose what is still known", w.pacman("-Qdq", ok=False).stdout)
say([p.name.split("-", 1)[1] for p in (w.t / "state/broken").iterdir()] == ["bb-2-1"], "no other record was taken for a broken one", list((w.t / "state/broken").iterdir()))
say(not (w.t / "run/restarted").exists(), "nothing that runs since the start was exchanged: no restart")
say(w.d("finish").returncode == 0 and not (w.t / "state/finish-tries.json").exists(), "nothing to finish: nothing done")

for fails in (False, True):
    w = World("cut off while the system was exchanged" + (", and the boot image fails" if fails else "")); [w.pkg("core", n, "1-1") for n in ("systemd", "bb")]; w.start("systemd", "bb"); [w.pkg("core", n, "2-1") for n in ("systemd", "bb")]; c = w.check()
    w.pacman("-U", str(w.t / "root/var/cache/pacman/pkg/bb-2-1-any.pkg.tar.zst"))
    if fails: (w.t / "hooks/boot.hook").write_text("[Trigger]\nOperation=Upgrade\nType=Package\nTarget=*\n[Action]\nDescription=Updating linux initcpios...\nWhen=PostTransaction\nExec=/bin/sh -c 'echo \"==> ERROR: no space\"; exit 1'\n")
    (w.t / "state/running.json").write_text(json.dumps({"when": 1, "id": c["id"], "pid": 999999, "born": "1", "plan": c["plan"], "restart": c["restart"], "boot": "another start", "before": 0}))
    r = w.d("finish"); there = (w.t / "run/restarted").exists()
    if fails: say(w.end() == "BootTrouble" and not there, "no restart into a computer that may not start", (r.stdout, w.end()))
    else:
        say(w.end() == "Done" and there, "finished, and started once more", (r.stdout, r.stderr, w.end())); (w.t / "run/restarted").unlink(); w.d("finish"); say(not (w.t / "run/restarted").exists(), "only once")

w = World("a closing step fails"); w.pkg("core", "foo", "1-1"); w.start("foo"); w.pkg("core", "foo", "2-1"); w.check()
(w.t / "hooks/boot.hook").write_text("[Trigger]\nOperation=Upgrade\nType=Package\nTarget=*\n[Action]\nDescription=Updating linux initcpios...\nWhen=PostTransaction\nExec=/bin/sh -c 'echo \"==> ERROR: no space\"; exit 1'\n")
w.install(); say(w.end() == "BootTrouble", "the boot image was not built: do not restart", w.json("result.json"))

w = World("a step before refuses"); w.pkg("core", "foo", "1-1"); w.start("foo"); w.pkg("core", "foo", "2-1"); w.check()
(w.t / "hooks/pre.hook").write_text("[Trigger]\nOperation=Upgrade\nType=Package\nTarget=*\n[Action]\nDescription=Copy\nWhen=PreTransaction\nExec=/bin/false\nAbortOnFail\n")
w.install(); say(w.end() == "Untouched" and w.have() == ["foo-1-1"], "no copy to go back to: nothing is installed", w.json("result.json"))

w = World("no snapshot"); w.pkg("core", "foo", "1-1"); w.start("foo"); w.pkg("core", "foo", "2-1"); w.check()
p = w.t / "system-upgrade"; p.write_text(p.read_text().replace('[ -f /nonexistent ] || return 0\n  ! pacman', 'true\n  ! pacman')); (w.t / "bin/snapper").write_text("#!/bin/sh\nexit 1\n"); (w.t / "bin/snapper").chmod(0o755)
w.install(); say(w.end() == "Untouched" and w.json("result.json")["problem"] == "NoCopy" and w.have() == ["foo-1-1"], "the snapshot fails: nothing is installed, and it says why", w.json("result.json"))

print(f"{passed} passed, {failed} failed"); sys.exit(failed > 0)
