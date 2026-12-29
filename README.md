<img width="1312" height="1199" alt="assle-logo" src="https://github.com/user-attachments/assets/eb8d0a60-c827-47ed-a6a7-23c63e5021fb" />
# Mesmerize

**Version:** development snapshot of 24 December 2026 ([milestone](#milestone-24-december-2026)), based on [COSMIC Epoch 1.12.0](https://github.com/pop-os/cosmic-epoch/tree/8653f82a0094894ef69c685923e5f78371b70f8c)

### Smooth. Pure. Assle.

*Looks expensive. Costs nothing. Runs like Ass.*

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
| MesmerWidget | Configurable desktop widgets and composite information panels |
| MesmerTerm | Native terminal experience with improved usability and development workflows |
| Ingress | Integrated application discovery and launching |
| Kron Shuffle | Automated live wallpaper management |
| Application Appearance | Coordinated native, GTK and Qt application theming |

These components are at different stages of development. Not all are included in the current public repository.

## Graphics and display technology

Mesmerize prioritizes modern Linux graphics technologies:

- Native Wayland operation.
- HDR10 display support.
- Variable refresh rate and adaptive synchronization.
- High-refresh-rate desktop presentation.
- Consistent fractional scaling.
- Vulkan gaming compatibility.
- Native HDR gaming workflows.
- Experimental GPU-driven desktop materials.
- Animated and video wallpapers.

Development includes real hardware testing, compositor regression testing and investigation of rendering and frame-pacing issues.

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
| `mesmerize-cosmic-hdr` | 1.12.0+hdr1.mz40 | HDR compositor (cosmic-hdr) with VRR pacing, Automatic VRR, a compositor crash fix, the Mineral Glass lens (it follows the outline of the window) and 44 materials (labradorite with its live sweep; 23 of the stones drawn once into textures) on blurred surfaces and behind desktop widgets (tinted and shadowed like other glass), one shadow setting for glass and windows, a Mineral Kite pointer made of the chosen material, optional Auto HDR for SDR games and video, frame pacing for games and players (fifo, commit timing), browser tabs that follow the pointer when dragged out, one VSync switch that holds every program at the display's refresh rate, the Appearance settings, the Process protection page and a display scale dropdown. [Patches](packaging/mesmerize-cosmic-hdr) |
| `mesmerize-cosmic-settings-daemon` | 1:1.12.0.mz4 | GTK, KDE and Qt apps follow the COSMIC theme (mz4 sources: [not yet reproducible from this repository](packaging/mesmerize-cosmic-settings-daemon/mz4-local)) |
| `mesmerize-cosmic-applets` | 1:1.12.0.mz1 | Taskbar (app list): window previews open when the pointer rests on an icon, as in KDE. [Patch](packaging/mesmerize-cosmic-applets) |
| `mesmerize-cosmic-files` | 1:1.12.0.mz6 | Live wallpaper menu on the desktop, with how often each video plays; "Copy path" always in the right-click menu; desktop icons no longer crash when the display scale changes |
| `cosmic-ext-flux-git` ([recipe](packaging/mesmerize-cosmic-ext-flux)) | 3.1.1.r34.cc9897d-11 | Flux video wallpaper: no crash on a display scale change, cross-fade (0.5 s) from the first frame of the new video, drawn per video frame instead of per display refresh; the applet's popup is glass |
| [`mesmerize-videos`](packaging/mesmerize-videos) | 1.0.0 | Six looping 4K wallpaper videos made for this desktop ([sources](videos)) and Kron Shuffle, which plays each a few times and goes on |
| [`mesmerize-auto-fsr`](packaging/mesmerize-auto-fsr) | 0.3.0 | FSR 4 and frame generation for fullscreen games, run by the compositor |
| [`mesmer-gtk`](packaging/mesmer-gtk) | 0.1.2 | One title bar, colours and glass for GTK programs |
| `mesmerize-cosmic-terminal`, `mesmerize-readline` | 1:1.12.0.mz3, 8.3.6.mz1 | Desktop clipboard keys in the terminal; numbered command output |
| [`mesmerize-update`](packaging/mesmerize-update) | 0.1.1 | Updates with every step visible: arch-update (unchanged) with a line, a spinner and the seconds for everything that takes time; also the wrapper all Mesmerize scripts use |
| [`mesmerize-desktop-basics`](packaging/mesmerize-desktop-basics) | 0.1.1 | Firewall (nothing from outside but Steam streaming on the home network), warnings about failing disks, news about firmware updates (never installed by itself), a password store for apps, GameMode |
| [`mesmerize-canon-lbp`](packaging/mesmerize-canon-lbp) | 5.10 | Recipe for Canon's LBP printer driver, fetched from Canon |
| [`mesmerize-lbp6030`](packaging/mesmerize-lbp6030) | 0.1.0 | Open driver for the Canon LBP6030/6040/6018L over USB, built on [lbp6030-printer-app](https://github.com/juliusneu/lbp6030-printer-app) by juliusneu (MIT) |

After every installed build the session is checked with [`scripts/boot-check.sh`](scripts/boot-check.sh) ([method](docs/DEBUGGING.md)).
Not built yet: an editor for the desktop widgets, an installer.

There is no artificial release deadline. Features will be integrated and published as they become sufficiently coherent, stable and reproducible.

## Related projects

Mesmerize is part of a broader collection of independent research and software development projects maintained by The Ass Foundation.

- **Kernel Foundry / Anvil** — Experimental compiler-guided C-to-Rust kernel conversion and deterministic verification.
- **AssCode** — AI-assisted development infrastructure with persistent project context and evidence-driven workflows.
- **ASSMAN** — Experimental Unreal Engine game development and Linux graphics research.
- **Mesmer Glass** — Procedural materials and desktop appearance research.

These projects remain independently developed and qualified.

## Building and installation

The repository is currently a development snapshot.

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

Original component licenses, copyright notices and attribution are retained. Individual components remain subject to their respective licenses.

Mesmerize is an independent project and is not affiliated with or endorsed by System76.
COSMIC is a trademark of System76, Inc.; Mesmerize does not use the name or logo as its own.
What was renamed, what was kept and where the wallpapers come from: [names, logos and credits](packaging/mesmerize-branding/README.md).

## The Ass Foundation

Independent software development, experimental engineering and an unreasonable intolerance for things that almost work.

Serious engineering. Unserious branding.

**Smooth. Pure. Assle.**

*Looks expensive. Costs nothing. Runs like Ass.*

**Assle — Smell Different.**
