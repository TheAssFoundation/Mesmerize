# Mesmerize packages: what each one does

Every package installed on this machine that comes from Mesmerize, with what it does and which commands you can run.
Commands have a man page (`man NAME`) and `--help` where they take options. Packages with no command say so.

## Commands and tools

| Package | What it does | Commands (man page) |
|---|---|---|
| mesmerize-desktop-bin | The desktop: COSMIC with HDR, glass, Auto FSR 4 and frame generation, widgets, video wallpapers, and the COSMIC programs it is built from. | `mesmer-gtk`, `kron-shuffle`, `mesmer-widgets`, `mesmer-monitor` (no man page: its repository's README), `mesmerize-fsr-setup`, `mesmerize-safe-mode`, `start-mesmerize` (the others have man pages). Also `cosmic-*` programs from the COSMIC desktop (their own docs). |
| mesmerize-crate (inside mesmerize-desktop-bin since 1.57) | Runs programs in a box with their own Internet switch, folders and limits (bubblewrap). Its window is Crate Yard; the desktop widget is Crates. | `crate`, `crate-app` (Crate Yard), `crate-restart` (man pages) |
| mesmerize-login-bin | The login screen for SDDM: wallpaper video and glass before you log in. Off until you switch it on. | `mesmer-login` (man page) |
| mesmerize-boot-safety | Keeps a copy of the boot partition in every snapshot, checks each snapshot would start, keeps the previous kernel and a rescue image. | `mesmerize-boot`, `mesmerize-rescue` (man pages) |
| mesmerize-update | Updates the system (packages, AUR, Flatpak) with every step visible. | `mesmerize-update`, `mesmerize-step` (man pages) |
| mesmerize-updater | The window and the panel icon for updates (not in a release yet). | `mesmerize-updater`; `/usr/lib/mesmerize-updater/updaterd decisions` (man page) |
| mesmerize-lbp6030 | Printer driver for Canon LBP6030/6040/6018L laser printers over USB. | `pdftolbp6030`, a CUPS filter run by CUPS, not by you (man page) |
| mesmerize-tuning | Settings for plain Arch: compressed swap in RAM, memory and disk behaviour, NTSYNC, file limits, out-of-memory handling, audio priorities. | none (settings only) |
| mesmerize-desktop-basics | Firewall, disk-health and firmware notifications, the password store for apps; brings Mesmer Mode. | none (background services) |
| mesmer-mode, lib32-mesmer-mode | The game gets the best cores and everybody else gets out of the way, by itself while a game is in front (not in a release yet). Takes the place of gamemode and lib32-gamemode. | `mesmer-mode` (man page), `gamemoderun`; Settings > Games |
| mesmerize-readline | GNU readline with Ctrl+V as the terminal's paste key instead of quoted-insert. | none (library) |
| mesmerize-edid-type7 | EDID patch: reads the CTA-861 Type VII timings for 144 Hz and 288 Hz on HDMI 2.1 TVs. | none (kernel patch) |
| linux-tv-144hz | The Linux 7.4 kernel with the Type VII timing fix for 144 Hz HDMI TVs (unofficial). | none (kernel) |

## Not in the package list yet (on this machine, by hand)

| Program | What it does | Commands (man page) |
|---|---|---|
| mesmerterm | The Mesmerize terminal (COSMIC Terminal changed for Mesmerize), source in `~/projects/MesmerTerm`. | `mesmerterm` (man page) |
| mesmer-view | Shows files like `cat`, with line numbers on a terminal. Your `cat` alias. | `mesmer-view` (man page) |
| flyline | A third-party bash builtin: suggestions, a richer line editor, tutorial. Not written by Mesmerize. | `flyline` (man page, `docs/man/`) |

## Notes

- The man pages are linked into `/usr/local/share/man/man1`. They are not in the packages yet; they go in each package
  at its next build.
- Helper programs run by services, not typed by you (for example `disk-warning`, `firmware-notice`, `notify-users`) have
  no page. Tell us if you want one.
