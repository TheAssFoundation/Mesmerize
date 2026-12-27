#!/usr/bin/env python3
"""Keep a record of error lines across boots and say which ones come back.

Reads `journalctl -b N -p 3` (the owner's check), reduces every line to a
signature (numbers, addresses, ids and paths' random parts removed), and
records per signature: first and last time seen, in how many boots, how often.
A line that returns in boot after boot under different programs usually points
at what runs or feeds those programs, so the report also groups by the unit
(or scope) the message came from, next to the name it was logged under.

Record: ~/.local/state/mesmerize/boot-check/errors.json (atomic write).
Usage: boot-errors.py            record this boot and report
       boot-errors.py --all      record every boot the journal still has, then report
       boot-errors.py --show     report only, write nothing
"""
import json, os, re, subprocess, sys, tempfile

STORE = os.path.expanduser("~/.local/state/mesmerize/boot-check/errors.json")
SUBS = [
    (re.compile(r"\x1b\[[0-9;]*m"), ""),
    (re.compile(r"\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b", re.I), "<uuid>"),
    (re.compile(r"\b(?:[0-9A-F]{2}[:_]){5}[0-9A-F]{2}\b", re.I), "<addr>"),
    (re.compile(r"/dev/shm/[^/\s]+"), "/dev/shm/<tmp>"),
    (re.compile(r"\b0x[0-9a-f]+\b", re.I), "<hex>"),
    (re.compile(r"\b[0-9a-f]{12,}\b", re.I), "<hash>"),
    (re.compile(r"(?<![A-Za-z0-9])\d+"), "N"),
]


def signature(text):
    for rx, to in SUBS:
        text = rx.sub(to, text)
    return " ".join(text.split())[:240]


def private(text):
    """The example kept with a record: readable, but without device addresses and ids."""
    for rx, to in SUBS[:3]:
        text = rx.sub(to, text)
    return text


def boots():
    out = subprocess.run(["journalctl", "--list-boots", "-o", "json", "--no-pager"],
                         capture_output=True, text=True).stdout
    return json.loads(out) if out.strip() else []


def errors(boot_id):
    out = subprocess.run(["journalctl", "-b", boot_id, "-p", "3", "-o", "json", "--no-pager"],
                         capture_output=True, text=True).stdout
    for line in out.splitlines():
        try:
            e = json.loads(line)
        except ValueError:
            continue
        msg = e.get("MESSAGE")
        if not isinstance(msg, str) or not msg.strip():
            continue
        logged_as = e.get("SYSLOG_IDENTIFIER") or e.get("_COMM") or "?"
        unit = e.get("_SYSTEMD_USER_UNIT") or e.get("_SYSTEMD_UNIT") or ("kernel" if e.get("_TRANSPORT") == "kernel" else "?")
        yield int(e.get("__REALTIME_TIMESTAMP", 0)) // 1_000_000, logged_as, unit, msg


def load():
    try:
        return json.load(open(STORE))
    except (OSError, ValueError):
        return {"version": 1, "boots": {}, "errors": {}}


