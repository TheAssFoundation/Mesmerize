#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""One package of the whole desktop for a system that is not Arch: an .rpm (Fedora) or a .deb (Ubuntu).

    pack.py fedora|ubuntu VERSION OUT ARCH_PKGS        (inside that system's build container, see pack.sh)

OUT/pkgs holds the parts compiled in this system (build.sh); ARCH_PKGS is the pkgs folder of the Arch release, of which
only the parts without machine code are taken (artwork, fonts, videos). Result: OUT/mesmerize-desktop-*.rpm or *.deb,
OUT/pack-report.txt.

Where things go. The desktop's files are in /opt/mesmerize/usr, laid out exactly as the Arch package lays them out
in /usr, so the programs are the ones that were tested there. The system finds them through links: a folder that is
the desktop's alone is one link (/usr/lib/cosmic-hdr -> /opt/mesmerize/usr/lib/cosmic-hdr), in a folder shared with
other software every file gets its own (/usr/bin/cosmic-panel -> /opt/mesmerize/usr/bin/cosmic-panel). The few files
the system reads at fixed places and should not follow links for (systemd units, D-Bus and polkit files, the session
entry, the portal's files, /etc) are real files there. Removing the package removes all of it.
Written with AI assistance (Claude)."""
import os, re, shutil, subprocess, sys
from pathlib import Path

SYS, VER, OUT, ARCH = sys.argv[1], sys.argv[2], Path(sys.argv[3]), Path(sys.argv[4])
W = Path('/work/pack'); shutil.rmtree(W, ignore_errors=True)
TREE, ROOT = W / 'tree', W / 'root'; TREE.mkdir(parents=True); ROOT.mkdir()
OPT = 'opt/mesmerize'
report = []


def sh(*a, **k):
    r = subprocess.run(a, text=True, capture_output=True, **k)
    if r.returncode: sys.exit(f'{a[0]} failed: {r.stderr[-2000:]}')
    return r.stdout


# 1. every part, unpacked as Arch would install it
parts = sorted(p for p in (OUT / 'pkgs').glob('*.pkg.tar.zst') if '-debug-' not in p.name)
parts += sorted(p for p in ARCH.iterdir() if '-any.pkg.tar' in p.name and not p.name.startswith('mesmerize-desktop-basics'))
META = ['.PKGINFO', '.BUILDINFO', '.MTREE', '.INSTALL', '.Changelog']
licenses = set()
for p in parts:
    subprocess.run(['bsdtar', '-xpf', str(p), '-C', str(TREE)] + [x for m in META for x in ('--exclude', m)], check=True)
    info = sh('bsdtar', '-xOf', str(p), '.PKGINFO')
    licenses |= set(re.findall(r'^license = (.+)$', info, re.M))
report.append(f'{len(parts)} parts: ' + ' '.join(p.name.split('-x86_64')[0].split('-any')[0] for p in parts))

# not for this system: pacman's hook, the greeter as a display manager (only its lock screen is used)
DROP = ['usr/share/libalpm', 'etc/greetd', 'usr/lib/sysusers.d/cosmic-greeter.conf', 'usr/lib/tmpfiles.d/cosmic-greeter.conf',
        'usr/lib/systemd/system/cosmic-greeter.service', 'usr/lib/systemd/system/cosmic-greeter-daemon.service',
        'usr/share/dbus-1/system.d/com.system76.CosmicGreeter.conf']
for d in DROP:
    t = TREE / d
    if t.is_dir() and not t.is_symlink(): shutil.rmtree(t)
    elif t.exists() or t.is_symlink(): t.unlink()

# 2. real files where the system wants real files, everything else under /opt/mesmerize with links
REAL = ('usr/lib/systemd/', 'usr/share/dbus-1/', 'usr/share/polkit-1/', 'usr/share/wayland-sessions/',
        'usr/share/xdg-desktop-portal/', 'usr/lib/sysusers.d/', 'usr/lib/tmpfiles.d/', 'etc/', 'opt/')
SHARED = {'usr', 'usr/bin', 'usr/lib', 'usr/share'} | {'usr/share/' + d for d in (
    'applications', 'backgrounds', 'sounds', 'fonts', 'sddm', 'sddm/themes', 'thumbnailers', 'metainfo', 'appdata', 'icons',
    'icons/hicolor', 'doc', 'licenses', 'man', 'man/man1', 'zsh', 'zsh/site-functions', 'fish', 'fish/vendor_completions.d',
    'bash-completion', 'bash-completion/completions', 'dconf', 'dconf/profile', 'cosmic', 'glib-2.0', 'glib-2.0/schemas',
    'locale', 'gtk-3.0', 'gtk-4.0', 'themes', 'pixmaps', 'mime', 'mime/packages')}
real, links, clash = [], [], []


def is_real(rel):
    return any(rel.startswith(p) or rel + '/' == p for p in REAL)


def place(rel):
    """rel is a path inside TREE. Folders are walked; a file or link is moved to its place."""
    src = TREE / rel
    if src.is_dir() and not src.is_symlink():
        if rel.startswith('usr/') and not is_real(rel + '/') and rel not in SHARED and not os.path.lexists('/' + rel) \
                and not any(r.startswith(rel + '/') for r in REAL):
            dst = ROOT / OPT / rel; dst.parent.mkdir(parents=True, exist_ok=True); shutil.move(str(src), str(dst))
            link = ROOT / rel; link.parent.mkdir(parents=True, exist_ok=True); os.symlink('/' + OPT + '/' + rel, link); links.append(rel)
            return
        for name in sorted(os.listdir(src)): place(rel + '/' + name if rel else name)
        return
    if is_real(rel) or not rel.startswith('usr/'):
        dst = ROOT / rel; dst.parent.mkdir(parents=True, exist_ok=True); shutil.move(str(src), str(dst)); real.append(rel); return
    dst = ROOT / OPT / rel; dst.parent.mkdir(parents=True, exist_ok=True); shutil.move(str(src), str(dst))
    if os.path.lexists('/' + rel):
        clash.append(rel); return      # this system has a file of that name already (in the build container): its own stays
    link = ROOT / rel; link.parent.mkdir(parents=True, exist_ok=True); os.symlink('/' + OPT + '/' + rel, link); links.append(rel)


place('')
report.append(f'{len(real)} real files in the system, {len(links)} links, {len(clash)} names this system has already: {" ".join(clash[:40])}')
# a link inside the tree that points to an absolute /usr path of ours keeps working through the links above

# 3. what it needs from the system. The last two lines of each list are libraries the programs load while they run
# (the panel ends at once without libwayland-server; the login screen needs Qt's layer shell): no tool finds those.
NEED = {
    'fedora': '''accountsservice acpid adw-gtk3-theme alsa-utils appstream-data bash breeze-icon-theme curl dbus ffmpeg-free flatpak
        fontconfig geoclue2 gstreamer1-plugin-libav gstreamer1-plugins-bad-free gstreamer1-plugins-base gstreamer1-plugins-good
        gtk-layer-shell gtk3 gvfs hicolor-icon-theme iso-codes libnotify NetworkManager nm-connection-editor google-noto-sans-fonts
        pipewire-pulseaudio playerctl polkit pop-icon-theme procps-ng python3 python3-cairo python3-gobject qt6ct
        sound-theme-freedesktop spirv-tools switcheroo-control systemd open-sans-fonts util-linux mesa-dri-drivers
        mesa-vulkan-drivers vulkan-loader wireplumber wl-clipboard xdg-desktop-portal xdg-utils xorg-x11-server-Xwayland fd-find
        libwayland-server libwayland-client libwayland-cursor libwayland-egl libxkbcommon libxkbcommon-x11 libglvnd-egl
        libglvnd-gles mesa-libEGL mesa-libgbm layer-shell-qt qt6-qtvirtualkeyboard qt6-qtsvg''',
    'ubuntu': '''accountsservice acpid adw-gtk-theme alsa-utils appstream bash breeze-icon-theme curl dbus ffmpeg flatpak fontconfig
        geoclue-2.0 gstreamer1.0-libav gstreamer1.0-plugins-bad gstreamer1.0-plugins-base gstreamer1.0-plugins-good
        gir1.2-gtklayershell-0.1 gir1.2-gtk-3.0 gvfs hicolor-icon-theme iso-codes libnotify-bin network-manager
        network-manager-gnome fonts-noto-core pipewire-pulse playerctl polkitd pkexec pop-icon-theme procps python3 python3-cairo
        python3-gi qt6ct sound-theme-freedesktop spirv-tools switcheroo-control systemd fonts-open-sans util-linux
        libgl1-mesa-dri mesa-vulkan-drivers libvulkan1 wireplumber wl-clipboard xdg-desktop-portal xdg-utils xwayland fd-find
        libwayland-server0 libwayland-client0 libwayland-cursor0 libwayland-egl1 libxkbcommon0 libxkbcommon-x11-0 libegl1
        libgles2 libgbm1 layer-shell-qt qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-effects
        qml6-module-qtquick-virtualkeyboard qt6-svg-plugins''',
}[SYS].split()
if SYS == 'fedora':
    known = set(sh('dnf', '-q', 'repoquery', '--qf', '%{name}\n', *NEED).split())
else:
    known = {n for n in NEED if subprocess.run(['apt-cache', 'show', n], capture_output=True).returncode == 0}
missing = [n for n in NEED if n not in known]; need = [n for n in NEED if n in known]
report.append(f'{len(need)} packages named as needed; not in this system\'s repositories and left out: {" ".join(missing) or "none"}')

NOTE = '''Mesmerize is installed. Log out and pick "Mesmerize" in your login screen's list of sessions.
Your other desktops are untouched.

AMD FSR 4 (upscaling of games and video, frame generation) needs AMD's own library, which is not part of
Mesmerize. Run this once as your normal user; it shows AMD's terms, asks, and fetches it from AMD:
    mesmerize-fsr-setup
Without it everything else works and the Auto FSR switches in Settings > Displays stay off.

An offer: the Mesmerize login screen. It puts your wallpaper video and the glass behind the name-and-password
box, in HDR where the screen has it, with the same pointer as the desktop. It is a theme and a small compositor
setup for SDDM, nothing else is changed, and it is off until you say so (SDDM must be your login manager):
    sudo mesmer-login on        back to what you had: sudo mesmer-login off

GTK programs get the desktop's one title bar only inside the Mesmerize session.
Before removing Mesmerize run `mesmer-gtk off` once as your user (it takes back its Flatpak settings).'''
AFTER = '''if command -v gtk-update-icon-cache > /dev/null 2>&1; then gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor 2> /dev/null || :; fi
if command -v update-desktop-database > /dev/null 2>&1; then update-desktop-database -q /usr/share/applications 2> /dev/null || :; fi
if command -v fc-cache > /dev/null 2>&1; then fc-cache -s 2> /dev/null || :; fi
if [ -d /run/systemd/system ]; then systemctl daemon-reload 2> /dev/null || :; fi
'''
INSTALLED = AFTER + '[ -x /usr/bin/mesmer-gtk ] && /usr/bin/mesmer-gtk scan > /dev/null 2>&1 || :\ncat <<\'EOF\'\n' + NOTE + '\nEOF\n'
BEFORE_REMOVAL = '# SDDM must not be left with a theme that is gone\n[ -x /usr/bin/mesmer-login ] && /usr/bin/mesmer-login off > /dev/null 2>&1 || :\n'
REMOVED = AFTER + '''[ ! -f /var/lib/mesmer-gtk/browsers ] || xargs -r -d '\\n' rm -f -- < /var/lib/mesmer-gtk/browsers
rm -rf /var/lib/mesmer-gtk /var/lib/mesmer-login
rm -f /var/lib/mesmerize/fsr/amd_fidelityfx_upscaler_vk.dll /var/lib/mesmerize/fsr/AMD-FidelityFX-SDK-*-license.md
rmdir /var/lib/mesmerize/fsr /var/lib/mesmerize 2> /dev/null || :
echo 'Mesmerize is removed. Settings of yours stay in ~/.config/cosmic and ~/.config/mesmerize; delete them if you like.'
'''
SUMMARY = 'Mesmerize desktop: COSMIC with HDR, glass, Auto FSR 4 and frame generation, widgets, video wallpapers'
TEXT = '''The Mesmerize desktop as one package: its own session in the login screen's list, beside the desktops you have.
Files are in /opt/mesmerize with links from the places the system looks in. First public preview.
AMD's FSR library is not included: run mesmerize-fsr-setup after the install.
Built from the patch series at https://github.com/TheAssFoundation/Mesmerize on COSMIC by System76 and cosmic-hdr by FisiFla.'''
elf = [p for p in (ROOT / OPT).rglob('*') if p.is_file() and not p.is_symlink() and open(p, 'rb').read(4) == b'\x7fELF']
report.append(f'{len(elf)} programs and libraries')
# The package's own libraries (the FSR bridge, the title-bar libraries) are found by the programs that use them, not by
# the system: they are neither offered to other packages nor asked of them.
ownlibs = sorted({p for p in ROOT.rglob('*.so*') if p.is_symlink() or p in elf}, key=str)
ownnames = sorted({p.name.split('.so')[0] for p in ownlibs})
owndirs = sorted({str(p.parent) for p in ownlibs})
report.append(f'{len(ownnames)} libraries of its own: ' + ' '.join(ownnames))

if SYS == 'fedora':
    rel = sh('rpm', '-E', '%{?dist}').strip()
    stock = sh('dnf', '-q', 'repoquery', '--qf', '%{name}\n', 'cosmic-*', 'xdg-desktop-portal-cosmic', 'pop-launcher').split()
    stock = sorted(set(stock) - {'cosmic-config-fedora'})
    files, owned = [], []
    for d, dirs, fs in os.walk(ROOT):
        r = '/' + os.path.relpath(d, ROOT) if d != str(ROOT) else '/'
        for n in list(dirs):
            if os.path.islink(os.path.join(d, n)): fs.append(n); dirs.remove(n)
        if r.startswith('/' + OPT) or r in ('/opt/mesmer-gtk', '/opt/gtk-nocsd'): files.append('%dir "' + r + '"')
        # a folder no package of this system has is this package's: it goes again when the package does
        elif r != '/' and subprocess.run(['rpm', '-qf', r], capture_output=True).returncode: owned.append(r); files.append('%dir "' + r + '"')
        for n in fs: files.append('"' + os.path.join(r, n).replace('%', '%%') + '"')
    spec = W / 'mesmerize-desktop.spec'
    spec.write_text(f'''%global debug_package %{{nil}}
%global __os_install_post %{{nil}}
%global _build_id_links none
%global __provides_exclude_from ^/opt/.*$
%global __requires_exclude ^({'|'.join(n.replace('+', '[+]').replace('.', '[.]') for n in ownnames)})\\.so.*$
Name: mesmerize-desktop
Version: {VER}
Release: 1{rel}
Summary: {SUMMARY}
License: {' AND '.join(sorted(licenses))}
URL: https://github.com/TheAssFoundation/Mesmerize
ExclusiveArch: x86_64
{chr(10).join('Requires: ' + n for n in need)}
Suggests: sddm mpv orca
{chr(10).join('Conflicts: ' + n for n in stock)}
Provides: mesmerize-login = {VER}

%description
{TEXT}

%install
cp -a {ROOT}/. %{{buildroot}}/

%post
{INSTALLED}
%preun
if [ "$1" = 0 ]; then
{BEFORE_REMOVAL}fi

%postun
if [ "$1" = 0 ]; then
{REMOVED}fi

%files
{chr(10).join(files)}
''')
    r = subprocess.run(['rpmbuild', '-bb', '--define', f'_topdir {W}/rpm', '--define', '_binary_payload w3T0.zstdio', str(spec)],
                       text=True, capture_output=True)
    (OUT / 'pack-rpmbuild.log').write_text(r.stdout + r.stderr)
    if r.returncode: print(r.stderr[-3000:]); sys.exit(1)
    made = list((W / 'rpm/RPMS').rglob('*.rpm'))
    report.append('conflicts with Fedora\'s own: ' + ' '.join(stock))
    report.append(f'{len(owned)} folders outside /opt that are its own: ' + ' '.join(owned[:60]))
else:
    codename = sh('sh', '-c', '. /etc/os-release; echo $VERSION_ID').strip()
    d = W / 'shlibs'; (d / 'debian').mkdir(parents=True); (d / 'debian/control').write_text('Source: mesmerize-desktop\n\nPackage: mesmerize-desktop\nArchitecture: amd64\n')
    r = subprocess.run(['dpkg-shlibdeps', '-O', '--ignore-missing-info', '-xmesmerize-desktop'] + [x for e in elf for x in ('-e', str(e))],
                       cwd=d, text=True, capture_output=True, env=dict(os.environ, LD_LIBRARY_PATH=':'.join(owndirs)))
    (OUT / 'pack-shlibdeps.log').write_text(r.stdout + r.stderr)
    if r.returncode: print(r.stderr[-3000:]); sys.exit(1)
    libs = r.stdout.strip().split('=', 1)[1]
    size = sum(p.lstat().st_size for p in ROOT.rglob('*') if not p.is_dir() or p.is_symlink()) // 1024
    D = ROOT / 'DEBIAN'; D.mkdir()
    (D / 'control').write_text(f'''Package: mesmerize-desktop
Version: {VER}-1~ubuntu{codename}
Architecture: amd64
Maintainer: The Ass Foundation <https://github.com/TheAssFoundation/Mesmerize/issues>
Installed-Size: {size}
Depends: {libs}, {', '.join(need)}
Suggests: sddm, mpv, orca
Provides: mesmerize-login
Section: x11
Priority: optional
Homepage: https://github.com/TheAssFoundation/Mesmerize
Description: {SUMMARY}
{chr(10).join(' ' + (l or '.') for l in TEXT.splitlines())}
''')
    (D / 'postinst').write_text('#!/bin/sh\nif [ "$1" = configure ]; then\n' + INSTALLED + 'fi\nexit 0\n')
    (D / 'prerm').write_text('#!/bin/sh\nif [ "$1" = remove ] || [ "$1" = purge ]; then\n' + BEFORE_REMOVAL + 'fi\nexit 0\n')
    (D / 'postrm').write_text('#!/bin/sh\nif [ "$1" = remove ] || [ "$1" = purge ]; then\n' + REMOVED
                                # no Ubuntu package owns /opt, so dpkg takes the emptied folder away with this package: put it back
                                + '[ -d /opt ] || mkdir -m 755 /opt\nfi\nexit 0\n')
    for f in ('postinst', 'prerm', 'postrm'): os.chmod(D / f, 0o755)
    name = W / f'mesmerize-desktop_{VER}-1~ubuntu{codename}_amd64.deb'
    r = subprocess.run(['dpkg-deb', '--root-owner-group', '-Zzstd', '--build', str(ROOT), str(name)], text=True, capture_output=True)
    if r.returncode: print(r.stderr[-3000:]); sys.exit(1)
    made = [name]

for m in made:
    shutil.copy(m, OUT / m.name)
    report.append(f'{m.name} {m.stat().st_size // 2**20} MiB sha256 ' + sh('sha256sum', str(m)).split()[0])
(OUT / 'pack-report.txt').write_text('\n'.join(report) + '\n'); print('\n'.join(report))
