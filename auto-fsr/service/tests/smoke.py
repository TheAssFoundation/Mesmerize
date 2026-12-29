#!/usr/bin/env python3
"""Drives the upscaler without a compositor: linear shared images filled by the CPU, a moving pattern, and what comes back
compared with the true picture. usage: smoke.py UPSCALER LIBRARY [FRAMES] [width height outWidth outHeight]"""
import array, mmap, os, select, socket, struct, subprocess, sys, time
import numpy as np
exe, lib = sys.argv[1:3]; frames = int(sys.argv[3]) if len(sys.argv) > 3 else 40
w, h, W, H = map(int, sys.argv[4:8]) if len(sys.argv) > 7 else (1920, 1080, 3840, 2160)
a, b = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
p = subprocess.Popen([exe, "--library", lib, "--socket", str(b.fileno()), "--test-cpu-visible", "1"] + (["--test-plain-driver", "1"] if os.environ.get("PLAIN") else []), pass_fds=[b.fileno()]); b.close()
def rx():
    data, anc, _, _ = a.recvmsg(4096, socket.CMSG_SPACE(64)); fds = array.array("i")
    for _, _, d in anc: fds.frombytes(d)
    if not data: sys.exit(f"upscaler gone, exit {p.wait()}")
    if struct.unpack_from("I", data)[0] == 5: sys.exit("FAILED: " + data[4:].split(b"\0")[0].decode())
    return data, list(fds)
t = time.time(); work = int(os.environ.get("WORK", 3)); O = 7  # 1 FSR, 2 pictures between
a.send(struct.pack("10I32Q", 1, 3, w, h, W, H, 0, 1, work, O, *([0] * 32))); d, fds = rx()
print(f"ready after {1000 * (time.time() - t):.0f} ms, FSR {struct.unpack_from('I', d, 4)[0]} MiB"); planes = [struct.unpack_from("IIQ", d, 8 + 16 * i) for i in range(2 + O)]; assert len(fds) == 2 + O
maps = [mmap.mmap(f, pl[0] * (h if i < 2 else H) + pl[1]) for i, (f, pl) in enumerate(zip(fds, planes))]
def picture(cw, ch, n):  # moves 7 pixels right and 3 down per frame at the output size; in front of it a disc the other way and writing that stands still
    s = W / cw; x = ((np.arange(cw) + .5) * s - 7 * n)[None]; y = ((np.arange(ch) + .5) * s - 3 * n)[:, None]
    g = .5 + .18 * np.sin(x / 9 + np.sin(y / 23) * 3) + .15 * np.sin(y / 7 + x / 31) + .15 * (((x // 90) + (y // 70)) % 2)
    x = ((np.arange(cw) + .5) * s)[None]; y = ((np.arange(ch) + .5) * s)[:, None]; disc = (x - W * .6 + 40 * (n - frames)) ** 2 + (y - H * .5) ** 2 < (H * .12) ** 2; line = (abs(y - H * .3) < H * .01) & (x % 60 < 30) & (x < W * .5)
    p = np.stack([g, g * .8 + .1, 1 - g], -1); p[disc] = [.9, .5, .1]; p[line] = 1; return p.clip(0, 1)
def put(i, img):
    v = np.rint(img * 1023).astype(np.uint32); v = v[..., 0] | v[..., 1] << 10 | v[..., 2] << 20 | 3 << 30; s, o, _ = planes[i]
    np.frombuffer(maps[i], np.uint8)[o:o + s * h].reshape(h, s)[:, :w * 4] = v.view(np.uint8).reshape(h, -1)
def get(i):
    s, o, _ = planes[i]; v = np.frombuffer(maps[i], np.uint8)[o:o + s * H].reshape(H, s)[:, :W * 4].copy().view(np.uint32); return np.stack([v & 1023, v >> 10 & 1023, v >> 20 & 1023], -1) / 1023
lat = []
for n in range(frames):
    put(n % 2, picture(w, h, n)); t = time.time(); pictures = [(5 + n % 2, .5)] * (n > 0 and work & 2 > 0) + [(n % 4, 1)]; pad = [0] * (8 - len(pictures))
    a.send(struct.pack("4I2f8I8f", 3, n % 2, len(pictures), n == 0, 16.7, 0, *[o for o, _ in pictures], *pad, *[t for _, t in pictures], *pad)); d, f = rx(); q = time.time()
    if f: assert select.select(f, [], [], 2)[0], "fence never signalled"; os.close(f[0])
    lat.append((q - t, time.time() - t)); gpu = struct.unpack_from("2f", d, 8)
out = get(2 + (frames - 1) % 4); true = picture(W, H, frames - 1); low = picture(w, h, frames - 1)
xi = ((np.arange(W) + .5) * w / W - .5); yi = ((np.arange(H) + .5) * h / H - .5)
def bil(im):
    x0 = np.clip(np.floor(xi).astype(int), 0, w - 2); y0 = np.clip(np.floor(yi).astype(int), 0, h - 2); fx = (xi - x0).clip(0, 1)[None, :, None]; fy = (yi - y0).clip(0, 1)[:, None, None]; g = lambda y, x: im[y][:, x]
    return (g(y0, x0) * (1 - fx) + g(y0, x0 + 1) * fx) * (1 - fy) + (g(y0 + 1, x0) * (1 - fx) + g(y0 + 1, x0 + 1) * fx) * fy
c = (slice(64, -64), slice(64, -64)); psnr = lambda z, t=None: -10 * np.log10(((z[c] - (true if t is None else t)[c]) ** 2).mean()); print(f"fsr {psnr(out):.1f} dB, bilinear {psnr(bil(low)):.1f} dB; answer {1000 * np.median([l[0] for l in lat]):.2f} ms, finished {1000 * np.median([l[1] for l in lat]):.2f} ms; gpu {gpu[0]:.2f} ms of it motion {gpu[1]:.2f} ms")
good = True
if work & 2:
    half = get(2 + 5 + (frames - 1) % 2); between = picture(W, H, frames - 1.5); old = picture(W, H, frames - 2); good = psnr(half, between) > max(psnr(true, between), psnr((true + old) / 2, between)) + 3
    print(f"between: made {psnr(half, between):.1f} dB, the last picture again {psnr(old, between):.1f} dB, both mixed {psnr((true + old) / 2, between):.1f} dB")
    if os.environ.get("DUMP"):
        from PIL import Image
        Image.fromarray((np.concatenate([between, half], 0)[:, ::2][::2] * 255).astype(np.uint8)).save(os.environ["DUMP"] + ".between.png")
if os.environ.get("DUMP"):
    from PIL import Image
    Image.fromarray((np.concatenate([true[600:1100, 1000:1700], out[600:1100, 1000:1700]], 1) * 255).astype(np.uint8)).save(os.environ["DUMP"])
ok = psnr(out) > 20 and good; a.close(); print("exit", p.wait(5)); sys.exit(0 if ok and p.returncode == 0 else 1)
