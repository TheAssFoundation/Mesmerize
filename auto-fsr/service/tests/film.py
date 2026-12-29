#!/usr/bin/env python3
"""Frame generation against the truth: the upscaler gets every GAPth picture of a film, and the pictures it makes for the moments
between are compared with the ones left out (dB, more is better). A film at half its pictures moves twice as far as it does in use.
usage: film.py UPSCALER FILM OUT [PAIRS] [GAP] [WxH]     OUT: a film of what the screen would show, or -"""
import array, mmap, os, select, socket, struct, subprocess, sys
import numpy as np
exe, film, dst = sys.argv[1:4]; pairs, gap = (int(sys.argv[i]) if len(sys.argv) > i else d for i, d in ((4, 60), (5, 2)))
size = sys.argv[6] if len(sys.argv) > 6 else subprocess.check_output(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "stream=width,height", "-of", "csv=p=0:s=x", film], text=True).split()[0]
w, h = map(int, size.strip("x").split("x")); assert 2 <= gap <= 8; O = 14
src = subprocess.Popen(["ffmpeg", "-v", "error", "-i", film, "-vf", f"scale={w}:{h}", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], stdout=subprocess.PIPE)
out = None if dst == "-" else subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", "60", "-i", "-", "-c:v", "libx264", "-crf", "12", "-preset", "veryfast", "-pix_fmt", "yuv420p", dst], stdin=subprocess.PIPE)
def read():
    d = src.stdout.read(w * h * 3); return np.frombuffer(d, np.uint8).reshape(h, w, 3) if len(d) == w * h * 3 else None
a, b = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET); p = subprocess.Popen([exe, "--socket", str(b.fileno()), "--test-cpu-visible", "1"], pass_fds=[b.fileno()]); b.close()
def rx():
    data, anc, _, _ = a.recvmsg(4096, socket.CMSG_SPACE(64)); fds = array.array("i")
    for _, _, d in anc: fds.frombytes(d)
    if not data or struct.unpack_from("I", data)[0] == 5: sys.exit(f"failed: {data[4:]}")
    return data, list(fds)
a.send(struct.pack("10I32Q", 1, 3, w, h, w, h, 0, 1, 2, O, *([0] * 32))); d, fds = rx(); planes = [struct.unpack_from("IIQ", d, 8 + 16 * i) for i in range(len(fds))]; maps = [mmap.mmap(f, s * h + o) for f, (s, o, _) in zip(fds, planes)]
def put(i, im):
    v = im.astype(np.uint32) * 1023 // 255; v = v[..., 0] | v[..., 1] << 10 | v[..., 2] << 20 | 3 << 30; s, o, _ = planes[i]; np.frombuffer(maps[i], np.uint8)[o:o + s * h].reshape(h, s)[:, :w * 4] = v.view(np.uint8).reshape(h, -1)
def get(i):
    s, o, _ = planes[i]; v = np.frombuffer(maps[i], np.uint8)[o:o + s * h].reshape(h, s)[:, :w * 4].copy().view(np.uint32); return (np.stack([v & 1023, v >> 10 & 1023, v >> 20 & 1023], -1) * 255 // 1023).astype(np.uint8)
psnr = lambda x, y: 10 * np.log10(255 ** 2 / max(1e-3, ((x[::2, ::2].astype(np.float32) - y[::2, ::2]) ** 2).mean())); r, gpu, cuts, old, true = [], [], [], None, []
for n in range(pairs + 1):
    im = read()
    if im is None: break
    put(n % 2, im); pad = [0] * (8 - gap)
    a.send(struct.pack("4I2f8I8f", 3, n % 2, gap, n == 0, 33, 0, *range(gap), *pad, *[(i + 1) / gap for i in range(gap)], *pad)); d, f = rx(); gpu.append(struct.unpack_from("2f", d, 8))
    if f: assert select.select(f, [], [], 2)[0]; os.close(f[0])
    if n:
        made = [get(2 + i) for i in range(gap - 1)]; near = [old if (i + 1) / gap < .5 else im for i in range(gap - 1)]
        if np.abs(old.astype(int) - im).mean() > 2 and all(np.abs(m.astype(int) - q).max() <= 1 for m, q in zip(made, near)): cuts.append(n * gap)
        for i, (m, t) in enumerate(zip(made, true)):
            k = (i + 1) / gap; r.append((psnr(m, t), psnr(near[i], t), psnr(old * (1 - k) + im * k, t)))
            if out: out.stdin.write(m.tobytes())
    if out: out.stdin.write(im.tobytes())
    old = im; true = [read() for _ in range(gap - 1)]
    if true[-1] is None: break
if out: out.stdin.close(); out.wait()
src.kill(); r = np.array(r); g = np.array(gpu[3:]); print("made {:.1f} dB, the nearest picture again {:.1f} dB, both mixed {:.1f} dB; made in the worst picture {:.1f} dB".format(*r.mean(0), r[:, 0].min()) + f"; GPU {np.median(g[:, 0]):.1f} ms a step, motion {np.median(g[:, 1]):.1f} of it; cuts seen at pictures {cuts}")
