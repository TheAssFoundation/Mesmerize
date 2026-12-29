# Auto FSR: how it works

## Use
Settings > Displays > Auto FSR: **Games**, **Video**. In the game, choose a resolution below the screen's. The page tells what is
being done: active with both sizes and the time per picture, waiting, already native, or why not. Extra sharpness and a choice
per application are below. Off is the default; off means no process, no memory, no cost.

| Program | Enlarged by FSR |
|---|---|
| Games on Wayland (SDL, Proton with its Wayland driver) | yes |
| Native X11 games that change the resolution | yes: the desktop gives their window the size of the mode they chose |
| Windows games over X11 | no: Wine enlarges the picture itself before the desktop sees it. Therefore the Games switch starts Proton on Wayland |
| Valve's own Proton | no: it has no Wayland support. GE-Proton and Proton-CachyOS have |
| The Unreal editor, and Unreal games built on this computer | no, on purpose: they have FSR of their own or are being worked on. Recognised by their folder (`Binaries/Linux`, not in a store's library). "Always" for the application overrides it |
| mpv with `--vo=dmabuf-wayland` | yes |
| mpv with its default output, most browsers and players | no: they scale the film themselves and hand over a full-size picture |

HDR: PQ (HDR10) and linear (scRGB) pictures are enlarged in PQ; HLG is not taken. Windows games get HDR only on Wayland; GE-Proton
and Proton-CachyOS then offer it by themselves while the display is in HDR. Nothing is forced. Auto HDR works on the enlarged picture.

`PROTON_ENABLE_WAYLAND` is set by `/usr/lib/cosmic-hdr/mesmerize-game-env`: at login for everything, and again when Mesmerize's
Steam starter starts Steam. A value of the user's own wins.

## Frame generation
The switch "Frame generation" is for games that cannot keep up with the display. Between two pictures of the game the helper makes one
more, so 60 become 120. It is separate from enlarging: it also works at the display's own resolution, and both together.

- **When:** a fullscreen game (or an application set to "Always") whose pictures come at least 1.8 refreshes apart and less than 70 ms.
  A game that is already as fast as the display gets nothing, and the page says so. There is nothing to add then.
- **It is not AMD's frame generation.** That one needs the game's own motion and depth and sits inside the game; no driver switches it
  on for a game that lacks it. This one sees only finished pictures, like a television, but estimates the motion with compute shaders:
  both pictures are moved half way to each other (`splat`, `halfway`), and what only one of them shows is taken from that one (`between`).
- **What it costs:** about 1 ms more of GPU time at 4K (3.7 ms together with the motion, 6.7 ms with FSR; RX 9070 XT), and delay: the
  newest picture waits until the made one was shown, about half the time between two pictures. For fast shooters, leave it off.
- **Measured** on a game scene with known truth, against the picture that was left out: 34.5 dB (35.4 with FSR). Showing the last
  picture again gives 23.5, mixing both 30.5. On rain running down
  a window 35.4 against 29.8 and 33.8. On light that fades instead of moving (an aurora) mixing would be better: 43 against 51 dB.
- **Weak spots:** edges where something uncovers the background, fixed text over a moving picture, and see-through things.

### For video: one picture for every refresh
A switch of its own, "Frame generation for video" (off by default), only for programs that show films (the list `MEDIA_APPS`, or a window
that says it shows video), fullscreen. The helper makes as many pictures as the display has refreshes between two of the film, each for
the moment it is shown at: 24 a second fill 60, 120 or 144. On 60 Hz that also ends the uneven 3:2 steps of a film. It adapts by itself:

- `auto_fsr/clock.rs` finds the even times of the film (its pictures arrive unevenly) and of the display, and plans one step at a time.
  Up to seven made pictures a step; above that (24 on 240 Hz) every second refresh gets one.
- A film already as fast as the display is left alone, below 1.8 refreshes a picture there is no room.
- `cut.comp` tells a cut (nothing is made across it) and a fade (blended where it is) from movement.
- Where the motion is not understood, the area turns from one picture into the next as a whole instead of in shreds.
- Paused, the film's own picture stays.

**Delay:** the next picture has to be known first, so the film is shown about one of its pictures plus 15 ms later: about 55 ms at 24 a
second, 30 ms at 60. The sound does not wait for it (mpv: `--audio-delay=0.055`).
**Memory:** 14 images instead of 7 at the size of the screen, about 230 MiB more at 4K.
**Measured** (RX 9070 XT, card shared with other work): 1080p on 144 Hz 5 to 8 ms of the card for one step of a film at 24 a second
(41.7 ms), 4K with FSR 14 to 16 ms. Three of four pictures left out and made again, made / nearest shown again / both mixed: ocean
36.4 / 31.4 / 32.7 dB, rain on glass 36.2 / 32.6 / 34.1, rain 29.7 / 26.5 / 27.8, a street at night 44.0 / 32.7 / 34.0. On the test desktop
one picture to the next takes 6.9 ms (144 Hz) in the middle, 99 of 100 below 8 ms at 1080p and below 14 ms at 4K with FSR.
**Weak spots:** very fast movement looks soft or double for a moment. Light that fades without moving (aurora) would be better mixed.

## Which graphics cards
The library holds several FSR 4 networks and offers them only to AMD cards it knows. One of them needs nothing but Vulkan. On a card the
library does not know, the upscaler asks for that network by naming an AMD family that has it (`FFXVK_FSR4_FAMILY`). AMD's file is unchanged.

| Card | Network | State |
|---|---|---|
| Radeon RX 9000 | FP8 | tested on an RX 9070 XT |
| Radeon RX 7000, RX 6000 | INT8, as AMD's library chooses | expected to work, not tested on one |
| NVIDIA, Intel Arc, older Radeon | INT8 of the RX 6000 | **not tested on real hardware**. The same path is tested on software Vulkan and on the RX 9070 XT without its special instructions |
| Integrated graphics | INT8, the small one | as above; many will be too slow and then say so |

Measured on the RX 9070 XT, 1080p to 4K, FSR alone: FP8 33.50 dB in 2.5 ms, INT8 33.66 dB in 4.3 ms, small INT8 33.54 dB in 2.9 ms (another
scene: 32.50, 32.51, 31.86). So the picture is as good on the INT8 path, and it costs about 1.7 times as much.

AMD supports FSR 4 only on its own cards. An update of its library or a driver may end this on others; the status line then says so and
the picture is stretched as before. The upscaler times itself at its start and stops with a reason above 25 ms per picture
(`MESMERIZE_UPSCALER_LIMIT_MS` changes that when it is started by hand; the desktop hands it no variables). Drivers without fence files or without writable shared images are worked around.
To test on another card: `service/tests/smoke.py /usr/lib/cosmic-hdr/mesmerize-upscaler /usr/lib/cosmic-hdr/fsr`.

## Inside
1. While a fullscreen window's surface element is made, `auto_fsr::picture` decides: a switch is on, the size is worth it (at least
   a fifth more pixels, at most 4x per side), the size has been stable for 250 ms, the window is opaque.
