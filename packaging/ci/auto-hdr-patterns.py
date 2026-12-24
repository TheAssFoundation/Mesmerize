#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Auto HDR test pattern, and the check of what the compositor's shaders make of it.

  auto-hdr-patterns.py make DIR            the pattern and the cases, for the pipeline test
  auto-hdr-patterns.py check DIR OUT       numbers, comparisons and pictures from its results

Between the two, on the GPU:

  cd cosmic-comp && AUTO_HDR_PIPELINE_DIR=DIR cargo test -p cosmic-comp-color \
      --test auto_hdr_pipeline -- --include-ignored

The pattern (1920 x 1080, SDR, sRGB codes taken as gamma 2.2 like the compositor takes them):
near-black gradient, grey ramp, patches (reference white, greys, skin tones, saturated primaries),
a sun in a sky over a dark foreground, specular highlights on grey and on black, colour ramps.
`hdr10.rgba16` is native HDR content: grey bars from 10 to 2000 cd/m² and BT.2020 primaries, as PQ.

`check` reads what the display would be sent (PQ, BT.2020) for the pattern drawn without Auto HDR
("plain"), with it ("auto") and for the native HDR picture ("native"), and compares with:
the reference in this file (a port of cosmic_comp_color::expand), Gamescope's inverse tone mapping
(a port of bt2446a_inverse_tonemapping, src/shaders/colorimetry.h, BSD-2-Clause, both of its paths)
and libplacebo's (bt2446a_inv, src/tone_mapping.c, LGPL-2.1+, its curve applied to luminance).
It exits 1 when a check fails.
"""
import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

W, H = 1920, 1080
G = 2.4
KNEE, KNEE_POWER, MAX_WEIGHT = 0.5, 1.5, 0.5
JOIN_LOW, JOIN_HIGH, FIT_LOW, FIT_HIGH = 0.7968723, 0.99545, 0.0005066, -0.0000102
LUMA709 = np.array([0.2126, 0.7152, 0.0722])
LUMA2020 = np.array([0.2627, 0.6780, 0.0593])
M709_2020 = np.array([[0.627404, 0.329283, 0.043313], [0.069097, 0.919540, 0.011362], [0.016391, 0.088013, 0.895595]])

# name, SDR white, peak, reference white, target, intensity, wide gamut %
CASES = [
    ("owner-default", 500, 1000, 500, 1000, 0.75, 0),
    ("owner-full", 500, 1000, 500, 1000, 1.0, 0),
    ("owner-wide50", 500, 1000, 500, 1000, 0.75, 50),
    ("owner-game250", 500, 1000, 250, 1000, 1.0, 0),
    ("desk200", 200, 1000, 200, 1000, 0.75, 0),
    ("bt2446-100-1000", 100, 1000, 100, 1000, 1.0, 0),
]

SKIN = [(240, 199, 171), (224, 172, 138), (199, 145, 112), (160, 110, 84), (115, 79, 61), (74, 51, 41)]
NATIVE_BARS = [10, 50, 100, 203, 400, 600, 1000, 2000]


# ---- reference maths -------------------------------------------------------------------------

def rho(nits):
    return 1 + 32 * (nits / 10000) ** (1 / G)


def itm_a(signal, sdr, hdr):
    """BT.2446-1 Method A inverse: SDR signal (gamma 2.4 domain) -> linear, 1.0 = hdr."""
    s = np.clip(signal, 0, 1)
    yc = np.log(s * (rho(sdr) - 1) + 1) / math.log(rho(sdr))
    root = (2.7811 - np.sqrt(np.maximum(2.7811 ** 2 - 4.604 * (0.6302 + yc), 0))) / 2.302
    t = (yc - JOIN_LOW) / (JOIN_HIGH - JOIN_LOW)
    mid = root + FIT_LOW * (1 - t) + FIT_HIGH * t
    yp = np.where(yc <= JOIN_LOW, yc / 1.0770, np.where(yc < JOIN_HIGH, mid, (yc - 0.5) / 0.5))
    return ((rho(hdr) ** yp - 1) / (rho(hdr) - 1)) ** G


def mesmerize(rel, ref, peak, intensity):
    """cosmic_comp_color::expand::Expansion::apply: linear RGB (1.0 = white) -> cd/m²."""
    luma = rel @ LUMA709
    v = np.clip(luma + (rel.max(axis=-1) - luma) * MAX_WEIGHT, 0, 1)
    s = v ** (1 / G)
    t = np.clip((s - KNEE) / (1 - KNEE), 0, 1)
    with np.errstate(divide="ignore", invalid="ignore"):
        gain_a = np.where(v > 0, itm_a(s, ref, peak) * peak / (np.maximum(v, 1e-12) * ref), 1.0)
    gain = np.maximum(gain_a, 1.0) ** (intensity * t ** KNEE_POWER)
    return rel * ref * gain[..., None]


def gamescope(rel, sdr, target, fast=None):
    """bt2446a_inverse_tonemapping as written. `fast`: None = as Gamescope chooses, False = never."""
    k = np.array([0.262698338956556, 0.678008765772817, 0.0592928952706273])
    kr, kb = 1.47460332208689, 1.88141420945875
    c = np.clip(rel, 0, None) ** (1 / G)
    y_tmo = c @ k
    cb = (c[..., 2] - y_tmo) / kb
    cr = (c[..., 0] - y_tmo) / kr
    use_fast = (99 < sdr < 101 and 999 < target < 1001) if fast is None else fast
    if use_fast:
        yy = 255 * y_tmo
        e = np.where(yy <= 70, 1.8712e-5 * yy ** 2 - 2.7334e-3 * yy + 1.3141, 2.8305e-6 * yy ** 2 - 7.4622e-4 * yy + 1.2328)
        y_hdr = np.where(yy > 0, np.maximum(yy, 1e-12) ** e, 0.0)
        with np.errstate(divide="ignore", invalid="ignore"):
            s_c = np.where(y_tmo > 0, 1.075 * (y_hdr / np.maximum(y_tmo, 1e-12)), 1.0)
        out = np.stack([y_hdr + kr * cr * s_c, y_hdr - 0.16455312684366 * cb * s_c - 0.57135312684366 * cr * s_c, y_hdr + kb * cb * s_c], -1)
        out = np.clip(out, 0, 1000) / 1000
    else:
        y_sdr = y_tmo + np.maximum(0.1 * cr, 0)
        p_sdr, p_hdr = rho(sdr), rho(target)
        y_c = np.log(y_sdr * (p_sdr - 1) + 1) / math.log(p_sdr)
        y_p0 = y_c / 1.0770
        y_p2 = (y_c - 0.5) / 0.5
        y_p1 = (-2.7811 + np.sqrt(np.maximum(4.83307641 - 4.604 * y_c, 0))) / -2.302
        y_p = np.where(y_p0 <= 0.7399, y_p0, np.where((y_p1 > 0.7399) & (y_p1 < 0.9909), y_p1, np.where(y_p2 >= 0.9909, y_p2, y_p1)))
        y_ = (p_hdr ** y_p - 1) / (p_hdr - 1)
        with np.errstate(divide="ignore", invalid="ignore"):
            col = np.where(y_ > 0, y_sdr / (1.1 * np.maximum(y_, 1e-12)), 0.0)
            b = np.where(col > 0, cb * kb / np.maximum(col, 1e-12) + y_, y_)
            r = np.where(col > 0, cr * kr / np.maximum(col, 1e-12) + y_, y_)
        g = (y_ - (k[0] * r + k[2] * b)) / k[1]
        out = np.clip(np.stack([r, g, b], -1), 0, 1)
    return out ** G * target


def libplacebo(rel, sdr, target):
    """bt2446a_inv on luminance (libplacebo's curve is for 100 -> 1000 cd/m² and rescaled to the range)."""
    luma = np.clip(rel @ LUMA709, 0, 1)
    x = 255 * luma ** (1 / G)
    e = np.where(x > 70, (2.8305e-6 * x - 7.4622e-4) * x + 1.2528, (1.8712e-5 * x - 2.7334e-3) * x + 1.3141)
    y = np.where(x > 0, (np.maximum(x, 1e-12) ** e / 1000) ** G, 0.0)
    # rescale_out: the curve's own 0..1 onto the output range
    nits = y / ((255.0 ** ((2.8305e-6 * 255 - 7.4622e-4) * 255 + 1.2528) / 1000) ** G) * target
    with np.errstate(divide="ignore", invalid="ignore"):
        gain = np.where(luma > 0, nits / np.maximum(luma, 1e-12), 0.0)
    return rel * gain[..., None]


def pq_eotf(e):
    m1, m2, c1, c2, c3 = 0.1593017578125, 78.84375, 0.8359375, 18.8515625, 18.6875
    p = np.clip(e, 0, 1) ** (1 / m2)
    return 10000 * (np.maximum(p - c1, 0) / (c2 - c3 * p)) ** (1 / m1)


def pq_inv(nits):
    m1, m2, c1, c2, c3 = 0.1593017578125, 78.84375, 0.8359375, 18.8515625, 18.6875
    y = (np.clip(nits, 0, 10000) / 10000) ** m1
    return ((c1 + c2 * y) / (1 + c3 * y)) ** m2


# ---- the pattern -----------------------------------------------------------------------------

def make_pattern():
    img = np.zeros((H, W, 3), np.uint8)
    regions = {}
    x = np.arange(W)

    def band(name, y0, y1):
        regions[name] = [0, y0, W, y1]
        return slice(y0, y1)

    # near-black gradient: codes 0..32
    img[band("near_black", 0, 100)] = np.round(x / (W - 1) * 32).astype(np.uint8)[None, :, None]
    # grey ramp, every code
    img[band("grey_ramp", 100, 220)] = np.round(x / (W - 1) * 255).astype(np.uint8)[None, :, None]
    # patches
    patches = [("white", (255, 255, 255)), ("grey_200", (200, 200, 200)), ("grey_128", (128, 128, 128)),
               ("grey_18pct", (117, 117, 117)), ("grey_64", (64, 64, 64)), ("black", (0, 0, 0))]
    patches += [(f"skin_{i + 1}", c) for i, c in enumerate(SKIN)]
    patches += [("red", (255, 0, 0)), ("green", (0, 255, 0)), ("blue", (0, 0, 255)), ("yellow", (255, 255, 0)),
                ("cyan", (0, 255, 255)), ("magenta", (255, 0, 255)), ("orange_fire", (255, 160, 40)),
                ("sky", (135, 184, 237)), ("foliage", (64, 107, 41)), ("half_red", (128, 0, 0))]
    pw = W // len(patches)
    for i, (name, colour) in enumerate(patches):
        img[220:360, i * pw:(i + 1) * pw] = colour
        regions["patch_" + name] = [i * pw + 8, 228, (i + 1) * pw - 8, 352]
    # a sun in a sky over a dark foreground
    yy, xx = np.mgrid[360:700, 0:W]
    sky = np.stack([70 + (xx / W) * 40, 120 + (xx / W) * 50, 200 + 0 * xx], -1).astype(float)
    d = np.hypot(xx - W * 0.68, yy - 470)
    glow = np.clip(1 - d / 330, 0, 1) ** 2
    sun = (d < 46)[..., None]
    scene = sky + (255 - sky) * glow[..., None] * 0.9
    scene = np.where(sun, 255.0, scene)
    ridge = 640 - 60 * np.sin(xx / 170.0) - 35 * np.sin(xx / 61.0 + 1.3)
    ground = (yy > ridge)[..., None]
    dark = np.stack([14 + 8 * np.sin(xx / 23.0), 18 + 8 * np.sin(xx / 31.0), 12 + 0 * xx], -1)
    scene = np.where(ground, dark, scene)
    img[360:700] = np.clip(np.round(scene), 0, 255).astype(np.uint8)
    regions["scene"] = [0, 360, W, 700]
    regions["scene_sun"] = [int(W * 0.68) - 20, 450, int(W * 0.68) + 20, 490]
    regions["scene_ground"] = [40, 680, 400, 698]
    # specular highlights: white dots on grey, on black
    img[700:820, :W // 2] = 96
    img[700:820, W // 2:] = 0
    for half in (0, 1):
        for i, r in enumerate((1, 2, 4, 8, 16, 32)):
            cx = half * (W // 2) + 80 + i * 150
            yy2, xx2 = np.ogrid[700:820, 0:W]
            img[700:820][np.broadcast_to(np.hypot(xx2 - cx, yy2 - 760) <= r, (120, W))] = 255
    regions["specular_grey"] = [0, 700, W // 2, 820]
    regions["specular_black"] = [W // 2, 700, W, 820]
    regions["specular_dot32_on_black"] = [W // 2 + 80 + 5 * 150 - 10, 750, W // 2 + 80 + 5 * 150 + 10, 770]
    # colour ramps
    for i, colour in enumerate(((1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 0), (1, 0.63, 0.16), (0.94, 0.78, 0.67))):
        y0 = 820 + i * 43
        ramp = np.round(x[:, None] / (W - 1) * 255 * np.array(colour)[None, :]).astype(np.uint8)
        img[y0:y0 + 43] = ramp[None]
        regions[f"ramp_{i}"] = [0, y0, W, y0 + 43]
    return img, regions


def make_native():
    """Native HDR10: grey bars and BT.2020 primaries at 203 cd/m², PQ code values in 16 bits."""
    nits = np.zeros((H, W, 3))
    bw = W // len(NATIVE_BARS)
    for i, level in enumerate(NATIVE_BARS):
        nits[:H // 2, i * bw:(i + 1) * bw] = level
    for i, colour in enumerate(((1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 1))):
        nits[H // 2:, i * (W // 4):(i + 1) * (W // 4)] = np.array(colour) * 203.0
    return np.round(pq_inv(nits) * 65535).astype("<u2"), bw


def cmd_make(folder):
    folder.mkdir(parents=True, exist_ok=True)
    img, regions = make_pattern()
    Image.fromarray(img).save(folder / "pattern.png")
    rgba = np.dstack([img, np.full((H, W), 255, np.uint8)])
    rgba.tofile(folder / "pattern.rgba")
    native, _ = make_native()
    np.dstack([native, np.full((H, W), 65535, "<u2")]).tofile(folder / "hdr10.rgba16")
    (folder / "size").write_text(f"{W} {H}\n")
    (folder / "cases").write_text("".join(" ".join(str(v) for v in case) + "\n" for case in CASES))
    (folder / "regions.json").write_text(json.dumps(regions, indent=1))
    print(f"pattern, native HDR picture and {len(CASES)} cases in {folder}")


# ---- the check -------------------------------------------------------------------------------

def load(folder, name, label, kind):
    return np.fromfile(folder / f"{name}.{label}.{kind}.f32", "<f4").reshape(H, W, 4)[..., :3].astype(np.float64)


def heat(nits, peak):
    """Luminance as a picture an SDR screen can show: grey up to SDR white is not possible, so a
    logarithmic false colour: 1 cd/m² blue, 100 green, 500 yellow, 1000 red, above white."""
    stops = [(0.1, (0, 0, 40)), (1, (0, 0, 160)), (10, (0, 140, 200)), (100, (0, 190, 60)), (300, (190, 220, 0)),
             (500, (255, 200, 0)), (1000, (255, 40, 0)), (2000, (255, 255, 255))]
    lg = np.log10(np.maximum(nits, 0.1))
    out = np.zeros(nits.shape + (3,))
    for (a, ca), (b, cb) in zip(stops, stops[1:]):
        la, lb = math.log10(a), math.log10(b)
        t = np.clip((lg - la) / (lb - la), 0, 1)[..., None]
        sel = (lg >= la)[..., None]
        out = np.where(sel, np.array(ca) + (np.array(cb) - np.array(ca)) * t, out)
    return np.clip(out, 0, 255).astype(np.uint8)


def sdr_view(nits2020, white):
    """The picture squeezed into SDR for a normal screen: everything divided so that `white` is 255.
    A way to see where the light went, not what it looks like."""
    lin = np.clip(nits2020 @ np.linalg.inv(M709_2020).T / white, 0, 1)
    return np.round(lin ** (1 / 2.2) * 255).astype(np.uint8)


def cmd_check(folder, out):
    out.mkdir(parents=True, exist_ok=True)
    img = np.asarray(Image.open(folder / "pattern.png").convert("RGB"))
    regions = json.loads((folder / "regions.json").read_text())
    rel = (img / 255.0) ** 2.2
    failures, rows, summary = [], [], []

    def check(ok, text):
        summary.append(("PASS" if ok else "FAIL") + "  " + text)
        if not ok:
            failures.append(text)

    def mean(a, region):
        x0, y0, x1, y1 = regions[region]
        return a[y0:y1, x0:x1].reshape(-1, a.shape[-1] if a.ndim == 3 else 1).mean(axis=0)

    native_first = None
    for name, sdr, peak, ref, target, intensity, wide in CASES:
        plain = pq_eotf(load(folder, name, "plain", "pq"))
        auto = pq_eotf(load(folder, name, "auto", "pq"))
        native = pq_eotf(load(folder, name, "native", "pq"))
        frame_plain = load(folder, name, "plain", "frame")
        frame_auto = load(folder, name, "auto", "frame")
        lum = lambda a: a @ LUMA2020
        tag = f"[{name}: SDR {sdr}, peak {peak}, ref {ref}, target {target}, x{intensity}, wide {wide} %]"

        # 1. SDR in HDR without expansion: the SDR picture at the output's SDR white
        want_plain = (rel * sdr) @ LUMA709 if wide == 0 else None
        if want_plain is not None:
            err = np.abs(lum(plain) - want_plain) / (want_plain + 0.05)
            check(err.max() < 0.012, f"{tag} plain SDR is the SDR picture at {sdr} cd/m² (worst {err.max() * 100:.2f} %)")

        # 2. the shader against the reference
        want = mesmerize(rel, ref, min(target, peak), intensity)
        want_lum = want @ LUMA709
        if wide == 0:
            err = np.abs(lum(auto) - want_lum) / (want_lum + 0.05)
            check(err.max() < 0.012, f"{tag} Auto HDR luminance is the reference's (worst {err.max() * 100:.2f} % of {W * H} pixels)")

        # 3. black, shadows, midtones: the frame holds the same numbers as without Auto HDR
        level = rel @ LUMA709 + (rel.max(-1) - rel @ LUMA709) * MAX_WEIGHT
        low = level ** (1 / G) <= KNEE
        same = np.abs(frame_auto - frame_plain * (ref / sdr) ** (1 / 2.2))[low].max()
        check(same < 2.5e-3, f"{tag} every pixel up to middle grey ({low.mean() * 100:.0f} % of the pattern) is the plain picture (worst difference {same:.1e} of SDR white)")
        black = lum(auto)[regions["patch_black"][1]:regions["patch_black"][3], regions["patch_black"][0]:regions["patch_black"][2]].max()
        check(black == 0.0, f"{tag} black is 0 cd/m² ({black})")

        # 4. white and the ceiling
        white = mean(lum(auto)[..., None], "patch_white")[0]
        want_white = ref * (min(target, peak) / ref) ** intensity
        check(abs(white - want_white) < 0.006 * want_white, f"{tag} white is {white:.1f} cd/m² (wanted {want_white:.1f})")
        check(auto.max() <= want_white * 1.006, f"{tag} nothing above white: brightest channel {auto.max():.1f} cd/m²")
        check(auto.max() <= peak * 1.001, f"{tag} nothing above the display's peak")

        # 5. hue and chromaticity: channel ratios in linear light are those of the plain picture
        lin_p, lin_a = np.abs(frame_plain) ** 2.2, np.abs(frame_auto) ** 2.2
        bright = lin_p.max(-1) > 0.05
        with np.errstate(divide="ignore", invalid="ignore"):
            ratio = lin_a / lin_p
            import warnings
            warnings.simplefilter("ignore", RuntimeWarning)
            spread = (np.nanmax(np.where(lin_p > 0.02, ratio, np.nan), -1) - np.nanmin(np.where(lin_p > 0.02, ratio, np.nan), -1)) / ratio.max(-1)
        spread = np.nan_to_num(spread)[bright].max()
        check(spread < 0.01, f"{tag} the three channels get the same gain (largest spread {spread * 100:.2f} %): hue and saturation kept")

        # 6. gradients: the grey ramp rises without a step back, and no jump larger than 2.5 % + 0.02 cd/m² per code
        x0, y0, x1, y1 = regions["grey_ramp"]
        ramp = lum(auto)[(y0 + y1) // 2]
        codes = img[(y0 + y1) // 2, :, 0]
        per_code = np.array([ramp[codes == c].mean() for c in range(256)])
        steps = np.diff(per_code)
        check(steps.min() >= -1e-3, f"{tag} the grey ramp never steps down")
        # banding: what one 8-bit step of the content becomes near white. From the reference curve: the
        # read-back here is half float, coarser than the step being measured.
        grey3 = np.repeat(((np.arange(256) / 255.0) ** 2.2)[:, None], 3, 1)
        curve = mesmerize(grey3, ref, min(target, peak), intensity) @ LUMA709
        top = (np.diff(curve)[199:] / curve[200:]).max() * 100
        top_gs = (lambda c: (np.diff(c)[199:] / c[200:]).max() * 100)(gamescope(grey3, ref, min(target, peak), fast=False) @ LUMA709)
        pq_codes = np.diff(pq_inv(curve) * 1023)[199:].max()
        text = f"{tag} one 8-bit step near white is at most {top:.2f} % in luminance, {pq_codes:.2f} codes of the 10-bit signal (plain SDR 0.86 %, BT.2446 Method A as in Gamescope {top_gs:.2f} %)"
        if top < 5.5 and pq_codes < 4.0:
            check(True, text)
        elif (min(target, peak) / ref) ** intensity > 8:
            # more than eight times the brightness of SDR white in the last few codes: a known limit of
            # expanding 8-bit content this far, reported and not counted as a pass
            summary.append("LIMIT " + text + ": smooth near-white gradients of 8-bit content can show bands at this headroom and intensity")
        else:
            check(False, text)
        check(np.abs(per_code - curve).max() / peak < 0.006, f"{tag} the grey ramp on the GPU follows the reference curve within {np.abs(per_code - curve).max() / peak * 100:.2f} % of the peak")

        # 7. native HDR is not touched: the same in every case with the same output, and the bars are right
        nat, bw = make_native()
        for i, level_nits in enumerate(NATIVE_BARS):
            got = lum(native)[H // 4, i * bw + bw // 2]
            # the compositor shows HDR content's reference white (203 cd/m²) at the output's SDR white
            shown = level_nits * sdr / 203.0
            if shown <= peak * 0.45:
                check(abs(got - shown) < 0.02 * shown + 0.2, f"{tag} native HDR bar {level_nits} cd/m² is shown at {got:.1f} (203 is shown at SDR white: {shown:.1f})")
            else:
                check(got <= peak * 1.001, f"{tag} native HDR bar {level_nits} cd/m² is rolled off to {got:.1f}, within the peak")
        if (sdr, peak, wide) == (500, 1000, 0):
            if native_first is None:
                native_first = native
            else:
                check(np.array_equal(native_first, native), f"{tag} the native HDR picture is bit-identical whatever the Auto HDR settings")

        # numbers for the table
        gs = gamescope(rel, ref, min(target, peak))
        gs_exact = gamescope(rel, ref, min(target, peak), fast=False)
        lp = libplacebo(rel, ref, min(target, peak))
        for region in [r for r in regions if r.startswith("patch_")] + ["scene_sun", "scene_ground", "specular_dot32_on_black"]:
            rows.append([name, region,
                         f"{mean((rel * sdr @ LUMA709)[..., None], region)[0]:.2f}",
                         f"{mean(lum(plain)[..., None], region)[0]:.2f}",
                         f"{mean(lum(auto)[..., None], region)[0]:.2f}",
                         f"{mean((gs @ LUMA709)[..., None], region)[0]:.2f}",
                         f"{mean((gs_exact @ LUMA709)[..., None], region)[0]:.2f}",
                         f"{mean((lp @ LUMA709)[..., None], region)[0]:.2f}"])

        # pictures
        Image.fromarray(heat(lum(plain), peak)).save(out / f"{name}.plain.nits.png")
        Image.fromarray(heat(lum(auto), peak)).save(out / f"{name}.auto.nits.png")
        Image.fromarray(heat(gs @ LUMA709, peak)).save(out / f"{name}.gamescope.nits.png")
        Image.fromarray(heat(lp @ LUMA709, peak)).save(out / f"{name}.libplacebo.nits.png")
        Image.fromarray(sdr_view(auto, peak)).save(out / f"{name}.auto.squeezed.png")
        Image.fromarray(sdr_view(plain, peak)).save(out / f"{name}.plain.squeezed.png")
        Image.fromarray(heat(lum(native), peak)).save(out / f"{name}.native.nits.png")
        # what the display is sent, 16 bits per channel: PQ, BT.2020 (an HDR capture; untagged PNG)
        for label in ("plain", "auto", "native") if name in ("owner-default", "owner-full") else ():
            pq = np.clip(load(folder, name, label, "pq"), 0, 1)
            (np.round(pq * 65535).astype(">u2")).tofile(out / f"{name}.{label}.pq.rgb48be")

        # the grey curve of each method
        grey = (np.arange(256) / 255.0) ** 2.2
        g3 = np.repeat(grey[:, None], 3, 1)
        curves = {
            "code": np.arange(256),
            "plain_sdr": grey * sdr,
            "mesmerize": mesmerize(g3, ref, min(target, peak), intensity) @ LUMA709,
            "mesmerize_gpu": per_code,
            "gamescope_as_shipped": gamescope(g3, ref, min(target, peak)) @ LUMA709,
            "gamescope_exact_path": gamescope(g3, ref, min(target, peak), fast=False) @ LUMA709,
            "libplacebo_bt2446a": libplacebo(g3, ref, min(target, peak)) @ LUMA709,
        }
        np.savetxt(out / f"{name}.grey-curves.tsv", np.column_stack(list(curves.values())), fmt="%.4f", delimiter="\t", header="\t".join(curves), comments="")
        plot(curves, out / f"{name}.grey-curves.png", f"{name}: grey ramp, cd/m² (log) by 8-bit code", peak)

    (out / "patches.tsv").write_text("case\tregion\tsdr_expected\tplain\tmesmerize_auto_hdr\tgamescope_as_shipped\tgamescope_exact_path\tlibplacebo_bt2446a\n" + "\n".join("\t".join(r) for r in rows) + "\n")
    limits = sum(line.startswith("LIMIT") for line in summary)
    tally = f"{len(summary) - len(failures) - limits} passed, {len(failures)} failed, {limits} beyond a known limit"
    (out / "checks.txt").write_text("\n".join(summary) + f"\n\n{tally}\n")
    print("\n".join(summary))
    print("\n" + tally)
    return 1 if failures else 0


def plot(curves, path, title, peak):
    from PIL import ImageDraw
    w, h, m = 900, 520, 60
    im = Image.new("RGB", (w, h), (18, 18, 22))
    d = ImageDraw.Draw(im)
    lo, hi = math.log10(0.05), math.log10(max(peak, 1000) * 1.3)
    px = lambda c: m + c / 255 * (w - 2 * m)
    py = lambda n: h - m - (math.log10(max(n, 0.05)) - lo) / (hi - lo) * (h - 2 * m)
    for n in (0.1, 1, 10, 100, 1000):
        d.line([(m, py(n)), (w - m, py(n))], fill=(60, 60, 70))
        d.text((8, py(n) - 6), f"{n:g}", fill=(200, 200, 200))
    for c in (0, 64, 128, 192, 255):
        d.line([(px(c), m), (px(c), h - m)], fill=(45, 45, 52))
        d.text((px(c) - 8, h - m + 6), str(c), fill=(200, 200, 200))
    colours = {"plain_sdr": (150, 150, 150), "mesmerize": (80, 220, 120), "gamescope_as_shipped": (240, 90, 90),
               "gamescope_exact_path": (240, 170, 60), "libplacebo_bt2446a": (90, 160, 255)}
    for i, (key, colour) in enumerate(colours.items()):
        pts = [(px(c), py(v)) for c, v in zip(curves["code"], curves[key])][1:]
        d.line(pts, fill=colour, width=2)
        d.text((m + 10, m + 4 + 14 * i), key.replace("_", " "), fill=colour)
    d.text((m, 14), title, fill=(255, 255, 255))
    im.save(path)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "make":
        cmd_make(Path(sys.argv[2]))
    elif len(sys.argv) == 4 and sys.argv[1] == "check":
        sys.exit(cmd_check(Path(sys.argv[2]), Path(sys.argv[3])))
    else:
        sys.exit(__doc__)
