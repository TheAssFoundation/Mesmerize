Debugging COSMIC
================

An assortment of useful tools and settings for debugging COSMIC.

## Mesmerize: check after every installed build

After installing a build and rebooting (or logging out and in), check what went wrong since this boot:

```
journalctl -b -p 3
```

`-b` limits it to the current boot (`-b -1` is the boot before), `-p 3` hides everything below an error.
No `sudo` is needed for the desktop's admin user. A build is not called healthy before this has been read
and every new line explained; compare against `-b -1` to tell new lines from old ones.

`scripts/boot-errors.py` keeps a record of those lines across boots
(`~/.local/state/mesmerize/boot-check/errors.json`): each kind of line with when it was first and last seen
and in how many boots, so a run says which lines are NEW and which keep coming back, and groups them by the
unit or scope they came from. A line that returns under several programs usually points at what runs or
feeds them, not at the program named in the line. `--all` records every boot the journal still has.

`scripts/boot-check.sh` runs both and adds what they cannot show: the state of every supervised
session service from the recovery ledger (`~/.local/state/mesmerize/recovery/ledger.json`), failed units,
units systemd dropped to break an ordering cycle, and core dumps since boot.

## Logs
Cosmic-comp, cosmic-panel, and other components log to `stderr`, as well as journald (if present).

## Wayland and X11 Protocols

Run clients with `WAYLAND_DEBUG=1` to see what wayland calls are made. `xtrace -n <command>` can be used to see what X calls an X11 client is making.

## XWayland

A tool like `xprop` can be used to determine if an application is running in XWayland. If `xprop` is unable to select a window, it is a native Wayland window.

## Performance

`sudo perf top` can be used to see what functions, across all processes, are using the most CPU time. The `-p` argument can be used to restrict this to a single process. The output is more useful for executables with debug symbols.

`cosmic-comp` integrates Tracy for profiling. It can be built with `cargo build --features profile-with-tracy --profile fastdebug`, then the Tracy client can connect from the same system or a different one

## Graphics drivers
`eglinfo` and `vulkaninfo` indicate what graphics cards and drivers are in use for hardware-accelerated rendering.

On systems with NVIDIA graphics, `nvidia-smi` has information about the GPU and driver.

## DRM
The Linux DRM subsystem handles graphics cards and display controllers.

`drm_info` prints information about the outputs, planes, etc. associated with each GPU and their properties. The output of this command can be useful for understanding display related issues.

https://gitlab.freedesktop.org/wlroots/wlroots/-/wikis/DRM-Debugging documents how to configure DRM to enable additional logging, which can be useful for understanding some DRM driver issues.

## Frozen desktop

If the desktop is frozen and `ctrl+alt+f*` don't work to change to a TTY, [the magic SysRq key](https://www.kernel.org/doc/html/latest/admin-guide/sysrq.html) with `r` can be used to switch input into raw mode, so the kernel will handle the tty switch key binding. `/etc/sysctl.conf` or `/etc/sysctl.d` may need to be edited first to set `kernel.sysrq=1` or another value that allows this command.

It is also possible to connect over `ssh` from another computer.

Then `pidof cosmic-comp` can be used to get the PID of the compositor. Then it is possible to investigate further with tools like `gdb`, using `sudo gdb` and then `attach <pid>`.

## Tests run offscreen

Nothing a test starts may appear on the desktop or take the focus. `nested-settings-test.sh` (in the patched cosmic-hdr
source, `packaging/arch-mesmerize/`) therefore runs its private session on an invisible host by default: `NESTED_HOST=headless`,
[cage](https://github.com/cage-kiosk/cage) on wlroots' headless backend, drawing on the GPU. `HEADLESS` names the script that
starts the host. It gets the name of a file, writes the host's Wayland socket to it and its child's process id to the same
name with `.pid`; stopping that process ends the host.

`NESTED_HOST=winit` and `xwayland` open a window on the desktop. They refuse to run without `NESTED_ON_SCREEN=1`, which is only
for tests that need the real screen (some of the HDR ones), after asking whoever sits in front of it.

## A throwaway guest

`scripts/guest-run.sh GUEST_SCRIPT OUTDIR [FILE...]` boots a KVM guest that sees this computer's `/usr` read-only and runs
the script as its first program, as root, without network. Use it for anything that must not touch the real system or
needs root to try: a printer driver, a service, a kernel interface. It takes a few seconds and leaves nothing behind.
The header of the script lists what it needs and its limits (files only root may read are not visible in the guest; how
to get a writable `/usr`). Example: `packaging/mesmerize-canon-lbp/guest-test.sh`, the Canon driver printing into a file.
The compositor on a virtual display driver has its own, older script: `tools/kms-guest-test.sh` in the cosmic-hdr source.
