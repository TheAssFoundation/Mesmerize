# Mesmerize Update, the window

One sentence, one main button, everything technical behind Details. For updates in a terminal there is
[`mesmerize-update`](../mesmerize-update); both install through the same script, `system-upgrade`.

| Part | Runs as | Does |
|---|---|---|
| `updaterd check` | root, in a unit that cannot change the system | asks pacman what it would do, in a copy of its lists; decides the kind; downloads ahead |
| `updaterd install FINGERPRINT` | root, in a unit nothing ends half way | installs exactly the set that was checked, then looks what is really in |
| `updaterd finish` | root, at start, before the desktop | finishes an installation the power cut off, from the files already fetched |
| `updater-request` | root, through pkexec | the only door: `check`, `install FINGERPRINT`, `install-other FINGERPRINT` |
| `mesmerize-updater` | the person | the window, the icon (`--tray`); reads records in `/var/lib/mesmerize-updater`, never holds anything an update needs |

## The kinds

The whole set from Arch is judged at once. **Routine**: nothing special. **Needs a restart**: kernel, graphics, glibc, systemd, the
desktop. **Needs you**: the Arch news ask for something by hand about a program that is installed here, a chosen program
would go, a source that is not Arch's, an unknown signing key, no space, a program that is in the way, or any question
of pacman's that is not in the list of `core/src/pacman.rs`. Apps from Flatpak and programs from the AUR belong to the person, not to the system; they are looked up
and updated in the person's own session. AUR programs always wait for a click, and do not hold up the rest.

Nothing installs itself yet. `updaterd decisions` shows what would have, beside what pacman's log says was installed.

## Decisions worth knowing

- **pacman is asked, libalpm is not linked.** A program linked to it stops starting when pacman gets a new library version.
- **No own program on the bus.** pkexec and systemd's units do the same with less that could be attacked.
- The lists that were checked become pacman's lists for the installation, so it needs no network and cannot decide differently.
  If nothing was installed, the old lists come back: a later `pacman -S` is no partial upgrade.
- "Nothing is broken" is said only after comparing what is installed with what was there.
- After a power cut the programs that were in already are installed once more with the rest: pacman's closing steps, the
  boot image above all, were never done for them. This happens at the next start without a click: in a test the cut hit
  glib2, and pkexec, which a click needs, could not start any more. If pacman itself is what broke, or it fails three
  times, the copy from before the update in the boot menu is the way back. If something was exchanged that runs since the
  start, the computer starts once more before the login (without that, 1 of 5 logins failed in the test). It is the only
  restart nobody clicked, and it does not happen when the boot image could not be built.
- pacman's lock is respected. One from before the computer was switched on is cleared, no other. (Older than both the mark
  made at every start and what the system says about it now, because the clock may be set right in between.)

## Tests

`cargo test` (among others: no sentence uses a technical word), `tests/scenarios.py` (the real pacman and the real
`system-upgrade` in a folder), `tests/desktop/run.sh` (pictures of every state, simulated records;
`CLIENT=tray.sh`: the icon in the real panel, the notice, both clicks), `tests/system/run.sh` (a whole Arch in a
virtual machine: what a normal user may not do, the power going at five different moments, switching off in the middle).

GPL-3.0-only. Written with AI assistance (Claude). Uses [libcosmic](https://github.com/pop-os/libcosmic) (MPL-2.0) and
[ksni](https://github.com/iovxw/ksni) (Unlicense). The terminal version builds on
[arch-update](https://github.com/Antiz96/arch-update) by Robin Candau and contributors (GPL-3.0-or-later).
