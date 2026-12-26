#!/usr/bin/env python3
"""score.py TRUE.ppm PICTURE.ppm... [crop X Y W H OUT.png]: how close each picture is to the true one; the crop puts them side by side"""
import sys, numpy as np
from PIL import Image
a = sys.argv[1:]; crop = None
if "crop" in a: i = a.index("crop"); crop = a[i + 1:]; a = a[:i]
p = [np.asarray(Image.open(f).convert("RGB")).astype(np.float64) for f in a]; t = p[0]
gray = lambda z: z @ [.299, .587, .114]
def blur(z): k = np.ones(8) / 8; z = np.apply_along_axis(np.convolve, 0, z, k, "valid"); return np.apply_along_axis(np.convolve, 1, z, k, "valid")
def ssim(x, y): x, y = gray(x)[200:1400, 200:2400], gray(y)[200:1400, 200:2400]; mx, my = blur(x), blur(y); vx, vy, c = blur(x * x) - mx * mx, blur(y * y) - my * my, blur(x * y) - mx * my; return (((2 * mx * my + 6.5) * (2 * c + 58.5)) / ((mx * mx + my * my + 6.5) * (vx + vy + 58.5))).mean()
for f, z in zip(a[1:], p[1:]):
    if z.shape != t.shape: print(f, "has another size", z.shape); continue
    print(f"{f.split('/')[-1]:24} PSNR {10 * np.log10(65025 / max(((z - t)[32:-32, 32:-32] ** 2).mean(), 1e-9)):.2f} dB  SSIM {ssim(z, t):.4f}")
if crop: x, y, w, h = map(int, crop[:4]); Image.fromarray(np.concatenate([z[y:y + h, x:x + w] for z in p], 1).astype(np.uint8)).resize((w * len(p) * 2, h * 2), 0).save(crop[4])
