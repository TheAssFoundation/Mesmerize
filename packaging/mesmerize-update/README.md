# mesmerize-update: no silent steps

`mesmerize-step` runs one command as one visible line. `mesmerize-update` is [arch-update](https://github.com/Antiz96/arch-update)
(Robin Candau and contributors, GPL-3.0-or-later, unchanged and not copied) with that line around everything that takes time.

    mesmerize-update             update, every step visible
    mesmerize-update --verbose   the same with the raw output of every step
    mesmerize-update --mirrors   look for the fastest mirrors first, however recent the list is

For a window with plain words instead of a terminal see [`mesmerize-updater`](../mesmerize-updater). It installs through
`system-upgrade` of this package and reads `mesmerize-step --events`.

After the next login `arch-update`, its menu entry, its tray icon and the notifications do the same and are called
"Mesmerize Update": `/etc/profile.d/mesmerize-update.sh` for shells, `/usr/lib/environment.d/60-mesmerize-update.conf` for what
systemd starts, `/usr/local/share/applications/arch-update*.desktop` in front of the original entries. `tests/tray.py`
clicks the real tray icon on a private bus.

## Using the wrapper in a script

    mesmerize-step "Rebuilding the boot image" -- mkinitcpio -P
    mesmerize-step --limit 15 --on-limit "keeping the old list" "Finding the fastest mirrors" -- reflector ...
    names=$(mesmerize-step --capture "Reading the list" -- some-command)

A long script can name its own lines: run it under `--stages build` and print `mesmerize-step: What happens now`.

Scripts in the Mesmerize repository call `scripts/step`, a link to the same file. `mesmerize-step --help` has all options.

What it promises:

- The spinner turns only while the command's process exists. A command that ended is reported at once, a stopped one is called paused.
- A failure prints the whole output and the exit status is passed on. The output is always in a log
  (`~/.local/state/mesmerize/logs`, for root `/var/log/mesmerize`; kept for 30 days).
- pacman reports success even when the boot image could not be built. Here that line says "finished with errors", the
  output is shown, and the exit status is 1, so the updater does not go on to offer a restart.
- A question stops the spinner and is shown with the output that led to it.
- Without a terminal: plain start and end lines.
- From the first package being installed until pacman's last hook, Ctrl+C, a closed window and even a killed wrapper do
  not reach pacman. There is no time limit on that part.

## The update

`update-lib/` has two files that arch-update reads instead of its own (`ARCH_UPDATE_LIBDIR` is its own setting); they read
arch-update's files and then put functions in front of the slow commands. `system-upgrade` is the part that runs as root:

1. mirrors, when neither the weekly timer nor an update looked for them within 7 days: at most 15 seconds, otherwise the old list stays
2. a snapshot, when snapper is set up and no pacman hook (snap-pac) makes one
3. `pacman -Syu`, one line per phase

Limits: pacman's questions appear in English, because its phases are recognised by its English messages. A question
in a form nobody foresaw, from a program of another user, is shown beside the spinner instead of stopping it.

## What it leaves as it is

An update ends with a short list of what it did not change and why (`update-lib/left-alone`): packages newer than the repository,
packages that no repository and not the AUR has, AUR packages marked as out of date or without anyone looking after them, and
every check that could not be finished (the AUR helper says these, arch-update throws them away). Nothing to say: no list.

## Tests

`tests/test.py` (runs when the package is built) checks the wrapper on private terminals. `tests/record.py` runs any command on a
private terminal and lists every gap without output. `tests/update.sh` checks mirrors and snapshot with stand-in programs.
