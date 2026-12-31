# SPDX-License-Identifier: GPL-3.0-only
"""A clean Fedora or Ubuntu (MZ_SYSTEM) with the one mesmerize-desktop package installed: stock login screen, the
Mesmerize session, AMD's library by mesmerize-fsr-setup, lock and unlock, the Mesmerize login screen on and off, then
everything removed and the stock login screen is back. The Arch test is arch-login.py.
Written with AI assistance (Claude)."""
import os, re, time
from drive import Guest, brightness

# the user's number differs: Ubuntu's image has a user "ubuntu" as 1000, so kim is 1001 there
AS_KIM = "runuser -u kim -- env HOME=/home/kim XDG_RUNTIME_DIR=/run/user/$(id -u kim) "
SYS = os.environ["MZ_SYSTEM"]
QUERY, REMOVE, LIST = {
    "fedora": ("rpm -q mesmerize-desktop mesa-dri-drivers; getenforce 2>&1", "dnf -y remove mesmerize-desktop", "rpm -qa --qf '%{name}\\n' | sort"),
    "ubuntu": ("dpkg-query -W mesmerize-desktop libgl1-mesa-dri", "DEBIAN_FRONTEND=noninteractive apt-get -y purge mesmerize-desktop && DEBIAN_FRONTEND=noninteractive apt-get -y autoremove --purge", "dpkg-query -W -f '${Package}\\n' | sort"),
}[SYS]


