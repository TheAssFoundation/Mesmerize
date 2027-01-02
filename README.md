
<p align="center"><img src="packaging/mesmerize-branding/icons/mesmerize-logo.png" width="280" alt="The Mesmerize logo: a four-lobed dish of green frosted glass"></p>

# Mesmerize

**Version:** development snapshot of 24 December 2026 ([milestone](#milestone-24-december-2026)), based on [COSMIC Epoch 

**An independent, Rust-first Linux desktop project by The Ass Foundation.**

Mesmerize is an experimental desktop environment built on the foundations of System76's COSMIC, with a focus on visual cohesion, intelligent automation, modern graphics technologies and a consistently smooth user experience.

The objective is simple: make the Linux desktop feel like one thoughtfully designed system rather than a collection of loosely connected applications, services and configuration utilities.

## Design philosophy

- **Cohesion first.** Every component should feel like it belongs to the same desktop.
- **Rust-first development.** Favor memory safety, maintainability and modern systems programming.
- **Intelligent defaults.** The desktop should configure itself wherever reasonably possible.
- **Simple by default, deeply customizable by choice.**
- **Performance without unnecessary complexity.**
- **Evidence-driven engineering.** Test behavior, investigate failures and verify improvements.
- **No unnecessary duplication.** Fix architectural problems at their source rather than accumulating workarounds.

And, naturally, Rust up the butt.

## Development areas

| Component | Purpose |
|---|---|
| Mesmerize Compositor | Wayland composition, HDR, adaptive synchronization, input handling and display scaling |
| Mesmer Glass | Unified material and appearance system with experimental optical effects |
| [Mesmer Widgets](https://github.com/TheAssFoundation/mesmer-widgets) | Desktop widgets you drag, resize and set up with the mouse; a repository of its own. Its engine is [eww](https://github.com/elkowar/eww) by ElKowar and contributors (MIT) |
| [Mesmer Monitor](https://github.com/TheAssFoundation/mesmer-monitor) | System monitor in the colours of the desktop, with an emergency stop for programs; a repository of its own. Its Programs page is built on [cosmic-monitor](https://github.com/pop-os/cosmic-monitor) by Jeremy Soller, System76 and contributors (GPL-3.0-only) |
| MesmerTerm | Native terminal experience with improved usability and development workflows |
| Ingress | Integrated application discovery and launching |
| Kron Shuffle | Automated live wallpaper management |
| Application Appearance | Coordinated native, GTK and Qt application theming |

These components are at different stages of development. Not all are included in the current public repository.

## Graphics and display technology

Mesmerize prioritizes modern Linux graphics technologies:

- Native Wayland operation.
- HDR10 display support.
- FSR 4 and frame generation for fullscreen games and video, run by the desktop itself ([Auto FSR](#auto-fsr)).
- Variable refresh rate and adaptive synchronization.
- High-refresh-rate desktop presentation.
- Consistent fractional scaling.
- Vulkan gaming compatibility.
- Native HDR gaming workflows.
- Experimental GPU-driven desktop materials.
- Animated and video wallpapers.

Development includes real hardware testing, compositor regression testing and investigation of rendering and frame-pacing issues.

## Auto FSR

Pick a resolution below your screen's in a game, and the desktop enlarges the picture with AMD FSR 4 instead of stretching it. The game does not have to support FSR. Switches are in **Settings > Displays > Auto FSR** and are off by default.

- **Games and video, fullscreen only.** The rest of the desktop is drawn at full size.
- **The resolution you pick is the quality setting.** On a 4K screen 2560x1440 equals FSR's "Quality", 1920x1080 "Performance" and 1280x720 "Ultra Performance".
- **Frame generation** is a switch of its own, for games that cannot keep up with the screen and for films (24 pictures a second fill 60, 120 or 144). It is made by Mesmerize, not AMD, and works from the finished picture.

| Graphics card | State |
|---|---|
| Radeon RX 9000 | tested on an RX 9070 XT |
| Radeon RX 7000 and 6000 | expected to work, not tested |
| NVIDIA, Intel Arc, older Radeon | built to work, **not tested on a real card yet** |
| Integrated graphics | as above; many will be too slow, and Settings then says so |

On an RX 9070 XT it takes about 6 ms of the card for each picture from 1080p to 4K. Other cards take longer. A game with FSR 4 of its own looks better with that.

**Have one of the untested cards? Please try it and [tell us](https://github.com/TheAssFoundation/Mesmerize/issues)** the card, the driver and what the Auto FSR page says.

AMD's library is not part of Mesmerize; `mesmerize-fsr-setup` fetches it from AMD. How it works: [AUTO-FSR.md](auto-fsr/docs/AUTO-FSR.md). Test results: [FINDINGS.md](auto-fsr/docs/FINDINGS.md).

## Mesmer Glass

Mesmer Glass is an experimental unified material system intended to bring consistent appearance and optical effects across the desktop.

Research and development include:

- Translucency and frosted glass.
- Refraction and chromatic dispersion.
- Adjustable optical depth.
- Layered lenses.
- Procedural mineral-inspired materials.
- Coordinated foreground contrast.
- Shared appearance parameters across native applications and desktop surfaces.

The long-term objective is a single authoritative material system, rather than independently implemented visual effects scattered across applications.

## MesmerWidget

A desktop widget system designed around simplicity, flexibility and automatic appearance integration.

Planned capabilities include:

- Clocks, calendars and weather.
- Hardware and system monitoring.
- Multimedia controls.
- Wallpaper management.
- Development and research dashboards.
- Standalone and grouped widgets.
- Desktop editing, movement, resizing and locking.
- Automatic theme and material inheritance.

Users should be able to create elaborate customized desktops without making the default experience unnecessarily complicated.

## Application cohesion

Mesmerize aims to coordinate application appearance across native applications, GTK and Qt.

Changing the desktop theme should automatically update relevant appearance settings, including colors, contrast and compatible application styles.

Advanced overrides should remain available without forcing ordinary users to understand the underlying toolkit architecture.

## Gaming

Gaming is a central part of the development and testing process.

Mesmerize targets a modern Linux gaming experience with native HDR, adaptive synchronization, high-refresh-rate presentation and compatibility with Steam, Proton and Vulkan applications.

The goal is to minimize unnecessary per-game configuration and additional desktop compatibility layers wherever practical.

## Development methodology

Mesmerize is developed through iterative experimentation, real-world use and regression testing.

The project emphasizes:

- Root-cause investigation.
- Reproducible test cases.
- Independent verification where appropriate.
- Persistent development evidence.
- Explicit reporting of unresolved issues.
- Preservation of known-good configurations.
- Architectural simplification over accumulating patches.

AI-assisted development is an intentional part of the engineering workflow. Architectural direction, acceptance criteria and real-world evaluation remain under human control.

## Current status

**Active experimental development.**

Mesmerize is being used and tested as the maintainer's daily desktop environment. However, the public repository currently represents only part of the ongoing development work.

Some components, patches, integration work and experimental features remain unpublished or under qualification.

This is not yet a production-ready general-purpose release.

### Milestone: 24 December 2026

Running as the maintainer's daily session on COSMIC Epoch 1.12.0, built from the packages under [`packaging/`](packaging):

| Package | Version | What it adds |
|---|---|---|
| `mesmerize-cosmic-session` | 1:1.12.0.mz6 | One login entry, "Mesmerize", which uses the HDR-capable compositor when it is installed. Process recovery: the session supervises its components by policy (restart budgets, quarantine, health, a recovery ledger, a switch in Settings). [Policy](docs/architecture/process-recovery.md), [audit and test status](docs/architecture/process-ownership.md) |
| `mesmerize-switcher` | 0.1.0 | Alt+Tab and Super+Tab: the open windows as a carousel of live preview cards in the middle of the screen, minimized ones and other workspaces included. It does nothing else. [Source](packaging/mesmerize-switcher) |
| `mesmerize-menu` | 0.1.0 | The app launcher on the Super key, the dock and the panel: a searchable grid you can resize by dragging its border. Middle click starts a program in a box (Crate), right click has its Internet switch. It replaces the COSMIC app library and launcher. [Source](packaging/mesmerize-menu) |
| `mesmerize-crate` | 0.1.0 | Crate: run a program in a box ([bubblewrap](https://github.com/containers/bubblewrap)) with its own Internet switch, folders and limits. Crate Yard is its window, Crates the desktop widget; drop a program on either to box it. [Source](packaging/mesmerize-crate) |
| `mesmerize-cosmic-hdr` | 1.12.0+hdr1.mz40 | HDR compositor (cosmic-hdr) with VRR pacing, Automatic VRR, a compositor crash fix, the Mineral Glass lens (it follows the outline of the window) and 44 materials (labradorite with its live sweep; 23 of the stones drawn once into textures) on blurred surfaces and behind desktop widgets (tinted and shadowed like other glass), one shadow setting for glass and windows, a Mineral Kite pointer made of the chosen material, optional Auto HDR for SDR games and video, frame pacing for games and players (fifo, commit timing), browser tabs that follow the pointer when dragged out, one VSync switch that holds every program at the display's refresh rate, the Appearance settings, the Process protection page and a display scale dropdown. [Patches](packaging/mesmerize-cosmic-hdr) |
| `mesmerize-cosmic-settings-daemon` | 1:1.12.0.mz4 | GTK, KDE and Qt apps follow the COSMIC theme (mz4 sources: [not yet reproducible from this repository](packaging/mesmerize-cosmic-settings-daemon/mz4-local)) |
| `mesmerize-cosmic-applets` | 1:1.12.0.mz1 | Taskbar (app list): window previews open when the pointer rests on an icon, as in KDE. [Patch](packaging/mesmerize-cosmic-applets) |
| `mesmerize-cosmic-files` | 1:1.12.0.mz9 | Buttons for grid, list and sort in the header; deletes the oldest trash for good when a drive has less than 10 % free (Settings > Trash: how much, or off). Text files open in the text editor whatever their name ends in (.bak, .old, none); "Open with" can remember the choice; Live wallpaper menu on the desktop, with how often each video plays; "Copy path" always in the right-click menu; desktop icons no longer crash when the display scale changes |
| `cosmic-ext-flux-git` ([recipe](packaging/mesmerize-cosmic-ext-flux)) | 3.1.1.r34.cc9897d-11 | Flux video wallpaper: no crash on a display scale change, cross-fade (0.5 s) from the first frame of the new video, drawn per video frame instead of per display refresh; the applet's popup is glass |
| [`mesmerize-videos`](packaging/mesmerize-videos) | 1.0.0 | Six looping 4K wallpaper videos made for this desktop ([sources](videos)) and Kron Shuffle, which plays each a few times and goes on |
| [`mesmerize-auto-fsr`](packaging/mesmerize-auto-fsr) | 0.5.0 | [FSR 4](#auto-fsr) for fullscreen games and video, and frame generation, run by the compositor |
| [`mesmer-gtk`](packaging/mesmer-gtk) | 0.1.2 | One title bar, colours and glass for GTK programs |
| `mesmerize-cosmic-terminal`, `mesmerize-readline` | 1:1.12.0.mz3, 8.3.6.mz1 | Desktop clipboard keys in the terminal; numbered command output |
| [`mesmerize-update`](packaging/mesmerize-update) | 0.3.0 | Updates with every step visible: arch-update (unchanged) with a line, a spinner and the seconds for everything that takes time; also the wrapper all Mesmerize scripts use |
| [`mesmerize-updater`](packaging/mesmerize-updater) | 0.1.0 | Updates in a window, in plain words, with an icon in the panel; finishes an update the power cut off. Arch only, not in a release yet |
| [`mesmer-mode`](packaging/mesmer-mode) | 0.1.0 | The game gets the cores with the big cache and everybody else the others, by itself while a game is in front; takes the place of GameMode. With a compile running, a game went from 62 to 216 fps ([numbers](packaging/mesmer-mode#is-it-worth-it)). Not in a release yet |
| [`mesmerize-desktop-basics`](packaging/mesmerize-desktop-basics) | 0.1.3 | Firewall (nothing from outside but Steam streaming on the home network), warnings about failing disks, news about firmware updates (never installed by itself), a password store for apps, Mesmer Mode |
| [`mesmerize-canon-lbp`](packaging/mesmerize-canon-lbp) | 5.10 | Recipe for Canon's LBP printer driver, fetched from Canon |
| [`mesmerize-lbp6030`](packaging/mesmerize-lbp6030) | 0.1.0 | Open driver for the Canon LBP6030/6040/6018L over USB, built on [lbp6030-printer-app](https://github.com/juliusneu/lbp6030-printer-app) by juliusneu (MIT) |

After every installed build the session is checked with [`scripts/boot-check.sh`](scripts/boot-check.sh) ([method](docs/DEBUGGING.md)).
Not built yet: an installer.

There is no artificial release deadline. Features will be integrated and published as they become sufficiently coherent, stable and reproducible.

## Related projects

Mesmerize is part of a broader collection of independent research and software development projects maintained by The Ass Foundation.

- **Kernel Foundry / Anvil** — Experimental compiler-guided C-to-Rust kernel conversion and deterministic verification.
- **AssCode** — AI-assisted development infrastructure with persistent project context and evidence-driven workflows.
- **ASSMAN** — Experimental Unreal Engine game development and Linux graphics research.
- **Mesmer Glass** — Procedural materials and desktop appearance research.

These projects remain independently developed and qualified.

## Building and installation

### Install the built desktop (first public preview)

**Arch Linux** (and systems built on it), from the AUR: [`mesmerize-desktop-bin`](https://aur.archlinux.org/packages/mesmerize-desktop-bin).

```
yay -S mesmerize-desktop-bin        # or: git clone https://aur.archlinux.org/mesmerize-desktop-bin.git && cd mesmerize-desktop-bin && makepkg -si
mesmerize-fsr-setup                 # once, as your user: AMD's FSR library, see below
```

Then log out and pick **Mesmerize** in your login screen's list of sessions. GNOME, KDE and other desktops stay as they are; stock COSMIC packages are replaced while Mesmerize is installed. Remove it with `sudo pacman -Rns mesmerize-desktop-bin` (run `mesmer-gtk off` as your user first).

- The recipe compiles nothing: it fetches the packages of one [release](https://github.com/TheAssFoundation/Mesmerize/releases) (built for plain x86-64 from the patch series in `packaging/`), checks every one against its SHA-256 and installs them as one package. It holds the desktop only: no kernel, no boot or tuning changes.
- **AMD FSR 4** (upscaling and frame generation for games and fullscreen video) needs AMD's own library. It is not part of Mesmerize and not in anything published here: `mesmerize-fsr-setup` shows AMD's licence, asks, fetches the file from AMD's FidelityFX SDK repository and checks it. Without it everything else works and the Auto FSR switches stay off.
- **The Mesmerize login screen** is an offer, never switched on by itself: your wallpaper video and the glass behind the name-and-password box, in HDR where the screen has it. Install `mesmerize-login-bin` (the second package of the same recipe), then `sudo mesmer-login on`; `sudo mesmer-login off` puts back exactly what was there. It needs SDDM as the login manager.
- Tested before publishing in a clean Arch virtual machine: install, login, AMD's library, the login screen on, removal (`packaging/release/tests/arch-guest.sh`). A virtual machine has no HDR screen and no AMD graphics card: those parts are tested on the maintainer's own computer only.

**Fedora 45**, one package from the [release](https://github.com/TheAssFoundation/Mesmerize/releases/tag/mesmerize-2026.12.29) (not in any repository, so updates are a new download):

```
curl -LO https://github.com/TheAssFoundation/Mesmerize/releases/download/mesmerize-2026.12.29/mesmerize-desktop-2026.12.29-1.fc45.x86_64.rpm
curl -LO https://github.com/TheAssFoundation/Mesmerize/releases/download/mesmerize-2026.12.29/mesmerize-desktop-2026.12.29-1.fc45.x86_64.rpm.sha256
sha256sum -c mesmerize-desktop-2026.12.29-1.fc45.x86_64.rpm.sha256
sudo dnf install ./mesmerize-desktop-2026.12.29-1.fc45.x86_64.rpm
mesmerize-fsr-setup                 # once, as your user: AMD's FSR library
```

Then log out and pick **Mesmerize** in the login screen's list. Remove it with `sudo dnf remove mesmerize-desktop`.

- The desktop lives in `/opt/mesmerize`, with links from the places the system looks in. It was compiled on Fedora 45 from the same patch series as the Arch packages.
- It cannot be installed beside Fedora's own COSMIC packages (`cosmic-session`, `cosmic-comp` and the others): the package declares the conflict, so remove those first. GNOME and KDE stay as they are.
- The Mesmerize login screen is inside the same package and off until you say `sudo mesmer-login on` (SDDM must be your login manager); `sudo mesmer-login off` gives back what you had.
- Tested before publishing in a clean Fedora 45 virtual machine with SDDM, at 1920x1080 and 3840x2160 and with SELinux enforcing: install, login, lock and unlock, AMD's library, Settings, the login screen on, removal (`packaging/release/tests/foreign-guest.sh`). Not tested: Fedora's COSMIC spin (its login manager is one of the packages this one replaces), GDM as the login manager, HDR, a real AMD graphics card. Known: with SELinux enforcing the login screen may not refresh the last user's wallpaper by itself (one refused call, `mesmer-login-prepare.service`); the login itself works.

**Ubuntu 26.10**, one package from the same release (not in any repository, so updates are a new download):

```
curl -LO https://github.com/TheAssFoundation/Mesmerize/releases/download/mesmerize-2026.12.29/mesmerize-desktop_2026.12.29-1.ubuntu26.10_amd64.deb
curl -LO https://github.com/TheAssFoundation/Mesmerize/releases/download/mesmerize-2026.12.29/mesmerize-desktop_2026.12.29-1.ubuntu26.10_amd64.deb.sha256
sha256sum -c mesmerize-desktop_2026.12.29-1.ubuntu26.10_amd64.deb.sha256
sudo apt install ./mesmerize-desktop_2026.12.29-1.ubuntu26.10_amd64.deb
mesmerize-fsr-setup                 # once, as your user: AMD's FSR library
```

Then log out and pick **Mesmerize** in the login screen's list. Remove it with `sudo apt purge mesmerize-desktop && sudo apt autoremove --purge`.

- As on Fedora: the desktop lives in `/opt/mesmerize`, compiled on Ubuntu 26.10 from the same patch series; Ubuntu has no COSMIC packages of its own, so nothing has to be removed first. GNOME and KDE stay as they are.
- The Mesmerize login screen is inside the package and off until you say `sudo mesmer-login on` (SDDM must be your login manager: `sudo apt install sddm`); `sudo mesmer-login off` gives back what you had.
- Auto FSR is built against Khronos' Vulkan headers 1.4.370 (Ubuntu's own are older and lack one extension it asks the graphics card for); the Vulkan loader and drivers are Ubuntu's.
- GTK 3 programs keep Ubuntu's own look: the `adw-gtk-theme` package the Arch build uses is not in Ubuntu's repositories.
- Tested before publishing in a clean Ubuntu 26.10 virtual machine with SDDM (its X11 login screen), at 1920x1080 and 3840x2160: install, login, lock and unlock, AMD's library, Settings, logout, the login screen on, removal (31 of 31 checks at each size, `packaging/release/tests/foreign-guest.sh`), and 12 logouts in a row (`foreign-logout.py`). After the removal the packages are those from before; a few empty folders that other packages made on the way stay (`/var/lib/saned`, `/var/lib/upki`, `/var/lib/gnome-remote-desktop`, `/etc/gnome-remote-desktop`, `/etc/xml`, `/var/crash`, `/var/metrics`). Not tested: GDM as the login manager, HDR, a real AMD graphics card.

Known in the Fedora and Arch packages of this release, fixed in the Ubuntu one and in the next build of the others: when SDDM runs its old X11 login screen, the screen can stay black after a logout (Xorg waits for the display that the session has not yet handed back; 2 of 8 logouts in a virtual machine). `sudo systemctl restart sddm` from a text console brings it back (it can take 90 seconds). With the Wayland login screen that Fedora's SDDM uses by default, 6 of 6 logouts came back.

### Building from source

The repository is otherwise a development snapshot.

Existing source preparation instructions, upstream build documentation, component pins and patch information should be consulted before attempting a build.

Do not replace a working desktop session or display manager without preserving a known-good recovery route.

Complete installation documentation will accompany qualified public builds.

Every Mesmerize change to an upstream component is a tracked patch series that is checked against its exact upstream revision: [sources, patches and upstream updates](docs/UPSTREAM-UPDATES.md) (`scripts/verify-patches.sh`).

Starting points: [source preparation](scripts/prepare-rustoleum.sh), [upstream build notes](README.upstream.md), [component pins](docs/epoch-1.12.0-pins.txt), [process recovery policy](docs/architecture/process-recovery.md) and [packaging](packaging/).

## Contributing

Everyone is welcome: humans, bots and AI-assisted developers alike. Contributions are judged on whether they work. See [CONTRIBUTING.md](CONTRIBUTING.md); what is open or unverified is listed in [BACKLOG.md](BACKLOG.md).

## History

Mesmerize started on 17 December 2026 from COSMIC Epoch 1.12.0 and has been an independent repository under The Ass Foundation since. The full upstream commit history and its authors are preserved in this repository. A summary of both, with contributor credit, is in [HISTORY.md](HISTORY.md).

## Upstream acknowledgments

Mesmerize builds upon the work of System76 and the COSMIC desktop project, alongside the wider Rust, Wayland, Mesa and Linux open-source communities.

Original component licenses, copyright notices and attribution are retained. Individual components remain subject to their respective licenses. See [third-party licenses](THIRD_PARTY_LICENSES.md).

Mesmerize is an independent project and is not affiliated with or endorsed by System76.
COSMIC is a trademark of System76, Inc.; Mesmerize does not use the name or logo as its own.
What was renamed, what was kept and where the wallpapers come from: [names, logos and credits](packaging/mesmerize-branding/README.md).

## The Ass Foundation

Independent software development, experimental engineering and an unreasonable intolerance for things that almost work.

Serious engineering. Unserious branding.

*Looks expensive. Costs nothing. Runs like Ass.*
