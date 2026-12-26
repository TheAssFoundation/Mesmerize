# Auto FSR (research)

FSR 4.1.2 ML on the desktop for fullscreen games and video. Not in the compositor yet; nothing here is installed.
Written with AI assistance (Claude).

- `lab/` measures upscalers against a 4K reference: `fsrlab.cpp`, the shaders (test scene, motion estimation), `compare.sh`.
- `docs/FINDINGS.md` has the audit, the numbers and what they mean.

Build: `cmake -S lab -B OUT -DBRIDGE=ffx-vk-linux-source -DBRIDGE_BUILD=its-build`. The bridge is
[ffx-vk-linux](https://github.com/DuIslingr/ffx-vk-linux) (MIT) e1d5a41 with `Native/ffx-vk-linux-rdna4.patch` from
fsr4-unreal-linux. AMD's signed DLLs come from the FidelityFX SDK 2.4.0 and are never modified.
