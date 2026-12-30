# SPDX-License-Identifier: GPL-3.0-only
"""Does the login screen come back after leaving the Mesmerize session, every time?  (SCENARIO= of foreign-guest.sh)

With SDDM's X11 login screen Xorg waited for the display for ever after 2 of 8 logouts (Ubuntu 26.10 guest at 3840x2160,
29 Dec 2026) until start-mesmerize learned to end only when the display is free. ROUNDS logouts (12); the notes that
start-mesmerize writes with MESMERIZE_LOGOUT_NOTE=1 are printed. Written with AI assistance (Claude)."""
import os, time
from drive import Guest
AS_KIM = "runuser -u kim -- env HOME=/home/kim XDG_RUNTIME_DIR=/run/user/$(id -u kim) "
rounds = int(os.environ.get("ROUNDS", "12"))
g = Guest()
try:
    g.check("the login screen runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 180)); time.sleep(6)
    g.run("echo MESMERIZE_LOGOUT_NOTE=1 >> /etc/environment")
    hung = 0
    for n in range(1, rounds + 1):
        ok = g.login() > 0
        up = g.until("pgrep -u kim -af cosmic-panel", "cosmic-panel", 60); time.sleep(15)
        t = time.time()
        g.run(AS_KIM + "busctl --user call com.system76.CosmicSession /com/system76/CosmicSession com.system76.CosmicSession Exit")
        back = g.until("pgrep -af sddm-greeter", "sddm-greeter", 40)
        print(f"round {n}: login {ok}, desktop {bool(up)}, login screen back {bool(back)} after {time.time() - t:.0f} s", flush=True)
        if not (ok and up and back):
            hung += 1
            print(g.run("journalctl -b --no-pager -o short-monotonic | grep -a -E 'start-mesmerize\\[|Running: /usr/bin/X|session-.*scope: Deact|Removed session|VT_PROCESS' | tail -8 | cut -c1-200"))
            g.run("systemctl kill -s KILL sddm; sleep 2; systemctl reset-failed sddm; systemctl restart sddm", 60)
            g.until("pgrep -af sddm-greeter", "sddm-greeter", 60)
        time.sleep(8)
    print(g.run("journalctl -b --no-pager -o short-monotonic | grep -a 'start-mesmerize\\[' | cut -c1-200"))
    g.check(f"the login screen came back after every one of {rounds} logouts", hung == 0, f"{hung} did not")
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
