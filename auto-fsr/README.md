# Auto FSR

AMD FSR 4.1.2 (machine learning) in the Mesmerize desktop: fullscreen games and video below the screen's resolution are
enlarged by it, and slow games can get a made picture between every two (frame generation, our own), and fullscreen video one for every refresh of the display. No Gamescope, no launch flags. Settings > Displays > Auto FSR has the switches.
How it works, what it can and cannot do, and how to test it: [docs/AUTO-FSR.md](docs/AUTO-FSR.md). Measurements of the
method: [docs/FINDINGS.md](docs/FINDINGS.md). Written with AI assistance (Claude).

- `service/` the upscaler, a process of its own (MIT). `common/` its shaders and FSR calls, shared with `lab/`.
- `session/` the switch's other half: Windows games start on Wayland.
- `tests/` the desktop tests, offscreen. `lab/` measures upscalers against a 4K reference.
- The compositor's side is `src/backend/render/auto_fsr.rs` in cosmic-comp, the page is `pages/display/auto_fsr.rs` in
  cosmic-settings (patches in `packaging/mesmerize-cosmic-hdr/`). Package: `packaging/mesmerize-auto-fsr/`.

The bridge is [ffx-vk-linux](https://github.com/DuIslingr/ffx-vk-linux) (MIT) e1d5a41 with `Native/ffx-vk-linux-rdna4.patch`
from fsr4-unreal-linux. AMD, Intel and NVIDIA cards: see "Which graphics cards" in docs/AUTO-FSR.md (only an RX 9070 XT has been tested).
AMD's signed DLL comes from the FidelityFX SDK 2.4.0 and is never modified.
