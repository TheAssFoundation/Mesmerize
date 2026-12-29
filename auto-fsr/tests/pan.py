"""pan.py make FILM FPS : a texture that moves 288 pixels a second. pan.py read GRAB : how far the picture moved from one seen to the next"""
import subprocess, sys, numpy as np
if sys.argv[1] == "make":
    fps = float(sys.argv[3]); r = np.random.default_rng(1); t = r.normal(size=(1080, 8192)); f = np.fft.rfft2(t); y = np.fft.fftfreq(1080)[:, None]; x = np.fft.rfftfreq(8192)[None]; t = np.fft.irfft2(f * np.exp(-(x**2 + y**2) * 6000) , s=t.shape); t = ((t - t.min()) / (t.max() - t.min()) * 255).astype(np.uint8)
    p = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "gray", "-s", "1920x1080", "-r", str(fps), "-i", "-", "-c:v", "libx264", "-crf", "8", "-preset", "veryfast", "-pix_fmt", "yuv420p", sys.argv[2]], stdin=subprocess.PIPE)
    for n in range(int(20 * fps)): o = int(round(n * 288 / fps)); p.stdin.write(t[:, o:o + 1920].tobytes())
    p.stdin.close(); p.wait()
else:
    d = np.frombuffer(subprocess.check_output(["ffmpeg", "-v", "error", "-i", sys.argv[2], "-vf", "crop=1024:256:400:300,format=gray", "-f", "rawvideo", "-"]), np.uint8).reshape(-1, 256, 1024).astype(np.float32)
    keep = [d[0]] + [b for a, b in zip(d, d[1:]) if np.abs(a - b).mean() > .15]; w = np.hanning(1024); s = []
    for a, b in zip(keep, keep[1:]):
        A, B = (np.fft.rfft((q - q.mean(1, keepdims=True)) * w) for q in (a, b)); c = (A * np.conj(B)).sum(0); k = np.arange(2, 25); s.append(np.average(np.angle(c[k]) / (2 * np.pi * k / 1024), weights=np.abs(c[k])))
    s = np.array(s); print(f"{len(keep)} different of {len(d)} pictures grabbed; moved from one to the next: median {np.median(s):.2f} pixels, 5% {np.percentile(s,5):.2f}, 95% {np.percentile(s,95):.2f}, smallest {s.min():.2f}, largest {s.max():.2f}")
