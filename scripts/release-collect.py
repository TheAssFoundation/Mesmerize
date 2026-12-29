#!/usr/bin/env python3
"""REL29: gather the built package files of the public desktop (packaging/release/desktop.list) and examine them.

For every name the file of the version that is INSTALLED on this machine is taken (that is the desktop the owner runs),
from /srv/mesmerize or dist-local; a few names are replaced by their plain-x86-64 rebuilds (SWAP). Nothing is built here.
Writes OUT/pkgs/*.pkg.tar.zst (links), OUT/manifest.json and prints what stands in the way of publishing:
files that are missing, AMD's library, the owner's name or home folder inside a file, packages built before plain flags.
    python3 scripts/release-collect.py dist-local/release/2026.12.29

MZ_PARTS=FOLDER: take every part from the package files in that folder instead (by the name inside each file, or a
name it provides). For a computer that has the one package installed and none of the separate ones (scripts/desktop-local.sh)."""
import collections, glob, json, os, re, subprocess, sys, time
from pathlib import Path
M = Path(__file__).resolve().parents[1]; OUT = Path(sys.argv[1]); (OUT / 'pkgs').mkdir(parents=True, exist_ok=True)
for old in (OUT / 'pkgs').iterdir(): old.unlink()  # a name taken off the list must not stay behind
SWAP = {'cosmic-ext-applet-clippy-land': 'dist-local/mesmerize-clippy-land-2.0.0-3/cosmic-ext-applet-clippy-land-2.0.0-3-x86_64.pkg.tar.zst',
        'gtk-nocsd-git': 'dist-local/mesmerize-gtk-nocsd-r360.5e933b8-1/mesmerize-gtk-nocsd-r360.5e933b8-1-x86_64.pkg.tar.zst',
        'mesmerize-libdisplay-info3': 'dist-local/mesmerize-libdisplay-info3-0.3.0-2/mesmerize-libdisplay-info3-0.3.0-2-x86_64.pkg.tar.zst',
        'mesmerize-auto-fsr': 'dist-local/mesmerize-auto-fsr-0.5.0-1/mesmerize-auto-fsr-0.5.0-1-x86_64.pkg.tar.zst',
        'eww': 'dist-local/mesmerize-eww-0.6.0-1/mesmerize-eww-0.6.0-1-x86_64.pkg.tar.zst'}
PLAIN_SINCE = time.mktime(time.strptime('2026-12-25 13:34', '%Y-%m-%d %H:%M'))
DATA_ONLY = {'mesmerize-icon-theme', 'mesmerize-theme-bundles', 'mesmerize-wallpapers'}      # no machine code in them (checked below)
names = [(l.split()[0], 'optional' in l.split()[1:]) for l in (M / 'packaging/release/desktop.list').read_text().splitlines() if l.strip() and not l.startswith('#')]
names.append(('eww', False))


def sh(*a, **k):
    return subprocess.run(a, capture_output=True, text=True, **k)


PARTS = {}
if os.environ.get('MZ_PARTS'):
    for f in sorted(Path(os.environ['MZ_PARTS']).iterdir()):
        info = sh('bsdtar', '-xOf', str(f), '.PKGINFO').stdout
        for k in re.findall(r'^pkgname = (.+)$', info, re.M) + [re.split('[<>=]', x)[0] for x in re.findall(r'^provides = (.+)$', info, re.M)]:
            PARTS.setdefault(k, f)


def find(n):
    if PARTS:
        return PARTS.get(n) or PARTS.get({'gtk-nocsd-git': 'mesmerize-gtk-nocsd', 'eww': 'mesmerize-eww'}.get(n))
    if n in SWAP:
        return M / SWAP[n] if (M / SWAP[n]).exists() else None
    v = sh('pacman', '-Q', n).stdout.split()[1]
    for pat in (f'/srv/mesmerize/{n}-{v}-*.pkg.tar.zst', str(M / f'dist-local/*/{n}-{v}-*.pkg.tar.zst'), str(M / f'dist-local/*/{n}-{v}-*.pkg.tar')):
        g = sorted(glob.glob(pat))
        if g:
            return Path(g[0])
    return None


