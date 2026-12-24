# Auto HDR

Brighter highlights for SDR games and video on an HDR display, done by the compositor in the
shader that already draws every surface. It is optional, off by default, and never touches HDR
content. This file is the audit it was built on, what it does, how it was checked, and its limits.

Written with AI assistance (Claude), reviewed against the code and the measurements named here.

## 1. What the compositor does with colour (audit)

Read from `cosmic-comp/src/backend/render/{color.rs,shaders/clipped_surface.frag,shaders/offscreen.frag}`,
`cosmic-comp-color/src/pipeline.rs` and `src/backend/kms/hdr.rs`, and confirmed by the tests named.

| Question | Answer |
|---|---|
| The frame of an HDR output | One half-float (`Abgr16161616f`) frame. Values are gamma 2.2 encoded with sign, **1.0 = the output's SDR white** (owner's display: 500 cd/m²), primaries BT.709 widened toward BT.2020 by `sdr_gamut_wideness` (owner: 50 %). |
| SDR reference white | `sdr_brightness_nits` per output (owner: 500). Untagged content is drawn unchanged, so its white is the frame's 1.0. |
| sRGB / BT.709 input | Untagged: taken as gamma 2.2 in the frame's primaries, no colour stage. Tagged (colour management protocol): decoded with its transfer function, converted to the frame's primaries, white at SDR white. |
| PQ / HLG / scRGB input | Decoded to cd/m². **The content's reference white (203 cd/m²) is shown at the output's SDR white**: a 203-nit patch of a PQ surface measures 498.5 cd/m² in the frame on the owner's settings, by the existing design (`pattern` check "native HDR"). Highlights above the output's peak are rolled off (BT.2390 EETF), never clipped per channel. |
| HDR10 output | `offscreen.frag`: frame → linear → BT.2020 → PQ, clamped at the output's peak; HDR metadata from `peak_nits` (owner: 1000). |
| BT.2020 gamut | Frame primaries are between BT.709 and BT.2020; out-of-gamut colours are negative values in the half-float frame and survive to the encoding. |
| Fullscreen and windowed HDR clients | The same path for both. |
| Direct scanout / overlay planes | **None on an HDR output**: every client buffer goes through the frame, because the plane would need the compositor's encoding. So Auto HDR takes away no scanout. On SDR outputs scanout is as upstream and Auto HDR is not active there. |
| Glass, refraction, materials, blur | Blur copies the frame that is already composited (half float) and draws it with the colour stage off (`color::uniforms(None)`). What is seen through glass is therefore whatever was drawn below it, once. |
| Per-output HDR configuration | `hdr_outputs` (config), live state in `hdr_state` (state): capable, active, peak, HLG, bits per channel. |

An HDR signal on the connector says nothing about the content: before this work every SDR surface
on the owner's display was (correctly) shown as the SDR picture at 500 cd/m², with the range from
500 to 1000 cd/m² used by HDR content only.

### References

| Source | Licence | Use |
|---|---|---|
| Report ITU-R BT.2446-1, Method A | ITU text | The tone-mapping curve and its analytic inverse are implemented from the report's formulas. |
| Gamescope `src/color_helpers.h`, `shaders/colorimetry.h`, `cs_composite_blit.comp` (HEAD 7b1e43e) | BSD-2-Clause | Read and compared numerically. **No code copied.** |
| libplacebo `src/tone_mapping.c` `bt2446a_inv` (aaafef9) | LGPL-2.1-or-later | Read and compared numerically. **No code copied.** |
| mpv 0.42 | GPL-2.0-or-later / LGPL | Test client only. |

The copies read are in the Mesmerize repository under `dist-local/auto-hdr/ref/` with their licences.

Finding while comparing (`dist-local/auto-hdr/numerics/curves.py`): Gamescope's fast path for
100 → 1000 cd/m² uses the constant 1.2328 where the report's table and libplacebo have 1.2528.
With it the curve steps down from 15.06 to 12.28 cd/m² at code 70 of 255 and white lands at 766
instead of 1000 cd/m². Not reported upstream yet.

## 2. What Auto HDR does

Method A's inverse, used as it is, brightens the whole picture: on a display whose SDR white is
already 500 cd/m² it lifts middle grey by 19 %, and at 100 → 1000 by a factor of four. That is the
"uniform brightening" a desktop must not get. So the report's curve decides **how far** each level
may go, and a knee decides **from where**:

```
v      = mix(luma709(rgb), max(rgb), 0.5)        linear light, 1.0 = SDR white
s      = v^(1/2.4)                               the signal Method A works on
gainA  = MethodA_inverse(s; ref, peak) · peak / (v · ref)
t      = clamp((s − 0.5) / 0.5, 0, 1)
gain   = gainA ^ (intensity · t^1.5)
rgb'   = rgb · gain                              the same gain on R, G and B
```