def differ(a, b):
    """Share of the middle of the picture (where the lock screen's box is) that differs between two screenshots."""
    def middle(path):
        data = open(path, "rb").read(); head = re.match(rb"P6\s+(\d+)\s+(\d+)\s+\d+\s", data)
        w, h, px = int(head[1]), int(head[2]), data[head.end():]
        return [px[(y * w + x) * 3:(y * w + x) * 3 + 3] for y in range(h // 6, h // 2, 8) for x in range(w // 4, w * 3 // 4, 8)]
    p, q = middle(a), middle(b)
    return sum(1 for m, n in zip(p, q) if max(abs(m[i] - n[i]) for i in range(3)) > 40) / len(p)


g = Guest()
try:
    g.check("the stock login screen runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 180))
    # a container image has an empty /etc/resolv.conf (podman supplies its own); an installed system has this link
    g.run("[ -s /etc/resolv.conf ] || ln -sf /run/systemd/resolve/stub-resolv.conf /etc/resolv.conf")
    time.sleep(8); g.shot("1-stock-login")
    g.check("something is on the display", brightness(g.out / "1-stock-login.ppm") > 10)
    print(g.run("grep PRETTY /etc/os-release; uname -r; " + QUERY + "; ls /usr/share/wayland-sessions /usr/share/xsessions 2>&1; systemctl --failed --no-legend"))
    g.check("Mesmerize is in the list of sessions", "Name=Mesmerize" in g.run("cat /usr/share/wayland-sessions/cosmic.desktop"))
    g.check("logged in", g.login() > 0)
    g.check("the desktop runs", g.until("pgrep -u kim -af 'cosmic-panel'", "cosmic-panel", 90))
    g.check("it is the Mesmerize compositor", g.until("pgrep -u kim -af cosmic-comp; readlink -f /usr/lib/cosmic-hdr/cosmic-comp", "/opt/mesmerize/usr/lib/cosmic-hdr/cosmic-comp", 20))
    time.sleep(25); g.shot("2-first-login")
    g.check("the desktop draws", brightness(g.out / "2-first-login.ppm") > 10)
    print(g.run("ps -u kim -o pid,etimes,args | grep -E 'cosmic|flux|mesmer' | grep -v grep; " + AS_KIM + "systemctl --user --failed --no-legend"))
    for name in ("cosmic-panel", "cosmic-settings-daemon", "cosmic-bg|cosmic-ext-flux", "mesmer-engine"):
        g.check(f"runs: {name}", g.until(f"pgrep -u kim -f '{name}' > /dev/null && echo yes", "yes", 30))
    # AMD's library: not there, the tool says so; fetched from AMD on the user's yes; intact afterwards
    before = g.run("mesmerize-fsr-setup status; echo status=$?")
    g.check("AMD's library is not in the package", "status=1" in before, before.strip().splitlines()[-1])
    fetched = g.run("mesmerize-fsr-setup install --accept-amd-terms 2>&1 | tail -4; echo status=$?", 240)
    g.check("mesmerize-fsr-setup fetches it from AMD", "status=0" in fetched, fetched.strip()[-300:])
    after = g.run("mesmerize-fsr-setup status; echo status=$?; sha256sum /usr/lib/cosmic-hdr/fsr/amd_fidelityfx_upscaler_vk.dll")
    g.check("it is intact where the desktop looks for it", "status=0" in after and "4a7e895af6e0b615d40a84d59eb8c2b1054ad91cdd0c739567940270d51bdab7" in after)
    # lock, and back in with the password
    sid = g.run("loginctl list-sessions --no-legend | grep -w kim | grep -w seat0 | awk '{print $1}'").strip().split()[0]
    # the lock screen does not set logind's LockedHint (seen 29 Dec 2026: it stays "no" behind a visible lock screen),
    # so the pictures are the judge: the lock screen's box covers the middle, and after the password the desktop is back
    g.shot("2a-before-lock"); g.run(f"loginctl lock-session {sid}"); time.sleep(6); g.shot("2b-locked")
    covered = differ(g.out / "2a-before-lock.ppm", g.out / "2b-locked.ppm")
    g.check("the session locks", covered > 0.08, f"{covered:.0%} of the middle of the screen changed")
    g.type("wrong\n"); time.sleep(6); g.shot("2b-wrong-password")
    still = differ(g.out / "2a-before-lock.ppm", g.out / "2b-wrong-password.ppm")
    g.check("a wrong password does not unlock it", still > 0.08, f"{still:.0%} still covered")
    g.type("test\n"); time.sleep(6); g.shot("2c-unlocked")
    back = differ(g.out / "2a-before-lock.ppm", g.out / "2c-unlocked.ppm")
    g.check("the password unlocks it", back < 0.03, f"{back:.0%} differs from before the lock")
    # Settings opens (the place where a user would look next)
    g.run(AS_KIM + "WAYLAND_DISPLAY=wayland-1 sh -c 'cosmic-settings displays > /tmp/settings.log 2>&1 &'"); time.sleep(12); g.shot("3-settings")
    g.check("Settings runs", g.until("pgrep -u kim -af cosmic-settings$\\|'cosmic-settings displays'", "cosmic-settings", 10))
    # out, the Mesmerize login screen on
    g.run(AS_KIM + "busctl --user call com.system76.CosmicSession /com/system76/CosmicSession com.system76.CosmicSession Exit")
    g.check("the stock login screen is back after the session", g.until("pgrep -af sddm-greeter", "sddm-greeter", 60))
    on = g.run("mesmer-login on; echo status=$?; ls /etc/sddm.conf.d")
    g.check("mesmer-login on", "status=0" in on and "mesmer" in on, on.strip()[-200:])
    g.run("systemctl restart sddm"); g.check("the Mesmerize login screen runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 90))
    time.sleep(20); g.shot("4-mesmerize-login")
    g.check("it draws", brightness(g.out / "4-mesmerize-login.ppm") > 10)
    # really this one: its own compositor runs and it did not hand back to the previous login screen
    own = g.run("pgrep -af 'cosmic-comp|mesmer-login' | grep -v pgrep | head -5; ls /etc/sddm.conf.d/20-mesmer-login.conf 2>&1; journalctl -b --no-pager | grep -c 'Mesmerize login screen did not work'")
    g.check("it is the Mesmerize login screen", "mesmer" in own.split("/etc/sddm.conf.d")[0] and "No such file" not in own and own.strip().endswith("0"), own.strip()[-200:])
    # and its own picture: SDDM shows its built-in screen when the theme cannot be loaded (missing Qt modules on Ubuntu, 29 Dec 2026)
    theme = g.run("journalctl -b --no-pager | grep -a -E 'Fallback to embedded theme|module \"Qt.* is not installed' | tail -4")
    g.check("its theme loaded, not SDDM's built-in one", theme.strip() == "", theme.strip()[-300:])
    g.check("logged in through it", g.login() > 0)
    g.check("the desktop runs again", g.until("pgrep -u kim -af cosmic-panel", "cosmic-panel", 90))
    time.sleep(20); g.shot("5-second-login")
    g.run(AS_KIM + "busctl --user call com.system76.CosmicSession /com/system76/CosmicSession com.system76.CosmicSession Exit"); time.sleep(8)
    # everything removed, on the running computer
    gone = g.run("{ " + REMOVE + "; } > /work/remove.log 2>&1; echo status=$?; " + LIST + " > /tmp/now; diff /root/packages-before.txt /tmp/now | head; echo left:; ls -d /etc/sddm.conf.d/*mesmer* /opt/mesmerize /opt/mesmer-gtk /usr/lib/cosmic-hdr /var/lib/mesmerize /usr/share/mesmer* /usr/share/sddm/themes/mesmer* /usr/share/wayland-sessions/cosmic.desktop /usr/share/icons/Cosmic /usr/bin/cosmic-* 2>/dev/null", 240)
    g.check("removed with one command", "status=0" in gone, gone.strip()[-300:])
    g.check("the packages are those from before the install", "<" not in gone.split("left:")[0] and ">" not in gone.split("left:")[0])
    g.check("nothing of the login screen or AMD's library is left", gone.strip().endswith("left:"), gone.split("left:")[-1].strip())
    g.run("systemctl restart sddm"); g.check("the stock login screen runs again", g.until("pgrep -af sddm-greeter", "sddm-greeter", 90))
    time.sleep(10); g.shot("6-after-removal")
    g.check("it draws", brightness(g.out / "6-after-removal.ppm") > 10)
    print(g.run("systemctl --failed --no-legend; journalctl -b -p 3 --no-pager | tail -30"))
except Exception as error:
    g.check("the test itself", False, repr(error))
finally:
    g.end()
