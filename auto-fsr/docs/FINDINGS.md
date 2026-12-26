# Can a compositor run FSR 4? Findings, 26 December 2026

RX 9070 XT, RADV Mesa 26.3.3 (stock), everything offscreen. Raw output: `dist-local/auto-fsr/results/`.

## What exists
- `amd_fidelityfx_upscaler_vk.dll` (SDK 2.4.0, signed) holds 4.1.2 ML, 3.1.6 and 2.3.4 and runs natively on Linux through the
  ffx-vk-linux bridge. No Unreal, no Wine. The bridge's 3 tests pass and the provider that answers is checked by ID.
- The compositor draws with OpenGL ES and gets finished pictures: no motion, depth, jitter or exposure.
- cosmic-comp is GPL-3.0 and the DLL is binary-only. FSR therefore belongs in **its own process** that shares GPU images with the
  compositor (DMA-BUF and sync objects). That also keeps a crash in it away from the desktop.

## What FSR needs, and what a compositor can know
| Input | From the picture alone |
|---|---|
| Colour, history, frame time, resets | yes |
| Motion | estimated: 11 to 22 % of pixels are more than half a pixel off while the camera moves |
| Depth | no. FSR 4.1.2 gave the identical picture with a flat depth and with one guessed from motion |
| Jitter | **no.** Only the program that draws can move its sampling points |
| Distrust (reactive) mask | can be computed, but FSR 4.1.2 gave the identical picture with and without it |
| Picture without the HUD | no: the HUD is baked in |

## Scores (1080p to 4K, PSNR in dB / SSIM, no HUD, mean of 24 frames)
| Method | Camera walks | Slow drift | Camera still |
|---|---|---|---|
| Bilinear (the compositor today) | 32.6 / .928 | 32.7 / .932 | 32.7 / .933 |
| Catmull-Rom (comparison only) | 32.3 / .931 | 32.4 / .935 | 32.4 / .935 |
| **FSR 4, everything from the engine** | **37.2 / .973** | **37.7 / .977** | **39.4 / .983** |
| FSR 3.1.6, everything from the engine | 34.7 / .950 | 35.3 / .960 | 35.7 / .959 |
| FSR 4, exact motion and depth, no jitter | 36.8 / .971 | 35.4 / .960 | 31.5 / .926 |
| FSR 4, real jitter, estimated motion | 33.9 / .951 | 33.6 / .947 | 33.5 / .949 |
| FSR 4, estimated motion only ("universal") | 33.5 / .947 | 32.5 / .933 | 31.5 / .925 |
| FSR 3.1.6, estimated motion only | 32.7 / .925 | 29.9 / .881 | 32.2 / .927 |

GPU time: FSR 4 2.7 ms, FSR 3.1.6 1.2 ms, motion estimate 4.3 to 5 ms (1080p) and 7 ms (1440p), not optimised. FSR 4 uses 301 MB.
Film (Sintel, 1080p-class to 4K): universal FSR 4 is level with Catmull-Rom in both scores (clean 31.1 against 31.0 dB, compressed
29.9 against 29.7; the second shot 40.3 against 41.2 and 37.3 against 37.6), with crisper edges and some lost fine texture.

## What it means
1. With the engine's data the gain is large, about 4.6 to 6.7 dB over today's scaling.
2. The picture alone gives a small gain while things move (0.9 dB) and none, or a loss, when they stand still.
3. Accurate motion is worth almost everything while the camera moves. Jitter is worth everything while it is still.
4. FSR 3.1.6 without engine data is worse than plain scaling and must not be offered as a universal fallback.

## Limits of this study
One synthetic scene and two film shots. The scene has 1 sample per pixel, no temporal anti-aliasing and no motion blur. PSNR and SSIM
do not see everything the eye does. The jitter rows draw the scene without a HUD, as a layer that only moves 3D passes would.

## Afterwards: in the desktop
The motion estimate was made 40 % cheaper at the same scores (2.5 to 2.9 ms at 1080p). Through the compositor, with the picture moving:
SSIM .9613 against .9258 for stretching, PSNR 28.3 against 27.5 dB; at 1440p to 4K both are level in PSNR (41.6 and 41.9).
The owner decided: one switch for games, one for video, nothing else; and Windows games go to Wayland with the first. See AUTO-FSR.md.