def record(db, boot):
    bid = boot["boot_id"]
    seen = {}
    for t, logged_as, unit, msg in errors(bid):
        key = f"{logged_as} | {signature(msg)}"
        s = seen.setdefault(key, {"count": 0, "first": t, "last": t, "units": set(), "example": private(msg)[:300]})
        s["count"] += 1; s["last"] = max(s["last"], t); s["first"] = min(s["first"], t); s["units"].add(unit)
    db["boots"][bid] = {"first_entry": boot.get("first_entry", 0) // 1_000_000, "kinds": len(seen)}
    for key, s in seen.items():
        r = db["errors"].setdefault(key, {"first_seen": s["first"], "last_seen": s["last"], "boots": {}, "units": [], "example": s["example"]})
        r["first_seen"] = min(r["first_seen"], s["first"]); r["last_seen"] = max(r["last_seen"], s["last"])
        r["boots"][bid] = s["count"]           # counts of the same boot are replaced, never added twice
        r["units"] = sorted(set(r["units"]) | s["units"])
    return bid


def save(db):
    os.makedirs(os.path.dirname(STORE), exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(STORE))
    with os.fdopen(fd, "w") as f:
        json.dump(db, f, indent=1); f.flush(); os.fsync(f.fileno())
    os.replace(tmp, STORE)


# Lines that were looked into and are not a fault of the desktop. They stay in the report; this only says why.
# Add a line here only with the reason and the date it was checked. Never use it for something that is merely unsolved.
EXPLAINED = [
    (r"steam-runtime-steam-remote \| E: Steam is not running",
     "Steam's own starter asks a running Steam to take over and says this when there is none: once per start of "
     "Steam. Not the firewall, not Remote Play (checked 26 Dec 2026)."),
    (r"kernel \| virt/tdx: TDX not supported",
     "TDX is an Intel feature; this is an AMD processor (checked 27 Dec 2026)."),
    (r"kernel \| sched_ext: Failed to register kfunc sets",
     "The CachyOS kernel cannot load exchangeable CPU schedulers. None is installed, the normal one runs. Goes away with "
     "another kernel (KERN28; checked 27 Dec 2026)."),
    (r"(cosmic-comp|sddm-helper-start-wayland) \| .*Backend initialized without output",
     "The computer started, or someone logged out, while no display was connected (television off or without power). The "
     "login screen comes by itself when there is one, since mesmer-login-sddm-theme 0.1.0-5 (JRN27-H)."),
    (r"bluetoothd \| plugins/policy\.c:policy_grace_timeout\(\) Fallback profile connection failed: No such file",
     "BlueZ 5.88 looks for an audio profile two seconds after any paired device connects; a game controller has none "
     "(checked in its source and with the Xbox controller, 27 Dec 2026)."),
    (r"bluetoothd \| src/profile\.c:ext_io_disconnected\(\) Unable to get io data for Hands-Free",
     "The headset was switched off or went out of reach: BlueZ asks for the address of a connection that has just ended "
     "(checked in its source, 27 Dec 2026)."),
    (r"pipewire-pulse \| mod\.protocol-pulse: .* profiles inconsistent",
     "The same moment as the line above, from the sound server: the headset's profiles go one after the other "
     "(27 Dec 2026)."),
    (r"cosmic-comp \| \[libseat/backend/logind\.c:N\] Could not take device: No such device",
     "An input device was gone before it could be opened. An Xbox controller does that each time it connects: the kernel "
     "shows it with a general driver first and replaces that within 45 ms (checked 27 Dec 2026)."),
    (r"cosmic-greeter \| failed to read wallpaper .*/var/cache/systemd/home/.*/login-background",
     "The lock screen of an account without a wallpaper setting, as in safe mode, looks for one of systemd-homed "
     "(checked in its source, 27 Dec 2026)."),
    (r"bluetoothd \| profiles/input/device\.c:control_connect_cb\(\) connect to .*Host is down",
     "Bluetooth called a paired keyboard, mouse or controller that is switched off or out of reach. It connects by itself "
     "when it is on (27 Dec 2026)."),
    (r"kernel \| overlayfs: upperdir is in-use",
     "Two AssCode sandbox calls at the same moment: the kernel says busy, AssCode waits and tries again (JRN26-C, checked "
     "26 Dec 2026)."),
    (r"cosmic-comp \| Error reading from session socket",
     "Only the stock compositor, which safe mode runs: cosmic-session has its answer and closes the connection. Mesmerize's "
     "own compositor does not write it since mz38 (checked 27 Dec 2026)."),
]


def report(db, current):
    import time
    total = len(db["boots"])
    day = lambda t: time.strftime("%d %b %H:%M", time.localtime(t))
    now = [(k, r) for k, r in db["errors"].items() if current in r["boots"]]
    gone = [(k, r) for k, r in db["errors"].items() if current not in r["boots"]]
    print(f"error record: {len(db['errors'])} kinds over {total} recorded boots ({STORE})")
    print("\n-- this boot")
    for k, r in sorted(now, key=lambda x: (len(x[1]["boots"]), x[0])):
        n = len(r["boots"])
        tag = "NEW      " if n == 1 else f"in {n}/{total} boots"
        print(f"  {tag:14} x{r['boots'][current]:<3} since {day(r['first_seen'])}  {k[:150]}")
    told = [(k, why) for k, _ in sorted(now) for pattern, why in EXPLAINED if re.search(pattern, k)]
    if told:
        print("\n-- explained: looked into, not a fault of the desktop (still counted above)")
        for k, why in told:
            print(f"  {k[:70]}\n      {why}")
    by_unit = {}
    for k, r in now:
        for u in r["units"]:
            by_unit.setdefault(u, []).append(k.split(" | ")[0])
    print("\n-- this boot, by what ran it (unit or scope <- names the lines were logged under)")
    for u, names in sorted(by_unit.items(), key=lambda x: -len(x[1])):
        print(f"  {u:38} {len(names)} kinds <- {', '.join(sorted(set(names)))[:120]}")
    print("\n-- seen before, not this boot (most recent first)")
    for k, r in sorted(gone, key=lambda x: -x[1]["last_seen"])[:12]:
        print(f"  last {day(r['last_seen'])}, in {len(r['boots'])}/{total} boots  {k[:150]}")


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else ""
    db, bs = load(), boots()
    if not bs:
        sys.exit("no boots in the journal")
    current = bs[-1]["boot_id"]
    if mode != "--show":
        for b in (bs if mode == "--all" else bs[-1:]):
            record(db, b)
        save(db)
    report(db, current)


if __name__ == "__main__":
    main()