manifest, problems = {}, []
for n, optional in names:
    f = find(n)
    if f is None:
        problems.append(f'{n}: no built file of the installed version found'); continue
    info = collections.defaultdict(list)
    for l in sh('bsdtar', '-xOf', str(f), '.PKGINFO').stdout.splitlines():
        if ' = ' in l:
            k, x = l.split(' = ', 1); info[k].append(x)
    files = [l for l in sh('bsdtar', '-tf', str(f)).stdout.splitlines() if not l.startswith('.') and not l.endswith('/')]
    link = OUT / 'pkgs' / f.name.replace(':', '_')
    if link.is_symlink() or link.exists():
        link.unlink()
    link.symlink_to(f.resolve())
    # what must not be in it
    scan = subprocess.run(f"bsdtar -xOf '{f}' --exclude '.BUILDINFO' --exclude '.MTREE' --exclude '.PKGINFO' --exclude '.INSTALL' | grep -a -c -E '/home/gamer|This program cannot be run in DOS mode' ", shell=True, capture_output=True, text=True).stdout.strip()
    home = subprocess.run(f"bsdtar -xOf '{f}' --exclude '.BUILDINFO' --exclude '.MTREE' --exclude '.PKGINFO' --exclude '.INSTALL' | grep -a -o -E '/home/gamer[^\\x00\"]{{0,60}}' | sort | uniq -c | sort -rn | head -3", shell=True, capture_output=True, text=True, errors='replace').stdout.strip()
    regular = {l.split()[-1] for l in sh('bsdtar', '-tvf', str(f)).stdout.splitlines() if l.startswith('-')}
    dll = [x for x in files if x.lower().endswith(('.dll', '.exe')) and x in regular]      # a link to where AMD's file will be is no library
    elf = int(subprocess.run(f"bsdtar -xOf '{f}' --exclude '.BUILDINFO' --exclude '.MTREE' --exclude '.PKGINFO' --exclude '.INSTALL' | grep -a -c $'\\x7fELF'", shell=True, capture_output=True, text=True).stdout.strip() or 0)
    built = int(info['builddate'][0])
    if home:
        problems.append(f'{n}: the owner\'s home folder is named inside: ' + ' | '.join(' '.join(l.split()) for l in home.splitlines())[:200])
    if dll:
        problems.append(f'{n}: Windows libraries inside: {dll}')
    if built < PLAIN_SINCE and (elf or n not in DATA_ONLY):
        problems.append(f'{n}: built {time.strftime("%d %b %H:%M", time.localtime(built))}, before the plain x86-64 flags, and has machine code')
    manifest[n] = dict(file=link.name, source=str(f), version=info['pkgver'][0], optional=optional, size=f.stat().st_size, built=built, files=len(files),
                       depend=info['depend'], provides=info['provides'], conflict=info['conflict'], replaces=info['replaces'], install='.INSTALL' in sh('bsdtar', '-tf', str(f)).stdout.split(),
                       sha256=sh('sha256sum', str(f)).stdout.split()[0], license=info['license'])
(OUT / 'manifest.json').write_text(json.dumps(manifest, indent=1, sort_keys=True))
dup = collections.Counter()
for n, m in manifest.items():
    for x in sh('bsdtar', '-tf', m['source']).stdout.splitlines():
        if not x.startswith('.') and not x.endswith('/'):
            dup[x] += 1
clash = [x for x, c in dup.items() if c > 1]
if clash:
    problems.append(f'{len(clash)} files are in more than one package: {clash[:5]}')
print(f"{len(manifest)} of {len(names)} packages, {sum(m['size'] for m in manifest.values()) / 2**20:.0f} MiB, {sum(m['files'] for m in manifest.values())} files")
print('\n'.join('PROBLEM ' + p for p in problems) or 'no problems found')
sys.exit(1 if problems else 0)