2. It starts `mesmerize-upscaler`, a process per surface (at most two), and shares GPU images with it: 2 for input, 7 for output (14 for video),
   10 bits (DMA-BUF), with fences. AMD's library is closed and the compositor is GPL: they share pictures, never an address space.
3. A new picture is copied into an input image on the GPU. The helper estimates motion against the last one (compute shaders), runs FSR
   on a compute-only queue and answers. The desktop goes on drawing the last finished picture and is woken by the new one. No thread
   that draws waits, and no pixel passes the CPU.
4. The enlarged picture replaces the surface's texture, so colour management, Auto HDR, the pointer, popups and messages are as before,
   at the screen's own resolution.

Failures end in the picture being stretched as before. A helper that dies is started once more; one that answers nothing for 750 ms is
ended. It also ends with the window, with the switch, and after 5 s in which the window is not drawn.

## Cost (RX 9070 XT, RADV 26.3.3, 1080p to 4K)
About 6 ms of GPU time per picture (3 ms FSR, 3 ms motion), 301 MiB of video memory, and one picture-time of about 6 ms more delay.
At 60 pictures a second the GPU was 45 % busy instead of 13 %. By calculation it takes about 70 % at 120 a second (not measured): a heavy game will then
run slower with it than without. Its place is games held back by resolution, and films.

## What to expect of the picture
FSR normally gets motion, depth and sub-pixel jitter from the game. A desktop has only the finished picture, so motion is estimated and
jitter does not exist. In motion it is clearly sharper than plain stretching (SSIM .961 against .926 in the desktop test). On a
still picture the gain is small. Edges of moving things can look slightly wavy. **A game with FSR 4 built in looks better with that,
at native output**; `PROTON_FSR4_UPGRADE=1` remains the best choice there.
FSR 3.1.6 without the game's data was worse than stretching and is not offered.

## Tests (offscreen; nothing on the desktop is touched)
`tests/nested.sh COMPOSITOR UPSCALER FSR_FOLDER CLIENTS OUT SCRIPT` with `basic.sh`, `hard.sh` (window closed, helper killed and hung,
native size, switches, per-app, two at once), `pace.sh`, `overlay.sh` (Auto HDR, sharpness, message above), `mouse.sh`, `frames.sh` (frame generation), `films.sh` and
`films-hard.sh` (for video: every size, pause, seek, switch, scale, helper killed; read with `spacing.py` and `pan.py`), `glass.sh` (what glass
over a film costs). `HERTZ=144` makes the invisible screen that fast. `service/tests/film.py` compares made pictures with the truth.
To test variables or the plain-driver path in the desktop, give `nested.sh` a small script that sets them and starts the upscaler. `service/tests/smoke.py` drives the helper alone. `session/test.sh` tests the Proton switch.

Variables: `MESMERIZE_UPSCALER`, `MESMERIZE_FSR_LIBRARY` name another helper and library folder. Compositor log:
`RUST_LOG=cosmic_comp::backend::render::auto_fsr=debug`. Store: `~/.config/cosmic/net.mesmerize.AutoFsr/v1/`.
