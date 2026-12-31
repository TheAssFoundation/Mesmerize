# SPDX-License-Identifier: GPL-3.0-only
"""A clean Arch with mesmerize-desktop-bin installed: stock login screen, the Mesmerize session, AMD's library by
mesmerize-fsr-setup, the Mesmerize login screen on and off, then everything removed and the stock login screen is back.
Written with AI assistance (Claude)."""
import time
from drive import Guest, brightness

AS_KIM = "runuser -u kim -- env HOME=/home/kim XDG_RUNTIME_DIR=/run/user/1000 "
g = Guest()
try:
    g.check("the stock login screen runs", g.until("pgrep -af sddm-greeter", "sddm-greeter", 180))
    time.sleep(8); g.shot("1-stock-login")
    g.check("something is on the display", brightness(g.out / "1-stock-login.ppm") > 10)
    print(g.run("cat /etc/os-release | head -2; uname -r; pacman -Q mesmerize-desktop-bin mesmerize-login-bin mesa; ls /usr/share/wayland-sessions /usr/share/xsessions 2>&1; systemctl --failed --no-legend"))
    g.check("Mesmerize is in the list of sessions", "Name=Mesmerize" in g.run("cat /usr/share/wayland-sessions/cosmic.desktop"))
    g.check("logged in", g.login() > 0)
    g.check("the desktop runs", g.until("pgrep -u kim -af 'cosmic-panel'", "cosmic-panel", 90))
    g.check("it is the Mesmerize compositor", g.until("pgrep -u kim -af cosmic-comp", "/usr/lib/cosmic-hdr/cosmic-comp", 20))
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
    g.check("logged in through it", g.login() > 0)
    g.check("the desktop runs again", g.until("pgrep -u kim -af cosmic-panel", "cosmic-panel", 90))
    time.sleep(20); g.shot("5-second-login")
    g.run(AS_KIM + "busctl --user call com.system76.CosmicSession /com/system76/CosmicSession com.system76.CosmicSession Exit"); time.sleep(8)
    # everything removed, on the running computer
    gone = g.run("pacman -Rns --noconfirm mesmerize-login-bin mesmerize-desktop-bin > /work/remove.log 2>&1; echo status=$?; pacman -Qq > /tmp/now; diff /root/packages-before.txt /tmp/now | head; echo left:; ls -d /etc/sddm.conf.d/* /usr/lib/cosmic-hdr /var/lib/mesmerize /usr/share/mesmer* /usr/share/sddm/themes/mesmer* /usr/share/wayland-sessions/* /usr/share/icons/Cosmic 2>/dev/null", 240)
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
