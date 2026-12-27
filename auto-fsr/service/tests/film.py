#!/usr/bin/env python3
"""Frame generation against the truth: the upscaler gets every second picture of a film, and the pictures it makes are compared with
the ones left out. usage: film.py UPSCALER FILM OUT.mkv [PAIRS]    (OUT: what the screen would show, for looking at)"""
import array, mmap, os, select, socket, struct, subprocess, sys
import numpy as np
exe, film, dst = sys.argv[1:4]; pairs = int(sys.argv[4]) if len(sys.argv) > 4 else 60
w, h = map(int, subprocess.check_output(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "stream=width,height", "-of", "csv=p=0:s=x", film], text=True).strip().split("x"))
src = subprocess.Popen(["ffmpeg", "-v", "error", "-i", film, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], stdout=subprocess.PIPE)
out = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", "60", "-i", "-", "-c:v", "ffv1", dst], stdin=subprocess.PIPE)
read = lambda: np.frombuffer(src.stdout.read(w * h * 3), np.uint8).reshape(h, w, 3)
a, b = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET); p = subprocess.Popen([exe, "--socket", str(b.fileno()), "--test-cpu-visible", "1"], pass_fds=[b.fileno()]); b.close()
def rx():
    data, anc, _, _ = a.recvmsg(4096, socket.CMSG_SPACE(64)); fds = array.array("i")
    for _, _, d in anc: fds.frombytes(d)
    if not data or struct.unpack_from("I", data)[0] == 5: sys.exit(f"failed: {data[4:]}")
    return data, list(fds)
a.send(struct.pack("10I32Q", 1, 2, w, h, w, h, 0, 1, 2, 0, *([0] * 32))); d, fds = rx(); planes = [struct.unpack_from("IIQ", d, 8 + 16 * i) for i in range(len(fds))]; maps = [mmap.mmap(f, s * h + o) for f, (s, o, _) in zip(fds, planes)]
def put(i, im):
    v = im.astype(np.uint32) * 1023 // 255; v = v[..., 0] | v[..., 1] << 10 | v[..., 2] << 20 | 3 << 30; s, o, _ = planes[i]; np.frombuffer(maps[i], np.uint8)[o:o + s * h].reshape(h, s)[:, :w * 4] = v.view(np.uint8).reshape(h, -1)
def get(i):
    s, o, _ = planes[i]; v = np.frombuffer(maps[i], np.uint8)[o:o + s * h].reshape(h, s)[:, :w * 4].copy().view(np.uint32); return (np.stack([v & 1023, v >> 10 & 1023, v >> 20 & 1023], -1) * 255 // 1023).astype(np.uint8)
psnr = lambda x, y: 10 * np.log10(255 ** 2 / max(1e-3, ((x.astype(float) - y) ** 2).mean())); r = []; old = None
for n in range(pairs):
    im = read(); put(n % 2, im); a.send(struct.pack("5I2f", 3, n % 2, n % 4, 5 + n % 2 if n else 2**32 - 1, n == 0, 33, 0)); d, f = rx()
    if f: assert select.select(f, [], [], 2)[0]; os.close(f[0])
    if n: made = get(2 + 5 + n % 2); r.append((psnr(made, true), psnr(old, true), psnr((old.astype(float) + im) / 2, true))); out.stdin.write(made.tobytes())
    out.stdin.write(im.tobytes()); old = im; true = read()
out.stdin.close(); out.wait(); src.kill(); r = np.array(r); print("made {:.1f} dB, the last picture again {:.1f} dB, both mixed {:.1f} dB; made in the worst picture {:.1f} dB".format(*r.mean(0), r[:, 0].min()))