- Black through middle grey (signal ≤ 0.5) is the SDR picture, exactly.
- White goes to `ref · (peak/ref)^intensity`: 841 cd/m² at the default 75 %, 1000 at 100 %.
- One gain for the three channels in linear light: hue and saturation are kept (measured spread
  between channels 0.21 %); nothing is boosted in saturation.
- `max(rgb)` at half weight keeps saturated primaries from being left behind or blown out.
- Alpha is untouched (premultiplied colour is scaled with it; test `alpha_is_kept`).
- The report's two curve pieces meet with a gap of 0.0005; it is closed with a linear fit so
  gradients have no step there (`expand.rs`, `JOIN_*`, `FIT_*`).

One implementation: `cs_expand_gain` in `clipped_surface.frag`, with the `f64` reference
`cosmic-comp-color/src/expand.rs` that the GPU result is compared against. No daemon, no extra
frame or copy, no nested compositor: two uniforms on the draw that already happens.

### Which surfaces

`src/backend/render/auto_hdr.rs`. Settings store `net.mesmerize.AutoHdr` v1 (cosmic-config), read
live (within 0.2 s, no restart).

| Scope | Expanded |
|---|---|
| Games and media (default) | fullscreen windows; known games and players (`steam_app_*`, `gamescope`, `*.exe`, mpv, VLC, Celluloid, Kodi, …); any surface that says it shows a game or video (`wp_content_type_v1`, newly offered by the compositor) |
| All SDR surfaces | every window and panel as well |
| Per application | Always / Never wins over both |
| Wallpaper | only with its own switch |
| Never | HDR content (PQ, HLG, scRGB, anything with headroom); the pointer, lock screen, drag icons; anything on an SDR output; screenshots and screencasts |

Desktop text, menus and panels stay at reference white unless the owner chooses "All SDR surfaces".

### Settings

COSMIC Settings → Displays → Auto HDR (shown when a display can do HDR; only the greyed switch and
a line of explanation while no display is showing HDR): on/off, scope, highlight intensity, SDR
reference white (Automatic = the display's SDR brightness), target peak (Automatic = the display's
peak, never above it), wallpaper, per-application Automatic/Always/Never with what each open
application is getting now, Reset to recommended.

## 3. Checks

| Check | Command | Result (2026-12-24, RX 9070 XT, Mesa 26.3.2 RADV) |
|---|---|---|
| Curve and policy | `sh packaging/ci/test-hdr.sh cpu` | reference 158 tests, compositor tests for policy, uniforms and glass pass |
| Shader against the reference | `sh packaging/ci/test-hdr.sh gpu` (and `mesa`) | 7/7; largest difference 0.002 of SDR white |
| Whole pipeline on a pattern, with Gamescope's and libplacebo's curves beside it | `sh packaging/ci/test-hdr.sh auto-hdr` | 113 passed, 0 failed, 1 beyond a known limit |
| Real compositor and clients, nested | `sh packaging/ci/test-hdr.sh auto-hdr-e2e` | 15/15: off, fullscreen, live switch, per-app, HDR bypass, content type, scope |
| Cost at 3840×2160 | `AUTO_HDR_BENCH_OUT=… cargo test … --test auto_hdr_shader cost_at_4k` | +0.090 ms per full-screen surface over a plain copy (0.223 against 0.133 ms) |

The nested run uses `MESMERIZE_AUTO_HDR_TEST_TARGET=SDR:PEAK`, an environment variable for tests
that makes a non-HDR frame count as an HDR one. It is not for use in a session.

## 4. Limits

- **Not measured on the display.** Every number here is what the compositor puts in the frame and
  the PQ signal. What the panel emits needs a colorimeter; none was used.
- **Not run on the real HDR output yet** (the installed compositor was not replaced). Open until
  then: live frame times at 4K 120 Hz with VRR, GPU/CPU use, memory, power, game performance, HDR
  switching, suspend and resume, a second monitor, wallpaper cross-fades, and the look of glass
  over expanded video.
- A browser cannot be told apart from its video: a browser window is expanded when it is
  fullscreen (also F11 on a page of text) or when the owner sets it to Always.
- 8-bit content stretched far shows its steps: at ten times headroom and 100 % intensity one code
  near white is 4.6 % in luminance (the labelled limit in the pattern run). On the owner's display
  (twice) it is 2.2 % at the default and 2.6 % at 100 %.
- Luma weights are BT.709's also for SDR content tagged with other primaries.
- Highlights that an SDR game clipped stay clipped; expansion does not invent detail.
- Gamescope and libplacebo were compared as ports of their curves, not as running programs.
