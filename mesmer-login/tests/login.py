# SPDX-License-Identifier: GPL-3.0-only
"""Start, wrong password, right password, the desktop appears, log out, log in again."""
import time
from drive import Guest, brightness, difference


def max_still(frames):
    """How long the picture stood still at most, its last picture and the first one that moved on."""
    longest, since = (0.0, None, None), frames[0][0]
    for (_, a), (t, b) in zip(frames, frames[1:]):
        if a.read_bytes() != b.read_bytes():
            if t - since > longest[0]: longest = (t - since, a, b)
            since = t
    return longest


g = Guest()
try:
    g.check("the greeter runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 60))
    time.sleep(4)
    g.shot("1-login"); time.sleep(0.5); g.shot("1-login-later")
    g.check("something is on the display", brightness(g.out / "1-login.ppm") > 20)
    g.check("the video plays", difference(g.out / "1-login.ppm", g.out / "1-login-later.ppm") > 0.3)
    print(g.run("ps -eo user,pid,etimes,args | grep -E 'sddm|cosmic|flux|mesmer' | grep -v grep; ls -laR /run/mesmer-login; cat /run/mesmer-login/state/position; systemctl --failed --no-legend; cat /etc/sddm.conf.d/20*"))
    g.type("nope\n"); time.sleep(1); g.shot("2-asking"); time.sleep(3.5); g.shot("3-wrong")
    # A new computer that has read nothing yet and draws with its processor takes several seconds for this once.
    g.run("runuser -u kim -- env HOME=/home/kim fc-match 'Open Sans:bold'; cat /usr/lib/cosmic-hdr/cosmic-comp /usr/bin/cosmic-session /usr/bin/cosmic-ext-flux-daemon /usr/lib/libLLVM*.so* /usr/lib/gstreamer-1.0/*.so /usr/lib/libav*.so* > /dev/null; "
          "runuser -u kim -- env HOME=/home/kim gst-inspect-1.0 > /dev/null; runuser -u kim -- bash -lc true", 40)
    g.type("test"); g.shot("4-typed"); g.key("ret")
    frames = g.film("film", 14)
    dark = [t for t, f in frames if brightness(f) < 20]
    g.check("never black between login and desktop", not dark, f"{len(dark)} of {len(frames)} pictures dark" + (f", {dark[0]:.2f} to {dark[-1]:.2f} s" if dark else ""))
    still = max_still(frames)
    print(f"       longest standstill of the picture: {still[0]:.2f} s")
    g.check("the desktop runs", g.until("pgrep -u kim -af 'cosmic-panel|cosmic-ext-flux'", "cosmic-panel", 20))
    g.shot("5-desktop")
    print(g.run("cat /run/mesmer-login/state/handoff /run/mesmer-login/state/position; ps -eo user,pid,etimes,args | grep -E 'sddm|cosmic|flux|mesmer' | grep -v grep; systemctl --failed --no-legend"))
    # as the power menu does it
    print(g.run("runuser -u kim -- env XDG_RUNTIME_DIR=/run/user/1000 busctl --user call com.system76.CosmicSession /com/system76/CosmicSession com.system76.CosmicSession Exit"))
    g.check("the login screen is back after the session", g.until("pgrep -af sddm-greeter", "sddm-greeter", 30))
    time.sleep(4); g.shot("6-login-again")
    g.type("test\n"); frames = g.film("film2", 12); g.shot("7-desktop-again")
    dark = [t for t, f in frames if brightness(f) < 20]
    g.check("never black the second time", not dark, f"{len(dark)} of {len(frames)} pictures dark")
    # The first login of a computer that draws with its processor compiles every shader while the video already plays;
    # from the second on they are in the cache, as they are on a real graphics card.
    still, before, after = max_still(frames)
    print(f"       longest standstill of the picture: {still:.2f} s")
    g.check("the video goes on where it was", (d := difference(before, after)) < 9, f"difference {d:.2f} of 255, one frame is 3 to 8")
    g.check("the clock is the same", (d := difference(before, after, (.38, .06, .62, .24))) < 9, f"difference {d:.2f} of 255")
    g.check("the desktop runs again", g.until("pgrep -u kim -af cosmic-panel", "cosmic-panel", 20))
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
