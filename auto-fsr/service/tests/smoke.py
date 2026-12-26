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
t = time.time(); a.send(struct.pack("8I32Q", 1, 1, w, h, W, H, 0, 1, *([0] * 32))); d, fds = rx()
print(f"ready after {1000 * (time.time() - t):.0f} ms, FSR {struct.unpack_from('I', d, 4)[0]} MiB"); planes = [struct.unpack_from("IIQ", d, 8 + 16 * i) for i in range(6)]; assert len(fds) == 6
maps = [mmap.mmap(f, pl[0] * (h if i < 2 else H) + pl[1]) for i, (f, pl) in enumerate(zip(fds, planes))]
def picture(cw, ch, n):  # moves 7 pixels right and 3 down per frame at the output size
    s = W / cw; x = ((np.arange(cw) + .5) * s - 7 * n)[None]; y = ((np.arange(ch) + .5) * s - 3 * n)[:, None]
    g = .5 + .18 * np.sin(x / 9 + np.sin(y / 23) * 3) + .15 * np.sin(y / 7 + x / 31) + .15 * (((x // 90) + (y // 70)) % 2)
    return np.stack([g, g * .8 + .1, 1 - g], -1).clip(0, 1)
def put(i, img):
    v = np.rint(img * 1023).astype(np.uint32); v = v[..., 0] | v[..., 1] << 10 | v[..., 2] << 20 | 3 << 30; s, o, _ = planes[i]
    np.frombuffer(maps[i], np.uint8)[o:o + s * h].reshape(h, s)[:, :w * 4] = v.view(np.uint8).reshape(h, -1)
def get(i):
    s, o, _ = planes[i]; v = np.frombuffer(maps[i], np.uint8)[o:o + s * H].reshape(H, s)[:, :W * 4].copy().view(np.uint32); return np.stack([v & 1023, v >> 10 & 1023, v >> 20 & 1023], -1) / 1023
lat = []
for n in range(frames):
    put(n % 2, picture(w, h, n)); t = time.time(); a.send(struct.pack("4I2f", 3, n % 2, n % 4, n == 0, 16.7, 0)); d, f = rx(); q = time.time()
    if f: assert select.select(f, [], [], 2)[0], "fence never signalled"; os.close(f[0])
    lat.append((q - t, time.time() - t)); gpu = struct.unpack_from("2f", d, 12)
out = get(2 + (frames - 1) % 4); true = picture(W, H, frames - 1); low = picture(w, h, frames - 1)
xi = ((np.arange(W) + .5) * w / W - .5); yi = ((np.arange(H) + .5) * h / H - .5)
def bil(im):
    x0 = np.clip(np.floor(xi).astype(int), 0, w - 2); y0 = np.clip(np.floor(yi).astype(int), 0, h - 2); fx = (xi - x0).clip(0, 1)[None, :, None]; fy = (yi - y0).clip(0, 1)[:, None, None]; g = lambda y, x: im[y][:, x]
    return (g(y0, x0) * (1 - fx) + g(y0, x0 + 1) * fx) * (1 - fy) + (g(y0 + 1, x0) * (1 - fx) + g(y0 + 1, x0 + 1) * fx) * fy
c = (slice(64, -64), slice(64, -64)); psnr = lambda z: -10 * np.log10(((z[c] - true[c]) ** 2).mean()); print(f"fsr {psnr(out):.1f} dB, bilinear {psnr(bil(low)):.1f} dB; answer {1000 * np.median([l[0] for l in lat]):.2f} ms, finished {1000 * np.median([l[1] for l in lat]):.2f} ms; gpu {gpu[0]:.2f} ms of it motion {gpu[1]:.2f} ms")
if os.environ.get("DUMP"):
    from PIL import Image
    Image.fromarray((np.concatenate([true[600:1100, 1000:1700], out[600:1100, 1000:1700]], 1) * 255).astype(np.uint8)).save(os.environ["DUMP"])
ok = psnr(out) > 20; a.close(); print("exit", p.wait(5)); sys.exit(0 if ok and p.returncode == 0 else 1)
